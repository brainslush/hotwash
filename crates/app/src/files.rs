//! The files of the page, read once at the start and kept packed.

use std::collections::HashMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use axum::body::Bytes;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use hotwash_web::Address;
use sha2::{Digest, Sha256};

/// Smaller ones are not worth packing.
const MIN_BYTES: usize = 1024;
/// As small as it gets: it is done once.
const ZSTD_LEVEL: i32 = 19;
const GZIP_LEVEL: u32 = 9;
/// The digits of the hash that Trunk puts into a name.
const HASH_DIGITS: usize = 16;
const INDEX: &str = "/index.html";
const FOR_A_YEAR: HeaderValue = HeaderValue::from_static("public, max-age=31536000, immutable");
const ASK_AGAIN: HeaderValue = HeaderValue::from_static("no-cache");

/// Why the page cannot be served.
#[derive(Debug, thiserror::Error)]
pub enum FilesError {
    /// A file or folder cannot be read.
    #[error("cannot read {}: {source}", path.display())]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The folder is not a built page.
    #[error("there is no index.html in {}: is it the built page?", folder.display())]
    NoPage { folder: PathBuf },
}

/// A file as it is sent.
struct File {
    kind: HeaderValue,
    /// From its content.
    tag: String,
    is_hashed: bool,
    plain: Bytes,
    zstd: Option<Bytes>,
    gzip: Option<Bytes>,
}

/// All files by their path.
pub(crate) struct Files(HashMap<String, File>);

impl Files {
    /// The page in a folder, as Trunk builds it, with its stylesheets and fonts.
    pub(crate) fn read(folder: &Path) -> Result<Self, FilesError> {
        let mut files = Self(HashMap::new());
        files.add_folder(folder, "")?;
        if !files.0.contains_key(INDEX) {
            let folder = folder.to_owned();
            return Err(FilesError::NoPage { folder });
        }
        let own = |bytes: &'static [u8]| Bytes::from_static(bytes);
        files.add("/ui.css", own(tss_ui_assets::CSS.as_bytes()));
        files.add("/page.css", own(hotwash_web::CSS.as_bytes()));
        for font in tss_ui_assets::FONTS {
            files.add(&format!("/fonts/{}", font.file), own(font.bytes));
        }
        let licence = own(tss_ui_assets::FONT_LICENCE.as_bytes());
        files.add("/fonts/OFL-CommitMono.txt", licence);
        Ok(files)
    }

    fn add_folder(&mut self, folder: &Path, under: &str) -> Result<(), FilesError> {
        let failed = |path: &Path| {
            let path = path.to_owned();
            move |source| FilesError::Io { path, source }
        };
        for entry in std::fs::read_dir(folder).map_err(failed(folder))? {
            let path = entry.map_err(failed(folder))?.path();
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            // Trunk leaves its lock there.
            if name.starts_with('.') {
                continue;
            }
            let name = format!("{under}/{name}");
            if path.is_dir() {
                self.add_folder(&path, &name)?;
            } else {
                let bytes = std::fs::read(&path).map_err(failed(&path))?;
                self.add(&name, bytes.into());
            }
        }
        Ok(())
    }

    fn add(&mut self, name: &str, plain: Bytes) {
        let digest = Sha256::digest(&plain);
        let tag = digest.iter().take(8).map(|byte| format!("{byte:02x}"));
        let smaller = |packed: std::io::Result<Vec<u8>>| {
            let packed = packed.ok()?;
            (plain.len() >= MIN_BYTES && packed.len() < plain.len()).then(|| packed.into())
        };
        let file = File {
            kind: HeaderValue::from_static(kind(name)),
            tag: tag.collect(),
            is_hashed: is_hashed(name),
            zstd: smaller(zstd::bulk::compress(&plain, ZSTD_LEVEL)),
            gzip: smaller(gzip(&plain)),
            plain,
        };
        self.0.insert(name.to_owned(), file);
    }

    /// The reply to a request for a path. Names are only looked up, so there is no way out of the
    /// folder.
    pub(crate) fn reply(&self, path: &str, headers: &HeaderMap) -> Response {
        let says = |name| {
            headers
                .get(name)
                .and_then(|value: &HeaderValue| value.to_str().ok())
        };
        let (status, name) = match Address::parse(path) {
            Address::Unknown if self.0.contains_key(path) => (StatusCode::OK, path),
            // A person gets the page, which says so.
            Address::Unknown if says(header::ACCEPT).is_some_and(|a| a.contains("text/html")) => {
                (StatusCode::NOT_FOUND, INDEX)
            }
            Address::Unknown => return StatusCode::NOT_FOUND.into_response(),
            _ => (StatusCode::OK, INDEX),
        };
        let Some(file) = self.0.get(name) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        let coding = says(header::ACCEPT_ENCODING).unwrap_or_default();
        let (bytes, coding) = file.packed(coding);
        let tag = format!("\"{}{}\"", file.tag, coding.unwrap_or_default());
        let known = says(header::IF_NONE_MATCH).unwrap_or_default();
        let is_known = known
            .split(',')
            .any(|one| one.trim().trim_start_matches("W/") == tag);
        let mut reply = if is_known && status == StatusCode::OK {
            StatusCode::NOT_MODIFIED.into_response()
        } else {
            (status, bytes).into_response()
        };
        let sent = reply.headers_mut();
        let keep = if file.is_hashed {
            FOR_A_YEAR
        } else {
            ASK_AGAIN
        };
        sent.insert(header::CACHE_CONTROL, keep);
        sent.insert(header::CONTENT_TYPE, file.kind.clone());
        sent.insert(
            header::VARY,
            HeaderValue::from_static("Accept, Accept-Encoding"),
        );
        sent.insert(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        );
        if let Ok(tag) = HeaderValue::from_str(&tag) {
            sent.insert(header::ETAG, tag);
        }
        if let Some(coding) = coding.filter(|_| !is_known) {
            sent.insert(header::CONTENT_ENCODING, HeaderValue::from_static(coding));
        }
        reply
    }
}

impl File {
    /// The smallest form that a client takes, by its `Accept-Encoding`.
    fn packed(&self, takes: &str) -> (Bytes, Option<&'static str>) {
        let takes = |name: &str| {
            let mut all = takes.split(',');
            // One with a weight is taken for refused: browsers send none.
            all.any(|one| one.trim().eq_ignore_ascii_case(name))
        };
        match (&self.zstd, &self.gzip) {
            (Some(zstd), _) if takes("zstd") => (zstd.clone(), Some("zstd")),
            (_, Some(gzip)) if takes("gzip") => (gzip.clone(), Some("gzip")),
            _ => (self.plain.clone(), None),
        }
    }
}

fn gzip(plain: &[u8]) -> std::io::Result<Vec<u8>> {
    let level = flate2::Compression::new(GZIP_LEVEL);
    let mut packer = flate2::write::GzEncoder::new(Vec::new(), level);
    packer.write_all(plain)?;
    packer.finish()
}

/// Whether the name has the hash of the content in it: `x-0123456789abcdef.js`. A folder with a
/// hash does not count: it is one of the crate, not of the content.
fn is_hashed(name: &str) -> bool {
    let name = name.rsplit('/').next().unwrap_or(name);
    let stem = name.split('.').next().unwrap_or(name);
    let stem = stem.strip_suffix("_bg").unwrap_or(stem);
    let hash = stem.rsplit_once('-').map_or("", |(_, hash)| hash);
    hash.len() == HASH_DIGITS && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

fn kind(name: &str) -> &'static str {
    match name.rsplit_once('.').map_or("", |(_, ending)| ending) {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "wasm" => "application/wasm",
        "woff2" => "font/woff2",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SNIPPET: &str = "snippets/hotwash_web-0123456789abcdef/js/dist/render.js";

    fn files() -> Files {
        let folder = tempfile::tempdir().unwrap();
        let page = folder.path().join("page");
        std::fs::write(folder.path().join("x"), "secret").unwrap();
        for name in [
            "index.html",
            "x-0123456789abcdef.js",
            "x-0123456789abcdef_bg.wasm",
            SNIPPET,
        ] {
            let path = page.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, name.repeat(100)).unwrap();
        }
        Files::read(&page).unwrap()
    }

    fn headers(all: &[(header::HeaderName, &str)]) -> HeaderMap {
        let all = all.iter();
        all.map(|(name, value)| (name.clone(), value.parse().unwrap()))
            .collect()
    }

    #[test]
    fn only_hashed_names_are_kept_for_a_year() {
        let files = files();
        let snippet = format!("/{SNIPPET}");
        for (path, is_kept) in [
            ("/x-0123456789abcdef.js", true),
            ("/x-0123456789abcdef_bg.wasm", true),
            ("/index.html", false),
            ("/", false),
            (&snippet, false),
            ("/ui.css", false),
        ] {
            let reply = files.reply(path, &HeaderMap::new());
            assert_eq!(reply.status(), StatusCode::OK, "{path}");
            let keep = &reply.headers()[header::CACHE_CONTROL];
            assert_eq!(keep, if is_kept { FOR_A_YEAR } else { ASK_AGAIN }, "{path}");
        }
    }

    #[test]
    fn the_same_file_is_not_sent_twice() {
        let files = files();
        let takes = (header::ACCEPT_ENCODING, "gzip, deflate, br, zstd");
        let first = files.reply("/ui.css", &headers(std::slice::from_ref(&takes)));
        assert_eq!(first.headers()[header::CONTENT_ENCODING], "zstd");
        let tag = first.headers()[header::ETAG].to_str().unwrap();
        let known = headers(&[takes, (header::IF_NONE_MATCH, tag)]);
        assert_eq!(
            files.reply("/ui.css", &known).status(),
            StatusCode::NOT_MODIFIED
        );
        assert_eq!(files.reply("/page.css", &known).status(), StatusCode::OK);
    }

    #[test]
    fn nothing_outside_the_folder() {
        let files = files();
        for path in ["/../x", "/%2e%2e/x", "/..%2fx"] {
            let reply = files.reply(path, &HeaderMap::new());
            assert_eq!(reply.status(), StatusCode::NOT_FOUND, "{path}");
        }
    }

    #[test]
    fn only_the_pages_get_the_program() {
        let files = files();
        let person = headers(&[(header::ACCEPT, "text/html,*/*;q=0.8")]);
        let picture = headers(&[(header::ACCEPT, "image/*")]);
        for (path, accept, status, is_program) in [
            ("/", &person, StatusCode::OK, true),
            ("/run/a", &person, StatusCode::OK, true),
            ("/run/a/tables", &person, StatusCode::OK, true),
            ("/nothing", &person, StatusCode::NOT_FOUND, true),
            ("/favicon.ico", &picture, StatusCode::NOT_FOUND, false),
        ] {
            let reply = files.reply(path, accept);
            assert_eq!(reply.status(), status, "{path}");
            let kind = reply.headers().get(header::CONTENT_TYPE);
            assert_eq!(
                kind.is_some_and(|k| k == kind_of_program()),
                is_program,
                "{path}"
            );
        }
    }

    fn kind_of_program() -> &'static str {
        kind(INDEX)
    }
}
