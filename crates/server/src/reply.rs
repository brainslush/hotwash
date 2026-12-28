//! The JSON replies and the errors.

use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use hotwash_store::{Run, StoreError};
use hotwash_view_core::SampleGap;
use serde::Serialize;

use crate::gate::{Refused, Served};

/// For what may change, and for every error.
pub(crate) const NO_CACHE: HeaderValue = HeaderValue::from_static("no-cache");

/// The recorder's own default of the setting, for a run that does not have it.
const GAP_S: f64 = 10.0;

#[derive(Serialize)]
pub(crate) struct RunList {
    pub(crate) runs: Vec<Summary>,
}

#[derive(Serialize)]
pub(crate) struct Summary {
    run: String,
    mission: String,
    world: String,
    started_utc: String,
    duration_ms: i64,
}

impl Summary {
    pub(crate) fn new(run: &Run) -> Self {
        let info = run.info();
        Self {
            run: run.id().as_str().to_owned(),
            mission: info.mission.clone(),
            world: info.world.clone(),
            started_utc: info.started_utc.clone(),
            duration_ms: info.end - info.t0,
        }
    }
}

#[derive(Serialize)]
pub(crate) struct Details {
    #[serde(flatten)]
    summary: Summary,
    world_version: Option<String>,
    t0: i64,
    end: i64,
    gap_s: f64,
    plugins: Vec<PluginVersion>,
    tables: Vec<TableInfo>,
    rev: String,
}

#[derive(Serialize)]
struct PluginVersion {
    name: String,
    version: String,
}

#[derive(Serialize)]
struct TableInfo {
    name: String,
    rows: Option<u64>,
    derived: bool,
}

impl Details {
    pub(crate) fn new(served: &Served, rev: String) -> Self {
        let info = served.run().info();
        let gap_s = info.gap_s.filter(|s| SampleGap::from_seconds(*s).is_ok());
        let plugins = served
            .plugins()
            .iter()
            .map(|(name, version)| PluginVersion {
                name: name.clone(),
                version: version.to_string(),
            });
        let recorded = served.files().map(|(name, rows)| TableInfo {
            name: name.as_str().to_owned(),
            rows: Some(rows),
            derived: false,
        });
        let derived = served.derived().map(|name| TableInfo {
            name: name.to_owned(),
            rows: None,
            derived: true,
        });
        Self {
            summary: Summary::new(served.run()),
            world_version: info.world_version.clone(),
            t0: info.t0,
            end: info.end,
            gap_s: gap_s.unwrap_or(GAP_S),
            plugins: plugins.collect(),
            tables: recorded.chain(derived).collect(),
            rev,
        }
    }
}

/// An error as a client sees it. It never repeats what was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
    BadRequest,
    UnknownPath,
    WrongMethod,
    UnknownRun,
    UnknownTable,
    UnknownMinute,
    UnknownMap,
    UnknownPiece,
    NoTime,
    TooLarge,
    Internal,
}

impl Failure {
    fn parts(self) -> (StatusCode, &'static str, &'static str) {
        match self {
            Self::BadRequest => (
                StatusCode::BAD_REQUEST,
                "bad_request",
                "A name or number in this is none the API can have.",
            ),
            Self::UnknownPath => (
                StatusCode::NOT_FOUND,
                "unknown_path",
                "The API has no such path.",
            ),
            Self::WrongMethod => (
                StatusCode::METHOD_NOT_ALLOWED,
                "wrong_method",
                "The API only answers GET and HEAD.",
            ),
            Self::UnknownRun => (
                StatusCode::NOT_FOUND,
                "unknown_run",
                "There is no such finished run.",
            ),
            Self::UnknownTable => (
                StatusCode::NOT_FOUND,
                "unknown_table",
                "The run has no such table.",
            ),
            Self::UnknownMinute => (
                StatusCode::NOT_FOUND,
                "unknown_minute",
                "The run was not recorded in this minute.",
            ),
            Self::UnknownMap => (
                StatusCode::NOT_FOUND,
                "unknown_map",
                "There is no such map.",
            ),
            Self::UnknownPiece => (
                StatusCode::NOT_FOUND,
                "unknown_piece",
                "The map has no such piece.",
            ),
            Self::NoTime => (
                StatusCode::BAD_REQUEST,
                "no_time",
                "The table has no times; ask for the whole table.",
            ),
            Self::TooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "too_large",
                "This is too large for one reply; ask for single minutes.",
            ),
            Self::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "The server could not read this.",
            ),
        }
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        #[derive(Serialize)]
        struct Body {
            error: &'static str,
            message: &'static str,
        }
        let (status, error, message) = self.parts();
        let headers = [(header::CACHE_CONTROL, NO_CACHE)];
        (status, headers, Json(Body { error, message })).into_response()
    }
}

impl From<Refused> for Failure {
    fn from(refused: Refused) -> Self {
        match refused {
            Refused::UnknownTable => Self::UnknownTable,
            Refused::UnknownMinute => Self::UnknownMinute,
            Refused::UnknownPiece => Self::UnknownPiece,
            Refused::NoTime => Self::NoTime,
            Refused::TooLarge => Self::TooLarge,
            Refused::Internal(why) => {
                tracing::error!("cannot give a table or piece: {why}");
                Self::Internal
            }
        }
    }
}

impl From<StoreError> for Failure {
    fn from(why: StoreError) -> Self {
        tracing::error!("cannot read the runs or maps: {why}");
        Self::Internal
    }
}
