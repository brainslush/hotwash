//! What the server says about runs.

use std::collections::BTreeMap;

use hotwash_format::Version;
use hotwash_plugin_api::view_core::{MissionTime, SampleGap};
use serde::Deserialize;

/// A list or details that make no sense.
#[derive(Debug, thiserror::Error)]
#[error("what the server says about runs is wrong: {0}")]
pub struct DetailsError(Box<dyn std::error::Error + Send + Sync>);

/// A run in the list (`docs/api.md`, "Runs").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSummary {
    run: String,
    mission: String,
    world: String,
    started_utc: String,
    length: MissionTime,
}

/// A run's details (`docs/api.md`, "One run").
#[derive(Debug, Clone, PartialEq)]
pub struct RunDetails {
    run: String,
    mission: String,
    world: String,
    started_utc: String,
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
    mission: String,
    world: String,
    started_utc: String,
    world_version: Option<String>,
    t0: i64,
    end: i64,
    gap_s: f64,
    plugins: Vec<Named>,
    tables: Vec<TableInfo>,
    rev: String,
}

#[derive(Deserialize)]
struct ListReply {
    runs: Vec<Listed>,
}

#[derive(Deserialize)]
struct Listed {
    run: String,
    mission: String,
    world: String,
    started_utc: String,
    duration_ms: i64,
}

#[derive(Deserialize)]
struct Named {
    name: String,
    version: String,
}

impl RunSummary {
    /// Reads the server's list, the newest first as it comes.
    ///
    /// # Errors
    /// [`DetailsError`] when it is not what `docs/api.md` describes.
    pub fn parse_list(json: &str) -> Result<Vec<Self>, DetailsError> {
        let reply: ListReply = serde_json::from_str(json).map_err(|e| DetailsError(e.into()))?;
        let summary = |listed: Listed| {
            let length = MissionTime::try_from(listed.duration_ms);
            Ok(Self {
                run: listed.run,
                mission: listed.mission,
                world: listed.world,
                started_utc: listed.started_utc,
                length: length.map_err(|e| DetailsError(e.into()))?,
            })
        };
        reply.runs.into_iter().map(summary).collect()
    }

    /// Its id.
    #[must_use]
    pub fn run(&self) -> &str {
        &self.run
    }

    /// The mission's name.
    #[must_use]
    pub fn mission(&self) -> &str {
        &self.mission
    }

    /// The terrain it was played on.
    #[must_use]
    pub fn world(&self) -> &str {
        &self.world
    }

    /// When the recording started, as the server writes it.
    #[must_use]
    pub fn started_utc(&self) -> &str {
        &self.started_utc
    }

    /// How long it is.
    #[must_use]
    pub fn length(&self) -> MissionTime {
        self.length
    }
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
            mission: reply.mission,
            world: reply.world,
            started_utc: reply.started_utc,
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

    /// The mission's name.
    #[must_use]
    pub fn mission(&self) -> &str {
        &self.mission
    }

    /// When the recording started, as the server writes it.
    #[must_use]
    pub fn started_utc(&self) -> &str {
        &self.started_utc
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
