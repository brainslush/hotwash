//! One finished run: what makes a folder one, and what is known about it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use arrow_array::cast::AsArray;
use arrow_array::types::Int64Type;
use arrow_array::RecordBatch;
use hotwash_format::{FormatError, Version};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::file::reader::{FileReader, SerializedFileReader};
use serde_json::Value;

use crate::read::{guarded, read, Cut};
use crate::{RunId, StoreError, TableName};

/// The namespace whose tables a run cannot do without.
const CORE: &str = "core";
const END: &str = "core.end.parquet";

/// Why a folder is not a finished run.
#[derive(Debug, thiserror::Error)]
pub(crate) enum NotARun {
    #[error("it has no core.end")]
    Unfinished,
    #[error("it is still being written (run.lock is held)")]
    Live,
    #[error("run.lock: {0}")]
    Lock(#[source] std::io::Error),
    #[error("core table {0} has parts that are not merged")]
    Parts(String),
    #[error("run.json: {0}")]
    Format(#[from] FormatError),
    #[error("run.json: {0} is missing or not as expected")]
    Json(&'static str),
    #[error("core.end: {0}")]
    End(#[source] StoreError),
    #[error("core.end has no time after the start")]
    NoEnd,
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl From<std::io::Error> for NotARun {
    fn from(e: std::io::Error) -> Self {
        Self::Store(e.into())
    }
}

/// What a run's `run.json` and its end say.
#[derive(Debug, Clone, PartialEq)]
pub struct RunInfo {
    /// The mission.
    pub mission: String,
    /// The terrain.
    pub world: String,
    /// The terrain's version, when recorded.
    pub world_version: Option<String>,
    /// When it started, UTC, as RFC 3339.
    pub started_utc: String,
    /// Mission time at the start, ms.
    pub t0: i64,
    /// Mission time at the end, ms.
    pub end: i64,
    /// The setting `gap_s`, when recorded.
    pub gap_s: Option<f64>,
    /// The plugins with tables in it, and their versions.
    pub plugins: BTreeMap<String, Version>,
}

/// The state of a run's files (names, sizes and change times) or of a map pack's parts. Another state has another stamp.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Stamp(String);

impl Stamp {
    pub(crate) fn new(state: String) -> Self {
        Self(state)
    }

    /// The stamp as text, to make a digest of.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A finished run.
#[derive(Debug)]
pub struct Run {
    id: RunId,
    dir: PathBuf,
    stamp: Stamp,
    info: RunInfo,
    tables: BTreeMap<TableName, u64>,
    broken: BTreeSet<TableName>,
}

impl Run {
    /// Its id.
    #[must_use]
    pub fn id(&self) -> &RunId {
        &self.id
    }

    /// What is known about it.
    #[must_use]
    pub fn info(&self) -> &RunInfo {
        &self.info
    }

    /// The tables that have a file, with their rows. A table without rows has none.
    pub fn tables(&self) -> impl Iterator<Item = (&TableName, u64)> {
        self.tables.iter().map(|(name, rows)| (name, *rows))
    }

    /// Whether it has rows of the table that cannot be read: a damaged file, or a plugin's parts
    /// that were never merged.
    #[must_use]
    pub fn broken(&self, table: &TableName) -> bool {
        self.broken.contains(table)
    }

    /// The first of the tables that are [`Run::broken`].
    pub(crate) fn first_broken(&self) -> Option<&TableName> {
        self.broken.first()
    }

    /// The state of its files when it was looked at, which is what [`Run::info`] and
    /// [`Run::tables`] describe.
    #[must_use]
    pub fn stamp(&self) -> &Stamp {
        &self.stamp
    }

    /// Whether its files are still in that state. If not, what [`Run::read`] gives may not fit it.
    #[must_use]
    pub fn unchanged(&self) -> bool {
        stamp(&self.dir).is_ok_and(|now| now == self.stamp)
    }

    /// Rows of a table. There is at least one batch, so the columns are known without rows too.
    ///
    /// # Errors
    /// [`StoreError::NoTable`], [`StoreError::NoTime`], [`StoreError::TooLarge`], or what went
    /// wrong with the file.
    pub fn read(&self, table: &TableName, cut: &Cut) -> Result<Vec<RecordBatch>, StoreError> {
        if !self.tables.contains_key(table) {
            return Err(StoreError::NoTable);
        }
        guarded(|| read(&self.dir.join(format!("{}.parquet", table.as_str())), cut))
    }

    /// Reads a folder; `Err` when it is not a finished run.
    pub(crate) fn open(id: RunId, dir: PathBuf, stamp: Stamp) -> Result<Self, NotARun> {
        let info = info(&dir)?;
        let mut tables = BTreeMap::new();
        let mut broken = BTreeSet::new();
        for entry in std::fs::read_dir(&dir)? {
            let path = entry?.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if path.is_dir() {
                let Ok(table) = TableName::try_from(name) else {
                    continue;
                };
                if has_parts(&path)? {
                    if table.namespace() == CORE {
                        return Err(NotARun::Parts(name.to_owned()));
                    }
                    tracing::warn!(run = id.as_str(), table = name, "table was never merged");
                    broken.insert(table);
                }
            } else if let Some(table) = name
                .strip_suffix(".parquet")
                .and_then(|n| TableName::try_from(n).ok())
            {
                match rows(&path) {
                    Ok(0) => {}
                    Ok(n) => {
                        tables.insert(table, n);
                    }
                    Err(e) => {
                        tracing::warn!(run = id.as_str(), table = name, "cannot be read: {e}");
                        broken.insert(table);
                    }
                }
            }
        }
        tables.retain(|table, _| !broken.contains(table));
        Ok(Self {
            id,
            dir,
            stamp,
            info,
            tables,
            broken,
        })
    }
}

/// Refuses a run without an end, or whose writer still holds its lock. A lock nobody holds is left
/// from a crash. The end comes first: trying the lock of a run that is just starting could keep
/// its writer from getting it.
pub(crate) fn not_live(dir: &Path) -> Result<(), NotARun> {
    if !dir.join(END).is_file() {
        return Err(NotARun::Unfinished);
    }
    match File::open(dir.join("run.lock")) {
        Ok(lock) => match lock.try_lock_shared() {
            Err(TryLockError::WouldBlock) => Err(NotARun::Live),
            Ok(()) | Err(TryLockError::Error(_)) => Ok(()),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(NotARun::Lock(e)),
    }
}

/// The state of the files that make a run, in a fixed order.
pub(crate) fn stamp(dir: &Path) -> Result<Stamp, StoreError> {
    let mut lines = BTreeSet::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let meta = std::fs::metadata(entry.path())?;
        let mut line = name.clone();
        if meta.is_dir() {
            if has_parts(&entry.path())? {
                line.push_str(" parts");
            }
        } else if name == "run.json" || name.ends_with(".parquet") {
            let changed = meta.modified()?.duration_since(UNIX_EPOCH);
            let ns = changed.map_or(0, |d| d.as_nanos());
            // Writing to a String cannot fail.
            let _ = write!(line, " {} {ns}", meta.len());
        } else {
            continue;
        }
        lines.insert(line);
    }
    Ok(Stamp(lines.into_iter().collect::<Vec<_>>().join("\n")))
}

fn info(dir: &Path) -> Result<RunInfo, NotARun> {
    // Refuses a newer major.
    hotwash_format::migrate(dir)?;
    let text = std::fs::read_to_string(dir.join("run.json"))?;
    let json: Value = serde_json::from_str(&text).map_err(|_| NotARun::Json("the object"))?;
    let text = |key: &'static str| {
        let value = json.get(key).and_then(Value::as_str);
        value.map(str::to_owned).ok_or(NotARun::Json(key))
    };
    let t0 = json.get("t0").and_then(Value::as_i64);
    let t0 = t0.filter(|t| *t >= 0).ok_or(NotARun::Json("t0"))?;
    let end = end(&dir.join(END)).map_err(NotARun::End)?;
    Ok(RunInfo {
        mission: text("mission")?,
        world: text("world")?,
        world_version: text("world_version").ok(),
        started_utc: text("started_utc")?,
        t0,
        end: end.filter(|end| *end >= t0).ok_or(NotARun::NoEnd)?,
        gap_s: json.pointer("/settings/gap_s").and_then(Value::as_f64),
        plugins: plugins(&json).ok_or(NotARun::Json("plugins"))?,
    })
}

fn plugins(json: &Value) -> Option<BTreeMap<String, Version>> {
    let list = json.get("plugins")?.as_array()?;
    list.iter()
        .map(|p| {
            let name = p.get("name")?.as_str()?.to_owned();
            Some((name, p.get("version")?.as_str()?.parse().ok()?))
        })
        .collect()
}

/// The last time in `core.end`.
fn end(path: &Path) -> Result<Option<i64>, StoreError> {
    guarded(|| last_time(path))
}

fn last_time(path: &Path) -> Result<Option<i64>, StoreError> {
    let mut last = None;
    for batch in ParquetRecordBatchReaderBuilder::try_new(File::open(path)?)?.build()? {
        let batch = batch?;
        let t = batch.column_by_name("t");
        let times = t.and_then(|t| t.as_primitive_opt::<Int64Type>());
        last = last.max(times.and_then(|t| t.iter().flatten().max()));
    }
    Ok(last)
}

fn rows(path: &Path) -> Result<u64, StoreError> {
    guarded(|| {
        let file = SerializedFileReader::new(File::open(path)?)?;
        Ok(u64::try_from(file.metadata().file_metadata().num_rows()).unwrap_or(0))
    })
}

fn has_parts(dir: &Path) -> Result<bool, StoreError> {
    for entry in std::fs::read_dir(dir)? {
        let name = entry?.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("part-") && name.ends_with(".parquet") {
            return Ok(true);
        }
    }
    Ok(false)
}
