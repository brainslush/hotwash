//! Which tables a plugin reads and whether a run has them.

use std::collections::{BTreeMap, BTreeSet};

use hotwash_format::Version;

use crate::Plugin;

/// A table a plugin reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Read {
    /// `<plugin>.<kind>`.
    pub table: &'static str,
    /// The major version the plugin knows.
    pub major: u16,
    /// The lowest minor version that has every column it needs.
    pub min_minor: u16,
    /// Whether it works without the table.
    pub need: Need,
    /// How much of it a scene gets.
    pub load: Load,
}

/// Whether a plugin works without a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// Without it the plugin is off.
    Must,
    /// Without it the plugin shows less.
    May,
}

/// How much of a table a scene gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    /// All of it, for small tables.
    Whole,
    /// The rows of the scene's time window and some before it.
    Window(Lead),
}

/// How far before its window a scene needs rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lead {
    /// This many ms, for things that show for a while.
    Ms(u32),
    /// As far as the last sample of anyone still there (`SampleGap::reach_ms`).
    SampleGap,
}

/// What a run recorded: its plugins with their versions and the tables that have a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunTables {
    files: BTreeSet<String>,
    plugins: BTreeMap<String, Version>,
}

impl RunTables {
    /// From the names of the tables that have a file and the plugins of `run.json`. A table has
    /// its plugin's version; one whose plugin is not listed counts as not recorded.
    #[must_use]
    pub fn new(
        files: impl IntoIterator<Item = String>,
        plugins: &BTreeMap<String, Version>,
    ) -> Self {
        Self {
            files: files.into_iter().collect(),
            plugins: plugins.clone(),
        }
    }

    /// The version of the plugin that owns the table. Not whether there is a file: a table
    /// without rows has none (`docs/format.md`).
    fn version(&self, table: &str) -> Option<Version> {
        self.plugins.get(table.split_once('.')?.0).copied()
    }
}

/// Why a plugin is off for a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Off {
    /// The run was recorded without the plugin whose table it needs.
    #[error("the run was recorded without the plugin of table {table}")]
    Missing {
        /// The table.
        table: &'static str,
    },
    /// The run has it in a version the plugin does not know.
    #[error("the run has table {table} in version {found}, which this plugin does not know")]
    Version {
        /// The table.
        table: &'static str,
        /// The run's version of it.
        found: Version,
    },
    /// A table it derives is outside its namespace or recorded in the run.
    #[error("derived table {table} needs a name of its own in the plugin's namespace")]
    DerivedName {
        /// The table.
        table: &'static str,
    },
}

/// Whether the plugin is on for a run: the tables to load for it, or why it is off. An optional
/// table that was not recorded or is in an unknown version is left out. A table to load that has no
/// file has no rows: the loader hands it to the plugin empty.
///
/// # Errors
/// [`Off`], for the first reason found. Other plugins are not affected.
pub fn activate(plugin: &dyn Plugin, run: &RunTables) -> Result<Vec<Read>, Off> {
    let derived: BTreeSet<&'static str> = plugin.derived().iter().copied().collect();
    for &table in &derived {
        let own = table
            .split_once('.')
            .is_some_and(|(namespace, _)| namespace == plugin.name());
        if !own || run.files.contains(table) {
            return Err(Off::DerivedName { table });
        }
    }
    let mut to_load = Vec::new();
    for read in plugin.reads() {
        let table = read.table;
        let off = match run.version(table) {
            _ if derived.contains(table) => None,
            None => Some(Off::Missing { table }),
            Some(v) if v.major != read.major || v.minor < read.min_minor => {
                Some(Off::Version { table, found: v })
            }
            Some(_) => None,
        };
        match (off, read.need) {
            (None, _) => to_load.push(*read),
            (Some(_), Need::May) => {}
            (Some(off), Need::Must) => return Err(off),
        }
    }
    Ok(to_load)
}
