//! The part writer: rows buffered per table per part (by `t`), closed parts written as zstd
//! Parquet, merged into one file per table at the end, and recovery after a crash
//! (design 7.1). A native plugin attaches its own writer to the core's run folder
//! ([`RunWriter::attach`], design 5.1, `docs/plugins.md`).

mod merge;
mod migrate;
mod part;
mod recover;
mod value;
mod world;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use arrow_schema::SchemaRef;
use hotwash_format::{FormatError, TableDef, Ty, Version, FORMAT_VERSION};

use crate::merge::Tmp;
use crate::part::{part_path, write_file, FileMeta, Part};

pub use migrate::rename_legacy_keys;
pub use recover::{has_parts, is_live, recover};
pub use value::{Row, Value};
pub use world::{WorldVersion, WorldVersionError};

/// The table that ends a run.
const END: &str = "core.end";

/// Everything the writer refuses or fails at.
#[derive(Debug, thiserror::Error)]
pub enum WriteError {
    /// The run folder exists already.
    #[error("run folder {0:?} exists")]
    Exists(PathBuf),
    /// A table that cannot be registered.
    #[error("table {0:?}: {1}")]
    Register(String, &'static str),
    /// A row that does not fit its table.
    #[error("bad row: {0}")]
    Row(String),
    /// A run folder a plugin cannot attach to.
    #[error("cannot attach to {0:?}: {1}")]
    Attach(PathBuf, String),
    /// A file whose `hotwash.*` metadata or layout is missing or malformed.
    #[error("{0:?}: {1}")]
    Corrupt(PathBuf, String),
    /// A run another writer holds (its `run.lock`): live, not to be recovered.
    #[error("run {0:?} is live (run.lock held)")]
    Live(PathBuf),
    /// From `hotwash_format`.
    #[error(transparent)]
    Format(#[from] FormatError),
    /// A file.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Parquet.
    #[error(transparent)]
    Parquet(#[from] parquet::errors::ParquetError),
    /// Arrow.
    #[error(transparent)]
    Arrow(#[from] arrow_schema::ArrowError),
    /// `run.json`.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

/// The run record written to `run.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct RunMeta {
    /// The mission.
    pub mission: String,
    /// The map.
    pub world: String,
    /// The map's version, when the game gives one.
    pub world_version: Option<WorldVersion>,
    /// When it started, UTC.
    pub started_utc: String,
    /// Mission time (`time`) at the start, ms: `run.json`'s `t0`, beside `t_base` `"time"`.
    pub t0: i64,
    /// Free tags.
    pub tags: serde_json::Value,
    /// The recorder's settings.
    pub settings: serde_json::Value,
}

/// How parts are cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriterOpts {
    /// A part's span in ms (60 000).
    pub part_ms: i64,
    /// How long after its span a part stays open for late rows, in ms (10 000).
    pub late_ms: i64,
}

impl Default for WriterOpts {
    fn default() -> Self {
        Self {
            part_ms: 60_000,
            late_ms: 10_000,
        }
    }
}

/// Why a run ended (`core.end.reason`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    /// `stop`.
    Stop,
    /// `mission end`.
    MissionEnd,
    /// `crash`.
    Crash,
    /// `abandoned`: a new run started while this one was open (a mission left without its
    /// end event: `#restart`, `#missions`, a vote).
    Abandoned,
}

impl EndReason {
    /// The reason as written.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::MissionEnd => "mission end",
            Self::Crash => "crash",
            Self::Abandoned => "abandoned",
        }
    }
}

/// A registered table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TableId(u32);

struct Table {
    def: TableDef,
    schema: SchemaRef,
    /// Open parts by number.
    parts: BTreeMap<u32, Part>,
    /// Parts up to this number of this table are written (a tick that failed at another
    /// table's part has written this one's already): rows for them go to the current part.
    closed: u32,
    had_rows: bool,
}

/// One part file written by [`RunWriter::tick`] (or `flush`): for the writer's log line.
#[derive(Debug, Clone, PartialEq)]
pub struct PartWrite {
    /// The table.
    pub table: String,
    /// The part's number.
    pub part: u32,
    /// Its rows.
    pub rows: usize,
    /// Wall time of its batch and file, ms.
    pub ms: f64,
}

/// Writes one run.
pub struct RunWriter {
    dir: PathBuf,
    opts: WriterOpts,
    tables: Vec<Table>,
    by_name: HashMap<String, TableId>,
    /// Parts up to this number are closed (written).
    closed: u32,
    /// The part of the latest `tick`'s time: where rows for closed parts go.
    current: u32,
    last_t: Option<i64>,
    /// For a writer attached by a plugin: the plugin and its version.
    attached: Option<(String, Version)>,
    /// Parts written since the last [`take_part_writes`](Self::take_part_writes).
    part_writes: Vec<PartWrite>,
    /// [`end`](Self::end) pushed the `core.end` row.
    end_pushed: bool,
    /// `run.lock`, locked while the run is written (not for an attached writer): the OS drops
    /// the lock with the process, so a run whose lock is held is live, not a crash's.
    lock: Option<std::fs::File>,
}

impl RunWriter {
    /// Creates `<dir>/<run_id>/` and writes `run.json`.
    ///
    /// # Errors
    /// [`WriteError::Exists`] when the folder exists, [`WriteError::Io`].
    ///
    /// # Panics
    /// When `opts.part_ms` is not positive.
    pub fn create(
        dir: &Path,
        run_id: &str,
        run: &RunMeta,
        opts: WriterOpts,
    ) -> Result<Self, WriteError> {
        assert!(opts.part_ms > 0, "part_ms must be positive");
        let run_dir = dir.join(run_id);
        std::fs::create_dir_all(dir)?;
        if let Err(e) = std::fs::create_dir(&run_dir) {
            return Err(if e.kind() == std::io::ErrorKind::AlreadyExists {
                WriteError::Exists(run_dir)
            } else {
                e.into()
            });
        }
        // Locked before run.json is written: a folder that is a run is never seen unlocked
        // while its writer lives.
        let lock = recover::lock(&run_dir)?.ok_or_else(|| WriteError::Live(run_dir.clone()))?;
        let mut json = serde_json::json!({
            "format": FORMAT_VERSION.to_string(),
            "run": run_id,
            "mission": run.mission,
            "world": run.world,
            "started_utc": run.started_utc,
            "t0": run.t0,
            "t_base": "time",
            "tags": run.tags,
            "settings": run.settings,
            "part_ms": opts.part_ms,
            "late_ms": opts.late_ms,
        });
        if let Some(version) = &run.world_version {
            json["world_version"] = version.to_string().into();
        }
        write_json(&run_dir, &json)?;
        let mut w = Self::new(run_dir, opts, None);
        w.lock = Some(lock);
        Ok(w)
    }

    fn new(dir: PathBuf, opts: WriterOpts, attached: Option<(String, Version)>) -> Self {
        Self {
            dir,
            opts,
            tables: Vec::new(),
            by_name: HashMap::new(),
            closed: 0,
            current: 1,
            last_t: None,
            attached,
            part_writes: Vec::new(),
            end_pushed: false,
            lock: None,
        }
    }

    /// A native plugin's writer in the core's run folder `run_dir` (from `hotwash_fnc_run`): it
    /// registers only `<plugin>.<kind>` tables of `version` and cuts parts by the run's span
    /// (`part_ms` and `late_ms` of `run.json`). It never writes `run.json` or `core.end`, and
    /// its [`finish`](Self::finish) only writes its open parts: the core's `finish` (or
    /// `recover`) merges them. The plugin finishes before the core stops (`docs/plugins.md`).
    ///
    /// # Errors
    /// [`WriteError::Attach`] when `run_dir` has no run (`run.json` with `format`) or the
    /// plugin is `core` or a bad name.
    pub fn attach(run_dir: &Path, plugin: &str, version: Version) -> Result<Self, WriteError> {
        let bad = |why: &str| WriteError::Attach(run_dir.to_owned(), why.to_owned());
        if plugin == "core" {
            return Err(bad("core is the recorder's"));
        }
        let probe = TableDef {
            name: format!("{plugin}.x"),
            plugin: plugin.to_owned(),
            version,
            columns: Vec::new(),
            timed: true,
        };
        probe
            .validate_name()
            .map_err(|_| bad(&format!("plugin name {plugin:?}")))?;
        let text = std::fs::read_to_string(run_dir.join("run.json"))
            .map_err(|e| bad(&format!("run.json: {e}")))?;
        let json: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| bad(&format!("run.json: {e}")))?;
        let format: Version = json
            .get("format")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| bad("run.json has no format"))?
            .parse()
            .map_err(|e| bad(&format!("run.json format: {e}")))?;
        if format.major != FORMAT_VERSION.major {
            return Err(bad(&format!(
                "run format {format}, this writer's {FORMAT_VERSION}"
            )));
        }
        let d = WriterOpts::default();
        let opts = WriterOpts {
            part_ms: json
                .get("part_ms")
                .and_then(serde_json::Value::as_i64)
                .filter(|v| *v > 0)
                .unwrap_or(d.part_ms),
            late_ms: json
                .get("late_ms")
                .and_then(serde_json::Value::as_i64)
                .filter(|v| *v >= 0)
                .unwrap_or(d.late_ms),
        };
        Ok(Self::new(
            run_dir.to_owned(),
            opts,
            Some((plugin.to_owned(), version)),
        ))
    }

    /// Registers a table; again under the same name replaces it, but only before its first row.
    ///
    /// # Errors
    /// [`WriteError::Format`] for a bad name, [`WriteError::Register`] when the first column
    /// is not a non-null I64 `t` or the table has rows; for an attached writer also when the
    /// table is not its plugin's or of another version.
    ///
    /// # Panics
    /// With 2^32 tables registered.
    pub fn register(&mut self, def: TableDef) -> Result<TableId, WriteError> {
        def.validate_name()?;
        if let Some((plugin, version)) = &self.attached {
            let prefix = def.name.split_once('.').map_or("", |(p, _)| p);
            if prefix != plugin || def.plugin != *plugin {
                return Err(WriteError::Register(def.name, "not the attached plugin's"));
            }
            if def.version != *version {
                return Err(WriteError::Register(def.name, "not the attached version"));
            }
        }
        match def.columns.first() {
            Some(c) if c.name == "t" && c.ty == Ty::I64 && !c.nullable => {}
            _ => return Err(WriteError::Register(def.name, "first column is not t I64")),
        }
        let schema = def.arrow_schema();
        if let Some(&id) = self.by_name.get(&def.name) {
            let t = &mut self.tables[id.0 as usize];
            if t.had_rows {
                return Err(WriteError::Register(def.name, "has rows already"));
            }
            t.def = def;
            t.schema = schema;
            return Ok(id);
        }
        #[expect(clippy::expect_used, reason = "a run never has 2^32 tables")]
        let id = TableId(u32::try_from(self.tables.len()).expect("fewer than 2^32 tables"));
        self.by_name.insert(def.name.clone(), id);
        self.tables.push(Table {
            def,
            schema,
            parts: BTreeMap::new(),
            closed: 0,
            had_rows: false,
        });
        Ok(id)
    }

    /// Part k covers `[(k-1)·part_ms, k·part_ms)`; times before 0 go to part 1.
    fn part_of(&self, t: i64) -> u32 {
        let k = t.div_euclid(self.opts.part_ms).saturating_add(1).max(1);
        u32::try_from(k).unwrap_or(u32::MAX)
    }

    /// Buffers a row in the part of its `t`, or, when that part is closed, in the current part.
    ///
    /// # Errors
    /// [`WriteError::Row`] for an unknown table, the wrong arity or a value that does not fit
    /// its column.
    pub fn push(&mut self, table: TableId, row: Row) -> Result<(), WriteError> {
        let Some(tab) = self.tables.get(table.0 as usize) else {
            return Err(WriteError::Row(format!("unknown table {table:?}")));
        };
        let cols = &tab.def.columns;
        if row.len() != cols.len() {
            return Err(WriteError::Row(format!(
                "{}: {} values for {} columns",
                tab.def.name,
                row.len(),
                cols.len()
            )));
        }
        if let Some((c, v)) = cols.iter().zip(&row).find(|(c, v)| !v.fits(c)) {
            return Err(WriteError::Row(format!(
                "{}.{}: {v:?} is not {:?}{}",
                tab.def.name,
                c.name,
                c.ty,
                if c.nullable { "" } else { " (not null)" }
            )));
        }
        let Value::I64(t) = row[0] else {
            unreachable!("register checks t is a non-null I64");
        };
        let mut k = if tab.def.timed {
            self.part_of(t)
        } else {
            self.current
        };
        if k <= self.closed.max(tab.closed) {
            // never a part this table has written already
            k = self.current.max(tab.closed.saturating_add(1));
        }
        self.last_t = self.last_t.max(Some(t));
        let tab = &mut self.tables[table.0 as usize];
        tab.had_rows = true;
        let def = &tab.def;
        tab.parts
            .entry(k)
            .or_insert_with(|| Part::new(def))
            .push(t, row);
        Ok(())
    }

    /// Advances the clock: writes every part whose span plus the late window has passed.
    ///
    /// # Errors
    /// [`WriteError`] when a part cannot be written.
    pub fn tick(&mut self, now_ms: i64) -> Result<(), WriteError> {
        let done = now_ms
            .saturating_sub(self.opts.late_ms)
            .div_euclid(self.opts.part_ms)
            .max(0);
        let closed = u32::try_from(done).unwrap_or(u32::MAX - 1);
        self.current = self
            .current
            .max(self.part_of(now_ms))
            .max(closed.saturating_add(1));
        if closed > self.closed {
            self.close(Some(closed))?;
            self.closed = closed;
        }
        Ok(())
    }

    /// Writes the open parts up to `through` (all with `None`). A part leaves memory only once
    /// its file is written: on an error it and every part not yet written stay, for the retry
    /// on the next `tick` or `finish`.
    fn close(&mut self, through: Option<u32>) -> Result<(), WriteError> {
        for i in 0..self.tables.len() {
            let ks: Vec<u32> = match through {
                Some(k) => self.tables[i].parts.range(..=k).map(|(&n, _)| n).collect(),
                None => self.tables[i].parts.keys().copied().collect(),
            };
            for n in ks {
                self.write_part(i, n)?;
                let tab = &mut self.tables[i];
                tab.parts.remove(&n);
                tab.closed = tab.closed.max(n);
            }
            if let Some(k) = through {
                let tab = &mut self.tables[i];
                tab.closed = tab.closed.max(k);
            }
        }
        Ok(())
    }

    /// The parts written since the last call (by `tick` or `flush`), for the caller's log.
    pub fn take_part_writes(&mut self) -> Vec<PartWrite> {
        std::mem::take(&mut self.part_writes)
    }

    fn write_part(&mut self, i: usize, n: u32) -> Result<(), WriteError> {
        let started = std::time::Instant::now();
        let dir = self.dir.clone();
        let part_ms = self.opts.part_ms;
        let tab = &mut self.tables[i];
        let Some(part) = tab.parts.get_mut(&n) else {
            return Ok(());
        };
        let batch = part.batch(&tab.schema)?;
        let path = part_path(&dir, &tab.def.name, n);
        std::fs::create_dir_all(dir.join(&tab.def.name))?;
        let from = i64::from(n - 1) * part_ms;
        let meta = FileMeta {
            plugin: tab.def.plugin.clone(),
            plugin_version: tab.def.version.to_string(),
            span: (from, from + part_ms),
        };
        let rows = batch.num_rows();
        write_file(&path, tab.schema.clone(), &meta, [Ok(batch)])?;
        let table = tab.def.name.clone();
        // A caller that never takes them (a plugin's writer) keeps only the latest.
        if self.part_writes.len() >= 256 {
            self.part_writes.remove(0);
        }
        self.part_writes.push(PartWrite {
            table,
            part: n,
            rows,
            ms: started.elapsed().as_secs_f64() * 1000.0,
        });
        Ok(())
    }

    /// Ends the run: a `core.end` row (at the last `t` seen) when that table is registered,
    /// every part written, each table merged and its parts removed, then every other table
    /// folder with parts (an attached plugin's) merged too, the plugins (from the merged
    /// files' metadata) into `run.json`. Returns the run folder.
    ///
    /// A table folder of another writer (an attached plugin's) that cannot be merged does not
    /// fail the run's end: it is logged and left for `recover`.
    ///
    /// An attached writer only writes its open parts (`reason` unused): no merge, no end, no
    /// `run.json`. `finish` consumes the writer, so on an error the parts not yet written are
    /// lost: a plugin that wants to retry calls [`flush`](Self::flush) first.
    ///
    /// # Errors
    /// [`WriteError`] when a file cannot be written or merged.
    pub fn finish(mut self, reason: EndReason) -> Result<PathBuf, WriteError> {
        self.end(reason)?;
        if self.attached.is_some() {
            return Ok(self.dir);
        }
        let mut plugins: BTreeMap<String, String> = BTreeMap::new();
        for t in &self.tables {
            merge::merge_table(&self.dir, &t.def.name, Tmp::Remove)?;
            recover::note_plugin(&mut plugins, &t.def.plugin, &t.def.version.to_string());
        }
        for name in recover::table_dirs(&self.dir)? {
            if self.by_name.contains_key(&name) {
                continue;
            }
            // An attached plugin's table: its .tmp files are its writes in progress.
            match merge::merge_table(&self.dir, &name, Tmp::Keep) {
                Ok(Some(m)) => {
                    recover::note_plugin(&mut plugins, &m.meta.plugin, &m.meta.plugin_version);
                }
                Ok(None) => {}
                Err(e) => eprintln!(
                    "[hotwash] {}: table {name} not merged, left for recovery: {e}",
                    self.dir.display()
                ),
            }
        }
        let plugins: Vec<(String, String)> = plugins.into_iter().collect();
        set_plugins(&self.dir, &plugins, false)?;
        if let Some(lock) = self.lock.take() {
            recover::unlock(&self.dir, lock);
        }
        Ok(self.dir)
    }

    /// The first half of [`finish`](Self::finish): the `core.end` row (when that table is
    /// registered; not for an attached writer) and every open part written, so a caller can
    /// read [`take_part_writes`](Self::take_part_writes) before the merge. The row is pushed
    /// once; `finish` (or a repeat after an error) only writes what is still open.
    ///
    /// # Errors
    /// [`WriteError`] when a part cannot be written.
    pub fn end(&mut self, reason: EndReason) -> Result<(), WriteError> {
        if self.attached.is_none() && !self.end_pushed {
            if let Some(&id) = self.by_name.get(END) {
                let t = self.last_t.unwrap_or(0);
                let row = self.tables[id.0 as usize]
                    .def
                    .columns
                    .iter()
                    .map(|c| match c.name.as_str() {
                        "t" => Value::I64(t),
                        "reason" => Value::Str(reason.as_str().into()),
                        _ => Value::Null,
                    })
                    .collect();
                self.push(id, row)?;
            }
            // Once, even when a part write below fails and end runs again.
            self.end_pushed = true;
        }
        self.close(None)
    }

    /// Writes every open part now, and counts them as closed: rows pushed afterwards go into
    /// the part after them (never a second file of a written part). A part leaves memory only
    /// once its file is written, so on an error the call can be repeated.
    ///
    /// # Errors
    /// [`WriteError`] when a part cannot be written.
    pub fn flush(&mut self) -> Result<(), WriteError> {
        let last = self
            .tables
            .iter()
            .filter_map(|t| t.parts.keys().next_back().copied())
            .max();
        if let Some(k) = last {
            self.closed = self.closed.max(k);
            self.current = self.current.max(self.closed.saturating_add(1));
        }
        self.close(None)
    }

    /// The run folder.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

fn write_json(run_dir: &Path, json: &serde_json::Value) -> Result<(), WriteError> {
    let path = run_dir.join("run.json");
    let tmp = part::tmp_path(&path);
    std::fs::write(&tmp, serde_json::to_string_pretty(json)?)?;
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

/// Sets `run.json`'s `plugins`, sorted by name; with `keep_existing` the entries it has stay
/// and only plugins it lacks are added.
fn set_plugins(
    run_dir: &Path,
    plugins: &[(String, String)],
    keep_existing: bool,
) -> Result<(), WriteError> {
    let text = std::fs::read_to_string(run_dir.join("run.json"))?;
    let mut json: serde_json::Value = serde_json::from_str(&text)?;
    let mut all: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    if keep_existing {
        if let Some(old) = json.get("plugins").and_then(serde_json::Value::as_array) {
            for p in old {
                if let Some(n) = p.get("name").and_then(serde_json::Value::as_str) {
                    all.insert(n.to_owned(), p.clone());
                }
            }
        }
    }
    for (name, version) in plugins {
        all.entry(name.clone())
            .or_insert_with(|| serde_json::json!({"name": name, "version": version}));
    }
    let list: Vec<serde_json::Value> = all.into_values().collect();
    if let Some(o) = json.as_object_mut() {
        o.insert("plugins".into(), list.into());
    }
    write_json(run_dir, &json)
}
