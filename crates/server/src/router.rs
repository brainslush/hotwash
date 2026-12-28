//! The requests.

use std::fmt::Write as _;
use std::sync::Arc;

use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderName, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, MethodRouter};
use axum::{Json, Router};
use hotwash_plugin_api::Plugin;
use hotwash_store::{Run, RunId, Runs, TableName};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;
use tower_http::compression::CompressionLayer;
use tower_http::cors::CorsLayer;

use crate::gate::{Gate, Part, Served};
use crate::keep::Keep;
use crate::reply::{Details, Failure, RunList, Summary, NO_CACHE};

/// How many requests read files or derive tables at once; others wait.
const READERS: usize = 8;
const FOR_A_YEAR: HeaderValue = HeaderValue::from_static("public, max-age=31536000, immutable");
const ARROW: HeaderValue = HeaderValue::from_static("application/vnd.apache.arrow.stream");

struct Api {
    runs: Runs,
    gate: Arc<Gate>,
    build: String,
    keep: Keep,
    readers: Arc<Semaphore>,
}

/// The API under `/api` for the finished runs in a folder, with the plugins of this build.
/// `build` names the build and its version: with another one, clients ask again for what they
/// kept.
pub fn router(runs: Runs, plugins: Vec<Box<dyn Plugin>>, build: &str) -> Router {
    let api = Arc::new(Api {
        runs,
        gate: Arc::new(Gate::new(plugins)),
        build: build.to_owned(),
        keep: Keep::new(),
        readers: Arc::new(Semaphore::new(READERS)),
    });
    let only = |route: MethodRouter<Arc<Api>>| {
        route.fallback(|| async {
            let allow = [(header::ALLOW, HeaderValue::from_static("GET, HEAD"))];
            (allow, Failure::WrongMethod)
        })
    };
    let unknown = || any(|| async { Failure::UnknownPath });
    Router::new()
        .route("/api/runs", only(get(list)))
        .route("/api/runs/{run}", only(get(details)))
        .route("/api/runs/{run}/tables/{table}", only(get(whole)))
        .route("/api/runs/{run}/tables/{table}/{minute}", only(get(minute)))
        .route("/api", unknown())
        .route("/api/{*rest}", unknown())
        .layer(CompressionLayer::new())
        .layer(CorsLayer::new().allow_origin(tower_http::cors::Any))
        .with_state(api)
}

type Names<T> = Result<Path<T>, PathRejection>;
type Asked = Result<Query<Rev>, QueryRejection>;

#[derive(Deserialize)]
struct Rev {
    rev: Option<String>,
}

async fn list(State(api): State<Arc<Api>>) -> Result<Response, Failure> {
    api.read(|api| {
        let runs = api.runs.list()?;
        let runs = runs.iter().map(|run| Summary::new(run)).collect();
        Ok(json(RunList { runs }))
    })
    .await
}

async fn details(State(api): State<Arc<Api>>, names: Names<String>) -> Result<Response, Failure> {
    let Path(run) = names.map_err(|_| Failure::BadRequest)?;
    let run = RunId::try_from(run.as_str()).map_err(|_| Failure::BadRequest)?;
    api.read(move |api| {
        let served = api.open(&run)?;
        let rev = api.rev(served.run());
        Ok(json(Details::new(&served, rev)))
    })
    .await
}

async fn whole(
    State(api): State<Arc<Api>>,
    names: Names<(String, String)>,
    asked: Asked,
) -> Result<Response, Failure> {
    let Path((run, table)) = names.map_err(|_| Failure::BadRequest)?;
    api.table(&run, &table, Part::Whole, asked).await
}

async fn minute(
    State(api): State<Arc<Api>>,
    names: Names<(String, String, String)>,
    asked: Asked,
) -> Result<Response, Failure> {
    let Path((run, table, minute)) = names.map_err(|_| Failure::BadRequest)?;
    let minute = minute.parse().map_err(|_| Failure::BadRequest)?;
    api.table(&run, &table, Part::Minute(minute), asked).await
}

impl Api {
    async fn table(
        self: Arc<Self>,
        run: &str,
        table: &str,
        part: Part,
        asked: Asked,
    ) -> Result<Response, Failure> {
        let run = RunId::try_from(run).map_err(|_| Failure::BadRequest)?;
        let table = TableName::try_from(table).map_err(|_| Failure::BadRequest)?;
        let asked = asked.ok().and_then(|Query(q)| q.rev);
        self.read(move |api| {
            let served = api.open(&run)?;
            let rev = api.rev(served.run());
            let stream = api.keep.stream(&served, &rev, &table, part)?;
            let keep = if stream.lasting && asked == Some(rev) {
                FOR_A_YEAR
            } else {
                NO_CACHE
            };
            let headers = [(header::CONTENT_TYPE, ARROW), (header::CACHE_CONTROL, keep)];
            Ok((headers, stream.bytes).into_response())
        })
        .await
    }

    /// Does work that reads files beside the async part, a few at a time.
    async fn read(
        self: Arc<Self>,
        work: impl FnOnce(&Self) -> Result<Response, Failure> + Send + 'static,
    ) -> Result<Response, Failure> {
        // Never closed, so it is always given. The work holds it, not the request: work goes on
        // when its client is gone.
        let reader = self.readers.clone().acquire_owned().await;
        let done = tokio::task::spawn_blocking(move || {
            let _reader = reader;
            work(&self)
        })
        .await;
        done.unwrap_or_else(|e| {
            tracing::error!("a request failed: {e}");
            Err(Failure::Internal)
        })
    }

    fn open(&self, id: &RunId) -> Result<Served, Failure> {
        let run = self.runs.get(id)?.ok_or(Failure::UnknownRun)?;
        Ok(Served::new(self.gate.clone(), run))
    }

    /// A short digest of the build and the run's files.
    fn rev(&self, run: &Run) -> String {
        let mut digest = Sha256::new();
        digest.update(self.build.as_bytes());
        digest.update([0]);
        digest.update(run.stamp().as_str().as_bytes());
        let mut rev = String::new();
        for byte in digest.finalize().iter().take(6) {
            // Writing to a String cannot fail.
            let _ = write!(rev, "{byte:02x}");
        }
        rev
    }
}

fn json(body: impl serde::Serialize) -> Response {
    let headers: [(HeaderName, HeaderValue); 1] = [(header::CACHE_CONTROL, NO_CACHE)];
    (headers, Json(body)).into_response()
}
