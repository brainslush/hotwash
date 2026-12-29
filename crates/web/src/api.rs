//! Asks the server for a run and its tables (`docs/api.md`).

use std::future::Future;
use std::io::Cursor;

use arrow_array::RecordBatch;
use arrow_ipc::reader::StreamReader;
use gloo_net::http::{Request, Response};
use serde::Deserialize;
use wasm_bindgen_futures::JsFuture;

use web_sys::AbortSignal;

use crate::wanted::wait_ms;
use crate::{RunDetails, RunSummary};

/// How often something is asked for again that the server could not do.
const BROKEN_TRIES: u16 = 2;

/// Why there is no answer to show, for people.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ApiError {
    /// The server was not reached.
    #[error("The server does not answer.")]
    NoAnswer,
    /// There is no such finished run.
    #[error("There is no such finished run.")]
    UnknownRun,
    /// A minute of a table that has no times.
    #[error("The table has no times.")]
    NoTime,
    /// More rows than one reply may have.
    #[error("These are too many rows to load at once.")]
    TooLarge,
    /// The server refused for another reason, in its own words.
    #[error("{0}")]
    Refused(String),
    /// The server could not do it, in its own words. It may next time.
    #[error("{0}")]
    Broken(String),
    /// The reply is not what `docs/api.md` describes.
    #[error("The server's answer cannot be read.")]
    Unreadable,
}

impl ApiError {
    /// Whether another try may bring an answer, after so many before this one that did not. What
    /// the server cannot read may be damaged for good, and must not hold up all else.
    #[must_use]
    pub fn is_passing(&self, failures: u16) -> bool {
        match self {
            Self::NoAnswer | Self::Unreadable => true,
            Self::Broken(_) => failures < BROKEN_TRIES,
            _ => false,
        }
    }
}

/// Which rows of a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rows {
    /// All.
    Whole,
    /// Those of a minute of mission time.
    Minute(u32),
}

#[derive(Deserialize)]
struct Failure {
    error: String,
    message: String,
}

/// Asks for the finished runs, the newest first.
///
/// # Errors
/// [`ApiError`].
pub async fn runs() -> Result<Vec<RunSummary>, ApiError> {
    let reply = get("/api/runs", None).await?;
    let json = reply.text().await.map_err(|_| ApiError::NoAnswer)?;
    RunSummary::parse_list(&json).map_err(|_| ApiError::Unreadable)
}

/// Asks for a run's details.
///
/// # Errors
/// [`ApiError`].
pub async fn details(run: &str) -> Result<RunDetails, ApiError> {
    let reply = get(&format!("/api/runs/{}", encoded(run)), None).await?;
    let json = reply.text().await.map_err(|_| ApiError::NoAnswer)?;
    RunDetails::parse(&json).map_err(|_| ApiError::Unreadable)
}

/// Asks for rows of a table: no batches for one without rows. `stop` can end the request early,
/// which counts as no answer.
///
/// # Errors
/// [`ApiError`].
pub async fn table(
    run: &RunDetails,
    table: &str,
    rows: Rows,
    stop: Option<&AbortSignal>,
) -> Result<Vec<RecordBatch>, ApiError> {
    let (id, table, rev) = (encoded(run.run()), encoded(table), encoded(run.rev()));
    let minute = match rows {
        Rows::Whole => String::new(),
        Rows::Minute(minute) => format!("/{minute}"),
    };
    let path = format!("/api/runs/{id}/tables/{table}{minute}?rev={rev}");
    let bytes = get(&path, stop).await?.binary().await;
    let bytes = bytes.map_err(|_| ApiError::NoAnswer)?;
    let stream = StreamReader::try_new(Cursor::new(bytes), None);
    let batches: Result<Vec<RecordBatch>, _> = stream.and_then(Iterator::collect);
    let mut batches = batches.map_err(|_| ApiError::Unreadable)?;
    // A table without rows comes without columns. A plugin that reads it must not miss them.
    batches.retain(|rows| rows.num_columns() > 0);
    Ok(batches)
}

/// Asks until there is an answer that another try would not change, and waits longer each time.
/// `failed` gets why there is none yet, and nothing once there is one.
pub(crate) async fn patiently<T, F>(
    ask: impl Fn() -> F,
    failed: impl Fn(Option<ApiError>),
) -> Result<T, ApiError>
where
    F: Future<Output = Result<T, ApiError>>,
{
    let mut failures = 0_u16;
    loop {
        match ask().await {
            Err(why) if why.is_passing(failures) => failed(Some(why)),
            answer => {
                if failures > 0 {
                    failed(None);
                }
                return answer;
            }
        }
        sleep(wait_ms(failures)).await;
        failures = failures.saturating_add(1);
    }
}

/// Waits.
pub(crate) async fn sleep(ms: f64) {
    let wait = js_sys::Promise::new(&mut |done, _| {
        #[expect(clippy::cast_possible_truncation, reason = "half a minute at most")]
        let ms = ms as i32;
        if let Some(window) = web_sys::window() {
            // Fails only for something that cannot be called.
            let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&done, ms);
        }
    });
    // The promise is never refused.
    let _ = JsFuture::from(wait).await;
}

async fn get(path: &str, stop: Option<&AbortSignal>) -> Result<Response, ApiError> {
    let reply = Request::get(path).abort_signal(stop).send().await;
    let reply = reply.map_err(|_| ApiError::NoAnswer)?;
    if reply.ok() {
        return Ok(reply);
    }
    let failure = reply.json::<Failure>().await;
    let failure = failure.map_err(|_| ApiError::Unreadable)?;
    Err(match &*failure.error {
        "unknown_run" => ApiError::UnknownRun,
        "no_time" => ApiError::NoTime,
        "too_large" => ApiError::TooLarge,
        "internal" => ApiError::Broken(failure.message),
        _ => ApiError::Refused(failure.message),
    })
}

fn encoded(name: &str) -> String {
    js_sys::encode_uri_component(name).into()
}

/// The browser's clock: it never goes back.
pub(crate) fn now_ms() -> f64 {
    let clock = web_sys::window().and_then(|window| window.performance());
    clock.map_or_else(js_sys::Date::now, |clock| clock.now())
}
