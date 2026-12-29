//! What the server says about a run.

use std::collections::BTreeMap;

use hotwash_format::Version;
use hotwash_plugin_api::view_core::{MissionTime, SampleGap};
use serde::Deserialize;

/// Details that make no sense.
#[derive(Debug, thiserror::Error)]
#[error("the run's details are wrong: {0}")]
pub struct DetailsError(Box<dyn std::error::Error + Send + Sync>);

/// A run's details (`docs/api.md`, "One run").
#[derive(Debug, Clone, PartialEq)]
pub struct RunDetails {
    run: String,
    world: String,
    world_version: Option<String>,
    t0: MissionTime,
    end: MissionTime,
    gap: SampleGap,
    plugins: BTreeMap<String, Version>,
    tables: Vec<TableInfo>,
    rev: String,
}

/// A table the server gives.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct TableInfo {
    /// Its name.
    pub name: String,
    /// How many rows were recorded; not known for a derived one.
    pub rows: Option<u64>,
    /// Whether a plugin of the viewer makes it.
    pub derived: bool,
}

#[derive(Deserialize)]
struct Reply {
    run: String,
    world: String,
    world_version: Option<String>,
    t0: i64,
    end: i64,
    gap_s: f64,
    plugins: Vec<Named>,
    tables: Vec<TableInfo>,
    rev: String,
}

#[derive(Deserialize)]
struct Named {
    name: String,
    version: String,
}

impl RunDetails {
    /// Reads the server's reply.
    ///
    /// # Errors
    /// [`DetailsError`] when it is not what `docs/api.md` describes.
    pub fn parse(json: &str) -> Result<Self, DetailsError> {
        let reply: Reply = serde_json::from_str(json).map_err(|e| DetailsError(e.into()))?;
        let time = |ms: i64| MissionTime::try_from(ms).map_err(|e| DetailsError(e.into()));
        let (t0, end) = (time(reply.t0)?, time(reply.end)?);
        if end < t0 {
            return Err(DetailsError("it ends before it starts".into()));
        }
        let gap = SampleGap::from_seconds(reply.gap_s).map_err(|e| DetailsError(e.into()))?;
        let plugin = |plugin: Named| {
            let version = plugin.version.parse();
            Ok((plugin.name, version.map_err(|e| DetailsError(Box::new(e)))?))
        };
        let plugins: Result<_, DetailsError> = reply.plugins.into_iter().map(plugin).collect();
        Ok(Self {
            run: reply.run,
            world: reply.world,
            world_version: reply.world_version,
            t0,
            end,
            gap,
            plugins: plugins?,
            tables: reply.tables,
            rev: reply.rev,
        })
    }

    /// Its id.
    #[must_use]
    pub fn run(&self) -> &str {
        &self.run
    }

    /// The terrain it was played on.
    #[must_use]
    pub fn world(&self) -> &str {
        &self.world
    }

    /// The terrain's version, if it was recorded.
    #[must_use]
    pub fn world_version(&self) -> Option<&str> {
        self.world_version.as_deref()
    }

    /// Mission time at the start of the recording.
    #[must_use]
    pub fn t0(&self) -> MissionTime {
        self.t0
    }

    /// Mission time at its end.
    #[must_use]
    pub fn end(&self) -> MissionTime {
        self.end
    }

    /// The longest time between two samples of a man.
    #[must_use]
    pub fn gap(&self) -> SampleGap {
        self.gap
    }

    /// The plugins whose tables are served, with the versions they were recorded in.
    #[must_use]
    pub fn plugins(&self) -> &BTreeMap<String, Version> {
        &self.plugins
    }

    /// The tables that have rows, and those the viewer makes.
    #[must_use]
    pub fn tables(&self) -> &[TableInfo] {
        &self.tables
    }

    /// Names the state of the run's files and the viewer.
    #[must_use]
    pub fn rev(&self) -> &str {
        &self.rev
    }
}
