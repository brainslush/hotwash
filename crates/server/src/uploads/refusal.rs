//! Why an upload was not taken, as its sender sees it.

use std::io::ErrorKind;

use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use hotwash_store::{Held, InboxError};
use serde_json::{json, Value};

use crate::reply::NO_CACHE;

/// An error of an upload. Unlike others it may say why, since its sender is trusted.
#[derive(Debug)]
pub(super) enum Refusal {
    BadRequest(&'static str),
    NotSigned,
    WrongTime { now: i64, after: i64 },
    WrongBody,
    TooLarge,
    Internal,
    Inbox(InboxError),
}

impl From<InboxError> for Refusal {
    fn from(why: InboxError) -> Self {
        Self::Inbox(why)
    }
}

/// The files as the replies list them.
pub(super) fn files(files: &[Held]) -> Value {
    let one = |f: &Held| json!({"name": f.name, "have": f.have, "bytes": f.bytes});
    files.iter().map(one).collect()
}

impl Refusal {
    /// Status, code, sentence, and what else the sender needs to know.
    fn parts(self) -> (StatusCode, &'static str, &'static str, Value) {
        use StatusCode as S;
        let plain = |status, code, message| (status, code, message, json!({}));
        let internal = || {
            let message = "The server could not do this.";
            plain(S::INTERNAL_SERVER_ERROR, "internal", message)
        };
        let too_large = || {
            let message = "This is larger than allowed.";
            plain(S::PAYLOAD_TOO_LARGE, "too_large", message)
        };
        match self {
            Self::BadRequest(why) | Self::Inbox(InboxError::List(why)) => {
                plain(S::BAD_REQUEST, "bad_request", why)
            }
            Self::NotSigned => plain(
                S::UNAUTHORIZED,
                "not_signed",
                "This is not signed with the right key.",
            ),
            Self::WrongTime { now, after } => (
                S::UNAUTHORIZED,
                "wrong_time",
                "Sign it again with the larger of `now` and `after` plus 1.",
                json!({"now": now, "after": after}),
            ),
            Self::WrongBody => plain(
                S::UNPROCESSABLE_ENTITY,
                "wrong_body",
                "The body is not the one that was signed.",
            ),
            Self::TooLarge | Self::Inbox(InboxError::TooLarge) => too_large(),
            Self::Internal => internal(),
            Self::Inbox(why) => match why {
                InboxError::Unknown => plain(
                    S::NOT_FOUND,
                    "unknown_upload",
                    "There is no such open upload, or no such file in its list.",
                ),
                InboxError::Exists => {
                    plain(S::CONFLICT, "exists", "There is another one of this name.")
                }
                InboxError::NotUploaded => plain(
                    S::CONFLICT,
                    "not_uploaded",
                    "It did not come by upload, so it stays.",
                ),
                InboxError::WrongPlace { have } => (
                    S::CONFLICT,
                    "wrong_place",
                    "The file goes on at `have`.",
                    json!({"have": have}),
                ),
                InboxError::Incomplete(held) => (
                    S::CONFLICT,
                    "incomplete",
                    "Files lack bytes.",
                    json!({"files": files(&held)}),
                ),
                InboxError::WrongDigest(held) => (
                    S::UNPROCESSABLE_ENTITY,
                    "wrong_digest",
                    "Files were not as listed. Send them again.",
                    json!({"files": files(&held)}),
                ),
                InboxError::Unreadable(why) => (
                    S::UNPROCESSABLE_ENTITY,
                    "unreadable",
                    "This viewer cannot read it.",
                    json!({"why": why}),
                ),
                InboxError::Io(why) if full(why.kind()) => {
                    plain(S::INSUFFICIENT_STORAGE, "no_space", "The disk is full.")
                }
                _ => internal(),
            },
        }
    }
}

fn full(why: ErrorKind) -> bool {
    matches!(why, ErrorKind::StorageFull | ErrorKind::QuotaExceeded)
}

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        let (status, error, message, mut body) = self.parts();
        body["error"] = error.into();
        body["message"] = message.into();
        let headers = [(header::CACHE_CONTROL, NO_CACHE)];
        (status, headers, Json(body)).into_response()
    }
}
