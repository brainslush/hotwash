//! The requests.

use std::fmt::Write as _;
use std::sync::Arc;

use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, MethodRouter};
use axum::{Json, Router};
use hotwash_plugin_api::Plugin;
use hotwash_store::{Checksum, Maps, RunId, Runs, Stamp, TableName, TerrainName};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;
use tower_http::compression::predicate::{NotForContentType, Predicate as _};
use tower_http::compression::{CompressionLayer, DefaultPredicate};
use tower_http::cors::CorsLayer;

use crate::coding::Coding;
use crate::gate::{Foreign, Gate, Part, Served};
use crate::keep::{Keep, Layer, Stream};
use crate::map::{MapDetails, Opened, Piece, Versions};
use crate::reply::{Details, Failure, RunList, Summary, NO_CACHE};
use crate::uploads::{self, Uploads};

/// How many requests read files or derive tables at once; others wait.
const READERS: usize = 8;
/// How many of them derive tables, which may take seconds.
const DERIVERS: usize = 2;
const FOR_A_YEAR: HeaderValue = HeaderValue::from_static("public, max-age=31536000, immutable");
const BYTES: &str = "application/octet-stream";
const ARROW: &str = "application/vnd.apache.arrow.stream";

struct Api {
    runs: Arc<Runs>,
    maps: Arc<Maps>,
    gate: Arc<Gate>,
    build: String,
    keep: Keep,
    readers: Arc<Semaphore>,
    derivers: Arc<Semaphore>,
}

/// The API under `/api` for a folder of finished runs and one of map packs, with the plugins of
/// this build. `foreign` says what happens with the tables of other plugins.
/// `build` names the build and its version: with another one, clients ask again for what they
/// kept. Runs and maps can be sent to it only with `uploads`, whose folders are those of `runs`
/// and `maps`.
pub fn router(
    runs: Runs,
    maps: Maps,
    plugins: Vec<Box<dyn Plugin>>,
    foreign: Foreign,
    build: &str,
    uploads: Option<Uploads>,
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
    let (runs, maps) = (Arc::new(runs), Arc::new(maps));
    let uploads = uploads.map(|uploads| uploads::routes(uploads, runs.clone(), maps.clone()));
    let api = Arc::new(Api {
        runs,
        maps,
        gate: Arc::new(Gate::new(plugins, foreign)),
        build,
        keep: Keep::new(),
        readers: Arc::new(Semaphore::new(READERS)),
        derivers: Arc::new(Semaphore::new(DERIVERS)),
    });
    let only = |route: MethodRouter<Arc<Api>>| {
        route.fallback(|| async {
            let allow = [(header::ALLOW, HeaderValue::from_static("GET, HEAD"))];
            (allow, Failure::WrongMethod)
        })
    };
    // Rows and pieces are kept packed (`coding`); this is for the JSON.
    let not_packed = DefaultPredicate::new()
        .and(NotForContentType::const_new(ARROW))
        .and(NotForContentType::const_new(BYTES));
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
        .layer(CompressionLayer::new().compress_when(not_packed))
        .layer(CorsLayer::new().allow_origin(tower_http::cors::Any))
        .with_state(api)
        .merge(uploads.unwrap_or_default())
}

type Names<T> = Result<Path<T>, PathRejection>;
/// Terrain, version, level, x and y.
type PieceName = (String, String, u8, u32, u32);
type Revs = Result<Query<Rev>, QueryRejection>;

#[derive(Deserialize)]
struct Rev {
    rev: Option<String>,
}

/// What a request for rows or a piece says beside its path.
struct Asked {
    rev: Option<String>,
    coding: Coding,
}

impl Asked {
    fn new(rev: Revs, headers: &HeaderMap) -> Self {
        Self {
            rev: rev.ok().and_then(|Query(Rev { rev })| rev),
            coding: Coding::of(headers),
        }
    }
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
    rev: Revs,
    headers: HeaderMap,
) -> Result<Response, Failure> {
    let asked = Asked::new(rev, &headers);
    let Path((run, table)) = names.map_err(|_| Failure::BadRequest)?;
    api.table(&run, &table, Part::Whole, asked).await
}

async fn minute(
    State(api): State<Arc<Api>>,
    names: Names<(String, String, String)>,
    rev: Revs,
    headers: HeaderMap,
) -> Result<Response, Failure> {
    let asked = Asked::new(rev, &headers);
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
    rev: Revs,
    headers: HeaderMap,
) -> Result<Response, Failure> {
    let asked = Asked::new(rev, &headers);
    api.piece(Layer::Heights, names, asked).await
}

async fn shapes(
    State(api): State<Arc<Api>>,
    names: Names<PieceName>,
    rev: Revs,
    headers: HeaderMap,
) -> Result<Response, Failure> {
    let asked = Asked::new(rev, &headers);
    api.piece(Layer::Shapes, names, asked).await
}

async fn rocks(
    State(api): State<Arc<Api>>,
    names: Names<(String, String, u32, u32)>,
    rev: Revs,
    headers: HeaderMap,
) -> Result<Response, Failure> {
    let asked = Asked::new(rev, &headers);
    let names = names.map(|Path((terrain, version, x, y))| Path((terrain, version, 0, x, y)));
    api.piece(Layer::Rocks, names, asked).await
}

impl Stream {
    /// The reply. Only one that lasts and was asked for with the current `rev` may be kept.
    fn reply(self, kind: &'static str, asked: &Asked, rev: &str) -> Response {
        let is_current = asked.rev.as_deref() == Some(rev);
        let keep = if self.lasting && is_current {
            FOR_A_YEAR
        } else {
            NO_CACHE
        };
        let headers = [
            (header::CONTENT_TYPE, HeaderValue::from_static(kind)),
            (header::CACHE_CONTROL, keep),
            (header::VARY, HeaderValue::from_static("accept-encoding")),
        ];
        let coding = self.packed.coding.header();
        let coding = coding.map(|coding| [(header::CONTENT_ENCODING, coding)]);
        (headers, coding, self.packed.bytes).into_response()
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
            let piece = Piece { level, x, y };
            let piece = api.keep.piece(opened, rev, layer, piece, asked.coding)?;
            Ok(piece.reply(kind, &asked, rev))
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
        // None if a plugin has to derive it first and that is not allowed yet.
        let work = move |api: &Self, may_derive: bool| {
            let served = api.open(&run)?;
            let rev = api.rev(served.run().stamp());
            let coding = asked.coding;
            if !may_derive && api.keep.must_derive(&served, &rev, &table, part, coding) {
                return Ok(None);
            }
            let stream = api.keep.stream(&served, &rev, &table, part, coding)?;
            Ok(Some(stream.reply(ARROW, &asked, &rev)))
        };
        let work = Arc::new(work);
        let at_once = work.clone();
        let reply = self.clone().read(move |api| at_once(api, false)).await?;
        if let Some(reply) = reply {
            return Ok(reply);
        }
        // Before a place among the readers, so that those who wait for this one leave them to
        // others. The work holds it, as in `read`.
        let deriver = self.derivers.clone().acquire_owned().await;
        let derive = move |api: &Self| {
            let _deriver = deriver;
            work(api, true)
        };
        self.read(derive).await?.ok_or(Failure::Internal)
    }

    /// Does work that reads files beside the async part, a few at a time.
    async fn read<T: Send + 'static>(
        self: Arc<Self>,
        work: impl FnOnce(&Self) -> Result<T, Failure> + Send + 'static,
    ) -> Result<T, Failure> {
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
        hex(&digest.finalize()[..6])
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    let mut text = String::new();
    for byte in bytes {
        // Writing to a String cannot fail.
        let _ = write!(text, "{byte:02x}");
    }
    text
}

fn json(body: impl serde::Serialize) -> Response {
    let headers: [(HeaderName, HeaderValue); 1] = [(header::CACHE_CONTROL, NO_CACHE)];
    (headers, Json(body)).into_response()
}
