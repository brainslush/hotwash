//! Runs and map packs from the one sender whose key the viewer has.
//!
//! What may be done with them is decided in `hotwash_store::Inbox`; here it is decided who may ask
//! and what the sender is told.

mod refusal;
mod signature;

use std::path::PathBuf;
use std::sync::Arc;

use axum::body::{Body, Bytes};
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{post, put, MethodRouter};
use axum::{Json, Router};
use hotwash_store::{
    Checksum, Inbox, InboxError, Maps, Progress, RunId, Runs, Target, TerrainName,
};
use http_body_util::{BodyExt as _, LengthLimitError, Limited};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest as _, Sha256};
use tokio::sync::Semaphore;

use crate::map::PARTS;
use crate::reply::{Failure, NO_CACHE};
use crate::router::hex;
use refusal::Refusal;
use signature::Door;
pub use signature::{UploadKey, UploadKeyError};

/// Bytes of a list.
const LIST: usize = 1 << 20;
/// Bytes of a piece. It is kept in memory until it is checked.
const PIECE: usize = 4 << 20;

/// Who may send runs and maps, and where they go.
#[derive(Debug)]
pub struct Uploads {
    door: Door,
    inbox: Inbox,
    folders: [PathBuf; 2],
}

/// A folder for uploads that cannot be written to.
#[derive(Debug, thiserror::Error)]
#[error("cannot write to the folder {}, which uploads need: {source}", folder.display())]
pub struct NotWritable {
    folder: PathBuf,
    source: std::io::Error,
}

impl Uploads {
    /// Takes what the holder of `key` sends into the folders that the viewer reads `runs` and
    /// `maps` from. Only requests made from now on are taken.
    #[must_use]
    pub fn new(key: UploadKey, runs: PathBuf, maps: PathBuf) -> Self {
        Self {
            door: Door::new(key),
            folders: [runs.clone(), maps.clone()],
            inbox: Inbox::new(runs, maps, PARTS.to_vec()),
        }
    }

    /// Looks whether the folders can be written to, and deletes uploads that were given up.
    ///
    /// # Errors
    /// [`NotWritable`] names the first folder that cannot.
    pub fn prepare(&self) -> Result<(), NotWritable> {
        for folder in &self.folders {
            let probe = folder.join(".writable");
            let written = std::fs::write(&probe, "").and_then(|()| std::fs::remove_file(&probe));
            written.map_err(|source| NotWritable {
                folder: folder.clone(),
                source,
            })?;
        }
        if let Err(why) = self.inbox.sweep() {
            tracing::warn!("cannot tidy up old uploads: {why}");
        }
        Ok(())
    }
}

/// What the requests work with.
struct Desk {
    uploads: Uploads,
    runs: Arc<Runs>,
    maps: Arc<Maps>,
    /// The inbox does one thing at a time, so more would only wait on threads.
    place: Arc<Semaphore>,
}

type Shared = State<Arc<Desk>>;
type Names<T> = Result<Path<T>, PathRejection>;

/// The requests under `/api/uploads`.
pub(crate) fn routes(uploads: Uploads, runs: Arc<Runs>, maps: Arc<Maps>) -> Router {
    let only = |route: MethodRouter<Arc<Desk>>, methods: &'static str| {
        route.fallback(move || async move {
            let allow = [(header::ALLOW, HeaderValue::from_static(methods))];
            (allow, Failure::WrongMethod)
        })
    };
    let run = put(begin_run).delete(remove_run);
    Router::new()
        .route("/api/uploads/runs/{run}", only(run, "PUT, DELETE"))
        .route(
            "/api/uploads/runs/{run}/files/{file}",
            only(put(append_run), "PUT"),
        )
        .route(
            "/api/uploads/runs/{run}/finish",
            only(post(finish_run), "POST"),
        )
        .route(
            "/api/uploads/maps/{terrain}/{version}",
            only(put(begin_map), "PUT"),
        )
        .route(
            "/api/uploads/maps/{terrain}/{version}/files/{file}",
            only(put(append_map), "PUT"),
        )
        .route(
            "/api/uploads/maps/{terrain}/{version}/finish",
            only(post(finish_map), "POST"),
        )
        .with_state(Arc::new(Desk {
            uploads,
            runs,
            maps,
            place: Arc::new(Semaphore::new(1)),
        }))
}

#[derive(Deserialize)]
struct From {
    from: u64,
}

type Place = Result<Query<From>, QueryRejection>;

async fn begin_run(State(desk): Shared, names: Names<String>, request: Request) -> Response {
    let target = names.ok().and_then(|Path(run)| run_target(&run));
    desk.begin(target, request).await
}

async fn begin_map(
    State(desk): Shared,
    names: Names<(String, String)>,
    request: Request,
) -> Response {
    let target = names.ok().and_then(|Path(names)| map_target(&names));
    desk.begin(target, request).await
}

async fn append_run(
    State(desk): Shared,
    names: Names<(String, String)>,
    from: Place,
    request: Request,
) -> Response {
    let file = names.ok();
    let file = file.and_then(|Path((run, file))| Some((run_target(&run)?, file)));
    desk.append(file, from, request).await
}

async fn append_map(
    State(desk): Shared,
    names: Names<(String, String, String)>,
    from: Place,
    request: Request,
) -> Response {
    let file = names
        .ok()
        .and_then(|Path((terrain, version, file))| Some((map_target(&(terrain, version))?, file)));
    desk.append(file, from, request).await
}

async fn finish_run(State(desk): Shared, names: Names<String>, request: Request) -> Response {
    let target = names.ok().and_then(|Path(run)| run_target(&run));
    desk.finish(target, request).await
}

async fn finish_map(
    State(desk): Shared,
    names: Names<(String, String)>,
    request: Request,
) -> Response {
    let target = names.ok().and_then(|Path(names)| map_target(&names));
    desk.finish(target, request).await
}

async fn remove_run(State(desk): Shared, names: Names<String>, request: Request) -> Response {
    let run = names.ok().and_then(|Path(run)| RunId::try_from(&*run).ok());
    desk.answer(request, 0, move |desk, _| {
        let run = run.ok_or(NO_NAME)?;
        desk.uploads.inbox.remove(&run)?;
        desk.runs.look_now();
        tracing::info!(run = run.as_str(), "taken out");
        Ok(StatusCode::NO_CONTENT.into_response())
    })
    .await
}

const NO_NAME: Refusal = Refusal::BadRequest("A name in the path is none there can be.");

fn run_target(run: &str) -> Option<Target> {
    RunId::try_from(run).ok().map(Target::Run)
}

fn map_target((terrain, version): &(String, String)) -> Option<Target> {
    let version: Checksum = version.parse().ok()?;
    Some(Target::Map(TerrainName::new(terrain).ok()?, version))
}

impl Desk {
    async fn begin(self: Arc<Self>, target: Option<Target>, request: Request) -> Response {
        self.answer(request, LIST, move |desk, list| {
            let target = target.ok_or(NO_NAME)?;
            let progress = desk.uploads.inbox.begin(&target, list)?;
            Ok(desk.progress(&target, &progress))
        })
        .await
    }

    async fn append(
        self: Arc<Self>,
        file: Option<(Target, String)>,
        from: Place,
        request: Request,
    ) -> Response {
        self.answer(request, PIECE, move |desk, piece| {
            let (target, file) = file.ok_or(NO_NAME)?;
            let from = from.map_err(|_| Refusal::BadRequest("`from` must be a number of bytes."));
            let Query(From { from }) = from?;
            if piece.is_empty() {
                return Err(Refusal::BadRequest("A piece has at least one byte."));
            }
            let progress = desk.uploads.inbox.append(&target, &file, from, piece)?;
            Ok(desk.progress(&target, &progress))
        })
        .await
    }

    async fn finish(self: Arc<Self>, target: Option<Target>, request: Request) -> Response {
        self.answer(request, 0, move |desk, _| {
            let target = target.ok_or(NO_NAME)?;
            let progress = desk.uploads.inbox.finish(&target)?;
            desk.runs.look_now();
            match &target {
                Target::Run(run) => tracing::info!(run = run.as_str(), "uploaded"),
                Target::Map(terrain, version) => tracing::info!("uploaded map {terrain}/{version}"),
            }
            Ok(desk.progress(&target, &progress))
        })
        .await
    }

    /// Does work for a request that is signed, with a body of at most `limit` bytes. Nothing of the
    /// body is read before that is clear.
    async fn answer(
        self: Arc<Self>,
        request: Request,
        limit: usize,
        work: impl FnOnce(&Self, &[u8]) -> Result<Response, Refusal> + Send + 'static,
    ) -> Response {
        let (parts, body) = request.into_parts();
        let body = match self.uploads.door.admit(&parts) {
            Ok(sha256) => read(body, limit, &sha256).await,
            Err(why) => Err(why),
        };
        let body = match body {
            Ok(body) => body,
            Err(why) => return why.into_response(),
        };
        // Never closed, so it is always given. The work holds it, not the request.
        let place = self.place.clone().acquire_owned().await;
        let done = tokio::task::spawn_blocking(move || {
            let _place = place;
            work(&self, &body)
        });
        let done = done.await.unwrap_or_else(|why| {
            tracing::error!("an upload failed: {why}");
            Err(Refusal::Internal)
        });
        if let Err(Refusal::Inbox(why)) = &done {
            log(why);
        }
        done.into_response()
    }

    fn progress(&self, target: &Target, progress: &Progress) -> Response {
        let (state, files, missing_map) = match progress {
            Progress::Open(files) => ("open", refusal::files(files), Value::Null),
            Progress::Shown => ("shown", json!([]), self.missing_map(target)),
        };
        let body = json!({"state": state, "files": files, "missing_map": missing_map});
        ([(header::CACHE_CONTROL, NO_CACHE)], Json(body)).into_response()
    }

    /// The map a run needs and the viewer does not have.
    fn missing_map(&self, target: &Target) -> Value {
        let Target::Run(run) = target else {
            return Value::Null;
        };
        let run = match self.runs.get(run) {
            Ok(Some(run)) => run,
            Ok(None) => return Value::Null,
            Err(why) => {
                tracing::error!("cannot read the runs: {why}");
                return Value::Null;
            }
        };
        // The game could not play a terrain without a proper name.
        let Ok(terrain) = TerrainName::new(&run.info().world) else {
            return Value::Null;
        };
        let version = run.info().world_version.as_deref();
        let version = version.and_then(|v| v.parse::<Checksum>().ok());
        let there = match version {
            Some(version) => matches!(self.maps.get(&terrain, version), Ok(Some(_))),
            None => self.maps.versions(&terrain).is_ok_and(|v| !v.is_empty()),
        };
        if there {
            return Value::Null;
        }
        json!({"terrain": terrain.as_str(), "version": version.map(|v| v.to_string())})
    }
}

/// The whole body, if it is the one that was signed.
async fn read(body: Body, limit: usize, sha256: &str) -> Result<Bytes, Refusal> {
    let body = Limited::new(body, limit).collect().await;
    let body = body.map_err(|why| {
        if why.is::<LengthLimitError>() {
            Refusal::TooLarge
        } else {
            Refusal::BadRequest("The body broke off.")
        }
    })?;
    let body = body.to_bytes();
    if hex(&Sha256::digest(&body)) == sha256 {
        Ok(body)
    } else {
        Err(Refusal::WrongBody)
    }
}

/// What the owner of the viewer should know. The rest is between it and the sender.
fn log(why: &InboxError) {
    match why {
        InboxError::Io(why) => tracing::error!("an upload cannot be written: {why}"),
        InboxError::Unreadable(why) => tracing::warn!("an upload cannot be read: {why}"),
        _ => {}
    }
}
