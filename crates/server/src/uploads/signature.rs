//! Whose requests are taken, and each only once.

use std::str::FromStr;
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::http::request::Parts;
use base64::prelude::{Engine as _, BASE64_STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};

use super::refusal::Refusal;

/// Keeps what is signed here apart from anything else the key signs.
const PURPOSE: &str = "hotwash-upload-v1";
/// How far the sender's clock may be off, ms.
const OFF: u64 = 5 * 60 * 1000;

/// The public key of whoever may send runs and maps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadKey(VerifyingKey);

/// The text is no public key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("this is no key like ed25519:<32 bytes in base64>")]
pub struct UploadKeyError;

impl FromStr for UploadKey {
    type Err = UploadKeyError;

    fn from_str(text: &str) -> Result<Self, UploadKeyError> {
        let bytes = text.trim().strip_prefix("ed25519:");
        let bytes = bytes.and_then(|b| BASE64_STANDARD.decode(b).ok());
        let bytes = bytes.and_then(|b| <[u8; 32]>::try_from(b).ok());
        let key = bytes.and_then(|b| VerifyingKey::from_bytes(&b).ok());
        // Anybody can sign for a weak one.
        let key = key.filter(|key| !key.is_weak());
        key.map(Self).ok_or(UploadKeyError)
    }
}

/// Lets in what the key signed.
#[derive(Debug)]
pub(super) struct Door {
    key: UploadKey,
    /// The time of the last request let in, at first that of the start. Later ones must have a
    /// later time, so one that somebody caught is of no use, and nothing else has to be kept.
    last: Mutex<i64>,
}

impl Door {
    pub(super) fn new(key: UploadKey) -> Self {
        let last = Mutex::new(now());
        Self { key, last }
    }

    /// Lets a request in by its headers alone, and gives the digest its body must have, in hex.
    pub(super) fn admit(&self, request: &Parts) -> Result<String, Refusal> {
        let header = |name| request.headers.get(name).and_then(|v| v.to_str().ok());
        let signed = || {
            let time = header("x-hotwash-time")?;
            let sha256 = header("x-hotwash-sha256")?;
            let signature = BASE64_STANDARD
                .decode(header("x-hotwash-signature")?)
                .ok()?;
            let signature = Signature::from_slice(&signature).ok()?;
            let (method, path) = (&request.method, request.uri.path_and_query()?);
            let text = format!("{PURPOSE}\n{method}\n{path}\n{time}\n{sha256}");
            let key = &self.key.0;
            key.verify_strict(text.as_bytes(), &signature).ok()?;
            Some((time.parse().ok()?, sha256.to_owned()))
        };
        let (time, sha256) = signed().ok_or(Refusal::NotSigned)?;
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        let now = now();
        if now.abs_diff(time) > OFF || time <= *last {
            if *last > now && last.abs_diff(now) > OFF {
                tracing::warn!(
                    "no upload can be taken: this machine's clock was ahead and was set back; \
                     start the viewer again"
                );
            }
            return Err(Refusal::WrongTime { now, after: *last });
        }
        *last = time;
        Ok(sha256)
    }
}

/// Unix time in ms.
fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}
