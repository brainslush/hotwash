//! Asks the server for a run and its tables (`docs/api.md`).

use std::io::Cursor;

use arrow_array::RecordBatch;
use arrow_ipc::reader::StreamReader;
use gloo_net::http::{Request, Response};
use serde::Deserialize;

use crate::RunDetails;

/// Why there is no answer to show, for people.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ApiError {
    /// The server was not reached.
    #[error("The server does not answer.")]
    NoAnswer,
    /// A minute of a table that has no times.
    #[error("The table has no times.")]
    NoTime,
    /// More rows than one reply may have.
    #[error("These are too many rows to load at once.")]
    TooLarge,
    /// The server refused for another reason, in its own words.
    #[error("{0}")]
    Refused(String),
    /// The reply is not what `docs/api.md` describes.
    #[error("The server's answer cannot be read.")]
    Unreadable,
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

/// Asks for a run's details.
///
/// # Errors
/// [`ApiError`].
pub async fn details(run: &str) -> Result<RunDetails, ApiError> {
    let reply = get(&format!("/api/runs/{}", encoded(run))).await?;
    let json = reply.text().await.map_err(|_| ApiError::NoAnswer)?;
    RunDetails::parse(&json).map_err(|_| ApiError::Unreadable)
}

/// Asks for rows of a table: no batches for one without rows.
///
/// # Errors
/// [`ApiError`].
pub async fn table(
    run: &RunDetails,
    table: &str,
    rows: Rows,
) -> Result<Vec<RecordBatch>, ApiError> {
    let (id, table, rev) = (encoded(run.run()), encoded(table), encoded(run.rev()));
    let minute = match rows {
        Rows::Whole => String::new(),
        Rows::Minute(minute) => format!("/{minute}"),
    };
    let path = format!("/api/runs/{id}/tables/{table}{minute}?rev={rev}");
    let bytes = get(&path).await?.binary().await;
    let bytes = bytes.map_err(|_| ApiError::NoAnswer)?;
    let stream = StreamReader::try_new(Cursor::new(bytes), None);
    let batches: Result<Vec<RecordBatch>, _> = stream.and_then(Iterator::collect);
    let mut batches = batches.map_err(|_| ApiError::Unreadable)?;
    // A table without rows comes without columns. A plugin that reads it must not miss them.
    batches.retain(|rows| rows.num_columns() > 0);
    Ok(batches)
}

async fn get(path: &str) -> Result<Response, ApiError> {
    let reply = Request::get(path).send().await;
    let reply = reply.map_err(|_| ApiError::NoAnswer)?;
    if reply.ok() {
        return Ok(reply);
    }
    let failure = reply.json::<Failure>().await;
    let failure = failure.map_err(|_| ApiError::Unreadable)?;
    Err(match &*failure.error {
        "no_time" => ApiError::NoTime,
        "too_large" => ApiError::TooLarge,
        _ => ApiError::Refused(failure.message),
    })
}

fn encoded(name: &str) -> String {
    js_sys::encode_uri_component(name).into()
}
