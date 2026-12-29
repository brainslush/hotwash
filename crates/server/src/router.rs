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
use hotwash_store::{Checksum, Maps, RunId, Runs, Stamp, TableName, TerrainName};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;
use tower_http::compression::CompressionLayer;
use tower_http::cors::CorsLayer;

use crate::gate::{Foreign, Gate, Part, Served};
use crate::keep::{Keep, Layer, Stream};
use crate::map::{MapDetails, Opened, Piece, Versions};
use crate::reply::{Details, Failure, RunList, Summary, NO_CACHE};

/// How many requests read files or derive tables at once; others wait.
const READERS: usize = 8;
const FOR_A_YEAR: HeaderValue = HeaderValue::from_static("public, max-age=31536000, immutable");
const BYTES: HeaderValue = HeaderValue::from_static("application/octet-stream");
const ARROW: HeaderValue = HeaderValue::from_static("application/vnd.apache.arrow.stream");

struct Api {
    runs: Runs,
    maps: Maps,
    gate: Arc<Gate>,
    build: String,
    keep: Keep,
    readers: Arc<Semaphore>,
}

/// The API under `/api` for a folder of finished runs and one of map packs, with the plugins of
/// this build. `foreign` says what happens with the tables of other plugins.
/// `build` names the build and its version: with another one, clients ask again for what they
/// kept.
pub fn router(
    runs: Runs,
    maps: Maps,
    plugins: Vec<Box<dyn Plugin>>,
    foreign: Foreign,
    build: &str,
) -> Router {
    // What a plugin derives may depend on what it can read.
    let build = match foreign {
        Foreign::Hidden => build.to_owned(),
        Foreign::Shown => {
            tracing::warn!(
                "serving tables of plugins this build does not know; only for your own machine"
            );
            format!("{build}, all tables")
        }
    };
    let api = Arc::new(Api {
        runs,
        maps,
        gate: Arc::new(Gate::new(plugins, foreign)),
        build,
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
        .route("/api/maps/{terrain}", only(get(versions)))
        .route("/api/maps/{terrain}/{version}", only(get(map)))
        .route(
            "/api/maps/{terrain}/{version}/heights/{level}/{x}/{y}",
            only(get(heights)),
        )
        .route(
            "/api/maps/{terrain}/{version}/shapes/{level}/{x}/{y}",
            only(get(shapes)),
        )
        .route(
            "/api/maps/{terrain}/{version}/rocks/{x}/{y}",
            only(get(rocks)),
        )
        .route("/api", unknown())
        .route("/api/{*rest}", unknown())
        .layer(CompressionLayer::new())
        .layer(CorsLayer::new().allow_origin(tower_http::cors::Any))
        .with_state(api)
}

type Names<T> = Result<Path<T>, PathRejection>;
/// Terrain, version, level, x and y.
type PieceName = (String, String, u8, u32, u32);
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
        let rev = api.rev(served.run().stamp());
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

async fn versions(State(api): State<Arc<Api>>, names: Names<String>) -> Result<Response, Failure> {
    let Path(terrain) = names.map_err(|_| Failure::BadRequest)?;
    let terrain = TerrainName::new(&terrain).map_err(|_| Failure::BadRequest)?;
    api.read(move |api| {
        let versions = api.maps.versions(&terrain)?;
        if versions.is_empty() {
            return Err(Failure::UnknownMap);
        }
        let versions = versions.iter().map(Checksum::to_string).collect();
        Ok(json(Versions { versions }))
    })
    .await
}

async fn map(
    State(api): State<Arc<Api>>,
    names: Names<(String, String)>,
) -> Result<Response, Failure> {
    let Path((terrain, version)) = names.map_err(|_| Failure::BadRequest)?;
    let work =
        |_: &Api, opened: &Opened, rev: &str| Ok(json(MapDetails::new(opened, rev.to_owned())));
    api.map(&terrain, &version, work).await
}

async fn heights(
    State(api): State<Arc<Api>>,
    names: Names<PieceName>,
    asked: Asked,
) -> Result<Response, Failure> {
    api.piece(Layer::Heights, names, asked).await
}

async fn shapes(
    State(api): State<Arc<Api>>,
    names: Names<PieceName>,
    asked: Asked,
) -> Result<Response, Failure> {
    api.piece(Layer::Shapes, names, asked).await
}

async fn rocks(
    State(api): State<Arc<Api>>,
    names: Names<(String, String, u32, u32)>,
    asked: Asked,
) -> Result<Response, Failure> {
    let names = names.map(|Path((terrain, version, x, y))| Path((terrain, version, 0, x, y)));
    api.piece(Layer::Rocks, names, asked).await
}

impl Stream {
    /// The reply. Only one that lasts and was asked for with the current `rev` may be kept.
    fn reply(self, kind: HeaderValue, asked: Asked, rev: &str) -> Response {
        let keep = match asked {
            Ok(Query(Rev { rev: Some(asked) })) if self.lasting && asked == rev => FOR_A_YEAR,
            _ => NO_CACHE,
        };
        let headers = [(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, keep)];
        (headers, self.bytes).into_response()
    }
}

impl Api {
    /// A piece of a map.
    async fn piece(
        self: Arc<Self>,
        layer: Layer,
        names: Names<PieceName>,
        asked: Asked,
    ) -> Result<Response, Failure> {
        let Path((terrain, version, level, x, y)) = names.map_err(|_| Failure::BadRequest)?;
        let kind = match layer {
            Layer::Heights => BYTES,
            Layer::Shapes | Layer::Rocks => ARROW,
        };
        let work = move |api: &Self, opened: &Opened, rev: &str| {
            let piece = api.keep.piece(opened, rev, layer, Piece { level, x, y })?;
            Ok(piece.reply(kind, asked, rev))
        };
        self.map(&terrain, &version, work).await
    }

    /// Does work on a map.
    async fn map(
        self: Arc<Self>,
        terrain: &str,
        version: &str,
        work: impl FnOnce(&Self, &Opened, &str) -> Result<Response, Failure> + Send + 'static,
    ) -> Result<Response, Failure> {
        let terrain = TerrainName::new(terrain).map_err(|_| Failure::BadRequest)?;
        let version: Checksum = version.parse().map_err(|_| Failure::BadRequest)?;
        self.read(move |api| {
            let map = api.maps.get(&terrain, version)?;
            let map = map.ok_or(Failure::UnknownMap)?;
            let rev = api.rev(map.stamp());
            work(api, &api.keep.open(map, &rev)?, &rev)
        })
        .await
    }

    async fn table(
        self: Arc<Self>,
        run: &str,
        table: &str,
        part: Part,
        asked: Asked,
    ) -> Result<Response, Failure> {
        let run = RunId::try_from(run).map_err(|_| Failure::BadRequest)?;
        let table = TableName::try_from(table).map_err(|_| Failure::BadRequest)?;
        self.read(move |api| {
            let served = api.open(&run)?;
            let rev = api.rev(served.run().stamp());
            let stream = api.keep.stream(&served, &rev, &table, part)?;
            Ok(stream.reply(ARROW, asked, &rev))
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

    /// A short digest of the build and the files of a run or map.
    fn rev(&self, files: &Stamp) -> String {
        let mut digest = Sha256::new();
        digest.update(self.build.as_bytes());
        digest.update([0]);
        digest.update(files.as_str().as_bytes());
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
