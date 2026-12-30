//! What may leave a run. Everything in this crate that reads rows goes through [`Served`]:
//! replies to clients as well as what plugins derive tables from.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use arrow_array::cast::AsArray;
use arrow_array::types::Int64Type;
use arrow_array::{BooleanArray, RecordBatch};
use arrow_schema::Schema;
use arrow_select::filter::filter_record_batch;
use hotwash_format::{core_tables, Version};
use hotwash_plugin_api::{activate, DeriveError, Plugin, RunRead, RunTables};
use hotwash_store::{Cut, Run, StoreError, TableName};
use hotwash_view_core::SampleGap;

/// The format's own namespace, served by every build.
const CORE: &str = "core";
/// The name of private columns, in any table (`docs/format.md`).
const PRIVATE: &str = "uid";
/// The most rows of one reply, in bytes in memory.
const MAX_BYTES: usize = 32 << 20;
const MINUTE_MS: i64 = 60_000;
/// The recorder's own default of the setting, for a run that does not have it.
const GAP_S: f64 = 10.0;

/// Rows that are not given.
#[derive(Debug, Clone, thiserror::Error)]
pub(crate) enum Refused {
    #[error("no such table")]
    UnknownTable,
    #[error("no such minute")]
    UnknownMinute,
    #[error("no such piece")]
    UnknownPiece,
    #[error("no times")]
    NoTime,
    #[error("too large")]
    TooLarge,
    #[error("{0}")]
    Internal(Arc<dyn std::error::Error + Send + Sync>),
}

impl Refused {
    pub(crate) fn internal(why: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        Self::Internal(why.into().into())
    }
}

impl From<StoreError> for Refused {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::NoTime => Self::NoTime,
            StoreError::TooLarge => Self::TooLarge,
            e => Self::internal(e),
        }
    }
}

/// How much of a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Part {
    Whole,
    /// The rows of this minute of mission time.
    Minute(u32),
}

impl Part {
    fn time(self) -> Option<std::ops::Range<i64>> {
        match self {
            Self::Whole => None,
            Self::Minute(n) => {
                let from = i64::from(n) * MINUTE_MS;
                Some(from..from + MINUTE_MS)
            }
        }
    }
}

/// What happens with the tables of plugins that are not in the build.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Foreign {
    /// They are unknown, and nothing says that the run has them.
    #[default]
    Hidden,
    /// They are served like those of the build's plugins. Only for a server on one's own
    /// machine: nobody knows what is in them.
    Shown,
}

/// A build's rules: its plugins, and the core tables it knows with their columns.
pub(crate) struct Gate {
    plugins: Vec<Box<dyn Plugin>>,
    core: BTreeMap<String, BTreeSet<String>>,
    foreign: Foreign,
}

impl Gate {
    pub(crate) fn new(plugins: Vec<Box<dyn Plugin>>, foreign: Foreign) -> Self {
        let columns = |def: &hotwash_format::TableDef| {
            let names = def.columns.iter().map(|c| c.name.clone());
            names.collect()
        };
        let core = core_tables()
            .iter()
            .map(|def| (def.name.clone(), columns(def)))
            .collect();
        Self {
            plugins,
            core,
            foreign,
        }
    }

    /// Whether it shows what a plugin of this name recorded.
    fn has(&self, namespace: &str) -> bool {
        let is_foreign_shown = self.foreign == Foreign::Shown;
        namespace == CORE || is_foreign_shown || self.plugins.iter().any(|p| p.name() == namespace)
    }

    /// Whether the build knows the table, so that a run without it has no rows of it.
    fn knows(&self, table: &str) -> bool {
        let mut reads = self.plugins.iter().flat_map(|p| p.reads());
        self.core.contains_key(table) || reads.any(|r| r.table == table)
    }
}

/// A run as this build shows it.
pub(crate) struct Served {
    gate: Arc<Gate>,
    run: Arc<Run>,
    plugins: BTreeMap<String, Version>,
    /// Derived tables and the place of their plugin in the build.
    derived: BTreeMap<&'static str, usize>,
}

impl Served {
    /// The run's setting, if it makes sense.
    pub(crate) fn gap_s(&self) -> f64 {
        let gap_s = self.run.info().gap_s;
        let gap_s = gap_s.filter(|s| SampleGap::from_seconds(*s).is_ok());
        gap_s.unwrap_or(GAP_S)
    }

    pub(crate) fn new(gate: Arc<Gate>, run: Arc<Run>) -> Self {
        let plugins = run.info().plugins.iter();
        let plugins: BTreeMap<String, Version> = plugins
            .filter(|(name, _)| gate.has(name))
            .map(|(name, version)| (name.clone(), *version))
            .collect();
        let mut served = Self {
            gate,
            run,
            plugins,
            derived: BTreeMap::new(),
        };
        let files = served.files().map(|(name, _)| name.as_str().to_owned());
        let tables = RunTables::new(files, &served.plugins);
        for (i, plugin) in served.gate.plugins.iter().enumerate() {
            if activate(plugin.as_ref(), &tables).is_ok() {
                let names = plugin.derived().iter().map(|name| (*name, i));
                served.derived.extend(names);
            }
        }
        served
    }

    pub(crate) fn run(&self) -> &Run {
        &self.run
    }

    /// The plugins it shows, with the versions they were recorded in.
    pub(crate) fn plugins(&self) -> &BTreeMap<String, Version> {
        &self.plugins
    }

    /// The recorded tables it shows that have a file, with their rows.
    pub(crate) fn files(&self) -> impl Iterator<Item = (&TableName, u64)> {
        self.run.tables().filter(|(name, _)| self.may_show(name))
    }

    /// The derived tables it shows.
    pub(crate) fn derived(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.derived.keys().copied()
    }

    pub(crate) fn is_derived(&self, table: &TableName) -> bool {
        self.derived.contains_key(table.as_str())
    }

    /// Whether a recorded table may leave: of a plugin the gate has and the run lists, and of
    /// core only what this build knows.
    fn may_show(&self, table: &TableName) -> bool {
        let namespace = table.namespace();
        self.plugins.contains_key(namespace)
            && (namespace != CORE || self.gate.core.contains_key(table.as_str()))
    }

    /// Whether a column of a recorded table may leave.
    fn may_show_column(&self, table: &TableName, column: &str) -> bool {
        let core = self.gate.core.get(table.as_str());
        column != PRIVATE && core.is_none_or(|columns| columns.contains(column))
    }

    /// Rows of a recorded table. No batches for one without a file.
    fn recorded(
        &self,
        table: &TableName,
        time: Option<std::ops::Range<i64>>,
        wanted: &dyn Fn(&str) -> bool,
        max_bytes: usize,
    ) -> Result<Vec<RecordBatch>, Refused> {
        if !self.may_show(table) {
            return Err(Refused::UnknownTable);
        }
        if self.run.broken(table) {
            let why = format!("table {} cannot be read", table.as_str());
            return Err(Refused::internal(why));
        }
        if self.run.tables().all(|(name, _)| name != table) {
            return if self.gate.knows(table.as_str()) {
                Ok(Vec::new())
            } else {
                Err(Refused::UnknownTable)
            };
        }
        let cut = Cut {
            time,
            keep: &|column| wanted(column) && self.may_show_column(table, column),
            max_bytes,
        };
        Ok(self.run.read(table, &cut)?)
    }

    /// Has a plugin make a derived table; private columns are taken out of it.
    pub(crate) fn derive(&self, table: &TableName) -> Result<RecordBatch, Refused> {
        let i = self.derived.get(table.as_str());
        let plugin = i.and_then(|i| self.gate.plugins.get(*i));
        let plugin = plugin.ok_or(Refused::UnknownTable)?;
        let made = plugin
            .derive(table.as_str(), self)
            .map_err(Refused::internal)?;
        let schema = made.schema();
        let fields = schema.fields().iter().enumerate();
        let kept: Vec<usize> = fields
            .filter(|(_, f)| f.name() != PRIVATE)
            .map(|(i, _)| i)
            .collect();
        made.project(&kept).map_err(Refused::internal)
    }

    /// The rows for a client, at least one batch. `made` is the table as [`Served::derive`] made
    /// it, for a derived one.
    pub(crate) fn rows(
        &self,
        table: &TableName,
        part: Part,
        made: Option<&RecordBatch>,
    ) -> Result<Vec<RecordBatch>, Refused> {
        let mut rows = if let Some(made) = made {
            self.check_minute(part)?;
            let rows = match part.time() {
                None => made.clone(),
                Some(time) => in_time(made, &time)?,
            };
            if rows.get_array_memory_size() > MAX_BYTES {
                return Err(Refused::TooLarge);
            }
            vec![rows]
        } else {
            // Whether there is such a table comes before whether there is such a minute.
            let rows = self.recorded(table, part.time(), &|_| true, MAX_BYTES);
            if !matches!(rows, Err(Refused::UnknownTable)) {
                self.check_minute(part)?;
            }
            rows?
        };
        if rows.is_empty() {
            rows.push(RecordBatch::new_empty(Arc::new(Schema::empty())));
        }
        Ok(rows)
    }

    /// Refuses a minute the run has no part of.
    fn check_minute(&self, part: Part) -> Result<(), Refused> {
        let info = self.run.info();
        let run = info.t0 / MINUTE_MS..=info.end / MINUTE_MS;
        match part {
            Part::Minute(n) if !run.contains(&i64::from(n)) => Err(Refused::UnknownMinute),
            _ => Ok(()),
        }
    }
}

impl RunRead for Served {
    fn columns(&self, table: &str, columns: &[&str]) -> Result<Vec<RecordBatch>, DeriveError> {
        let failed = |e: Refused| DeriveError::failed(table, e);
        let name = TableName::try_from(table).map_err(|e| DeriveError::failed(table, e))?;
        self.recorded(&name, None, &|c| columns.contains(&c), usize::MAX)
            .map_err(failed)
    }

    fn gap(&self) -> SampleGap {
        SampleGap::from_seconds(self.gap_s()).unwrap_or_default()
    }
}

/// The rows of a time.
fn in_time(rows: &RecordBatch, time: &std::ops::Range<i64>) -> Result<RecordBatch, Refused> {
    let t = rows.column_by_name("t");
    let t = t.and_then(|t| t.as_primitive_opt::<Int64Type>());
    let t = t.ok_or(Refused::NoTime)?;
    let wanted: BooleanArray = t
        .iter()
        .map(|t| Some(t.is_some_and(|t| time.contains(&t))))
        .collect();
    filter_record_batch(rows, &wanted).map_err(Refused::internal)
}
