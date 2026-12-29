//! How rows and pieces are packed for the way. Done here and not by a layer around the requests, so
//! that a kept reply is kept packed.

use std::io::Write as _;

use axum::body::Bytes;
use axum::http::{header, HeaderMap, HeaderValue};

/// Smaller ones are not worth it.
const MIN_BYTES: usize = 1024;
/// Packs almost as small as slower ones, for numbers.
const ZSTD_LEVEL: i32 = 3;
const GZIP_LEVEL: u32 = 6;

/// How bytes are packed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Coding {
    Zstd,
    Gzip,
    /// Not at all.
    Plain,
}

/// Bytes ready to send.
#[derive(Debug, Clone)]
pub(crate) struct Packed {
    pub(crate) bytes: Bytes,
    pub(crate) coding: Coding,
}

impl Coding {
    /// The best one that a client takes, by its `Accept-Encoding`.
    pub(crate) fn of(headers: &HeaderMap) -> Self {
        let values = headers.get_all(header::ACCEPT_ENCODING).iter();
        let values: Vec<&str> = values.filter_map(|value| value.to_str().ok()).collect();
        let takes = |name: &str| {
            let mut all = values.iter().flat_map(|value| value.split(','));
            all.any(|one| {
                let (coding, weight) = one.split_once(';').unwrap_or((one, ""));
                coding.trim().eq_ignore_ascii_case(name) && !is_refused(weight)
            })
        };
        if takes("zstd") {
            Self::Zstd
        } else if takes("gzip") {
            Self::Gzip
        } else {
            Self::Plain
        }
    }

    /// The word for `Content-Encoding`.
    pub(crate) fn header(self) -> Option<HeaderValue> {
        match self {
            Self::Zstd => Some(HeaderValue::from_static("zstd")),
            Self::Gzip => Some(HeaderValue::from_static("gzip")),
            Self::Plain => None,
        }
    }

    /// Packs bytes, unless they are too few.
    pub(crate) fn pack(self, bytes: Bytes) -> std::io::Result<Packed> {
        let coding = if bytes.len() < MIN_BYTES {
            Self::Plain
        } else {
            self
        };
        let bytes = match coding {
            Self::Zstd => zstd::bulk::compress(&bytes, ZSTD_LEVEL)?.into(),
            Self::Gzip => {
                let level = flate2::Compression::new(GZIP_LEVEL);
                let mut packer = flate2::write::GzEncoder::new(Vec::new(), level);
                packer.write_all(&bytes)?;
                packer.finish()?.into()
            }
            Self::Plain => bytes,
        };
        Ok(Packed { bytes, coding })
    }
}

/// Whether what follows a coding is a weight of 0.
fn is_refused(weight: &str) -> bool {
    let weight = weight.split_once('=').map(|(_, weight)| weight.trim());
    weight.is_some_and(|weight| weight.parse() == Ok(0.0_f32))
}
