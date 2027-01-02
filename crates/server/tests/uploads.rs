//! Sending runs and maps, as a program on a game server does. The contract is `docs/api.md`.
#![expect(clippy::unwrap_used, reason = "a failure fails the test")]

#[expect(dead_code, reason = "no rows are asked for here")]
mod client;
#[expect(dead_code, reason = "the run is made in another place here")]
mod common;

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicI64, Ordering};
use std::task::{Context, Poll};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::body::{Body, Bytes, HttpBody};
use axum::http::{Method, Request};
use axum::Router;
use base64::prelude::{Engine as _, BASE64_STANDARD};
use client::{ask, get, Reply};
use common::{write_run, RUN};
use ed25519_dalek::{Signer as _, SigningKey};
use hotwash_server::{Foreign, UploadKey, Uploads};
use hotwash_store::{Maps, Runs};
use hotwash_synth::{write_map, MapPlan};
use http_body::Frame;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const DOC: &str = include_str!("../../../docs/api.md");
const MIB: usize = 1 << 20;
const MINUTE: i64 = 60_000;

/// The key of the tests and of the document.
fn key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

fn public(key: &SigningKey) -> String {
    let bytes = key.verifying_key().to_bytes();
    format!("ed25519:{}", BASE64_STANDARD.encode(bytes))
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    i64::try_from(since.as_millis()).unwrap()
}

fn sha256(bytes: &[u8]) -> String {
    let hex = |mut text: String, byte: &u8| {
        write!(text, "{byte:02x}").unwrap();
        text
    };
    Sha256::digest(bytes).iter().fold(String::new(), hex)
}

fn to_sign(method: &Method, path: &str, time: i64, sha256: &str) -> String {
    format!("hotwash-upload-v1\n{method}\n{path}\n{time}\n{sha256}")
}

/// A request signed for what is given, whatever its body is.
fn signed(
    key: &SigningKey,
    (method, path): (&Method, &str),
    time: i64,
    sha256: &str,
    body: Body,
) -> Request<Body> {
    let signature = key.sign(to_sign(method, path, time, sha256).as_bytes());
    Request::builder()
        .method(method)
        .uri(path)
        .header("x-hotwash-time", time)
        .header("x-hotwash-sha256", sha256)
        .header(
            "x-hotwash-signature",
            BASE64_STANDARD.encode(signature.to_bytes()),
        )
        .body(body)
        .unwrap()
}

/// A viewer that takes uploads, and who sends them.
struct Site {
    folder: tempfile::TempDir,
    api: Router,
    last: AtomicI64,
}

impl Site {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        for name in ["runs", "maps"] {
            fs::create_dir(folder.path().join(name)).unwrap();
        }
        let api = Self::start(folder.path(), true);
        let last = AtomicI64::new(now());
        Self { folder, api, last }
    }

    /// The viewer looks for new runs once an hour only.
    fn start(folder: &Path, uploads: bool) -> Router {
        let (runs, maps) = (folder.join("runs"), folder.join("maps"));
        let key: UploadKey = public(&key()).parse().unwrap();
        let uploads = uploads.then(|| Uploads::new(key, runs.clone(), maps.clone()));
        let runs = Runs::new(runs, Duration::from_secs(3600));
        let plugins = Vec::new();
        hotwash_server::router(
            runs,
            Maps::new(maps),
            plugins,
            Foreign::Hidden,
            "test 1",
            uploads,
        )
    }

    fn runs(&self) -> PathBuf {
        self.folder.path().join("runs")
    }

    fn maps(&self) -> PathBuf {
        self.folder.path().join("maps")
    }

    /// As the document says: the clock, or the last time and one.
    fn time(&self) -> i64 {
        let next = now().max(self.last.load(Ordering::Relaxed) + 1);
        self.last.store(next, Ordering::Relaxed);
        next
    }

    async fn send(&self, method: Method, path: &str, body: &[u8]) -> Reply {
        let what = (&method, path);
        let content = Body::from(body.to_vec());
        let request = signed(&key(), what, self.time(), &sha256(body), content);
        ask(&self.api, request).await
    }

    async fn put(&self, path: &str, body: &[u8]) -> Reply {
        self.send(Method::PUT, path, body).await
    }

    async fn finish(&self, path: &str) -> Reply {
        self.send(Method::POST, &format!("{path}/finish"), b"")
            .await
    }

    /// Sends files whole and finishes.
    async fn upload(&self, path: &str, list: &[u8], files: &Files) -> Reply {
        let begun = self.put(path, list).await.json();
        for file in begun["files"].as_array().unwrap() {
            let name = file["name"].as_str().unwrap();
            let bytes = &files.iter().find(|(n, _)| n == name).unwrap().1;
            let sent = self.put(&piece(path, name, 0), bytes).await;
            assert_eq!(sent.status, 200, "{name}");
        }
        self.finish(path).await
    }

    fn untouched(&self) -> bool {
        [self.runs(), self.maps()]
            .iter()
            .all(|folder| fs::read_dir(folder).unwrap().next().is_none())
    }
}

type Files = Vec<(String, Vec<u8>)>;

fn files_in(folder: &Path) -> Files {
    let files = fs::read_dir(folder).unwrap().map(|entry| {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        (name, fs::read(entry.path()).unwrap())
    });
    files.collect()
}

/// The made-up run as a sender reads it, with the terrain it names.
fn run(world: &str, version: Option<&str>) -> Files {
    let folder = tempfile::tempdir().unwrap();
    write_run(folder.path());
    let mut files = files_in(&folder.path().join(RUN));
    let about = files.iter_mut().find(|(n, _)| n == "run.json").unwrap();
    let mut json: Value = serde_json::from_slice(&about.1).unwrap();
    json["world"] = world.into();
    if let Some(version) = version {
        json["world_version"] = version.into();
    }
    about.1 = json.to_string().into_bytes();
    files
}

fn list(files: &Files) -> Vec<u8> {
    let entry = |(name, bytes): &(String, Vec<u8>)| json!({"name": name, "bytes": bytes.len(), "sha256": sha256(bytes)});
    let files: Vec<Value> = files.iter().map(entry).collect();
    json!({ "files": files }).to_string().into_bytes()
}

fn run_path() -> String {
    format!("/api/uploads/runs/{RUN}")
}

fn piece(path: &str, file: &str, from: usize) -> String {
    format!("{path}/files/{file}?from={from}")
}

/// The code blocks after a mark in the document.
fn blocks(mark: &str) -> Vec<&'static str> {
    let rest = DOC.split_once(&format!("<!-- {mark} -->")).unwrap().1;
    let rest = rest.split("<!-- ").next().unwrap();
    let blocks = rest.split("```").skip(1).step_by(2);
    blocks
        .map(|b| b.split_once('\n').unwrap().1.trim_end())
        .collect()
}

#[test]
fn the_documented_signature_is_right() {
    let [public_line, text, signature] = blocks("signature")[..] else {
        panic!("three blocks")
    };
    assert_eq!(public(&key()), public_line);
    let body = sha256(b"hotwash");
    let (path, time) = (piece(&run_path(), "core.s.parquet", 0), 1_798_761_600_000);
    assert_eq!(to_sign(&Method::PUT, &path, time, &body), text);
    let signed = BASE64_STANDARD.encode(key().sign(text.as_bytes()).to_bytes());
    assert_eq!(signed, signature);
}

#[tokio::test]
async fn the_documented_upload_goes_as_written() {
    let site = Site::new();
    let [list, reply] = blocks("upload")[..] else {
        panic!("two blocks")
    };
    let begun = site.put(&run_path(), list.as_bytes()).await;
    assert_eq!(begun.status, 200);
    let path = piece(&run_path(), "core.s.parquet", 0);
    let sent = site.put(&path, &vec![0; 4 * MIB]).await;
    let reply: Value = serde_json::from_str(reply).unwrap();
    assert_eq!(sent.json(), reply);
}

#[tokio::test]
async fn a_run_goes_up_and_comes_out() {
    let site = Site::new();
    let listed = || async { get(&site.api, "/api/runs").await.json()["runs"].clone() };
    assert_eq!(listed().await, json!([]));
    let files = run("VR", None);
    let shown = site.upload(&run_path(), &list(&files), &files).await;
    assert_eq!(shown.status, 200);
    let missing = json!({"terrain": "vr", "version": null});
    let want = json!({"state": "shown", "files": [], "missing_map": missing});
    assert_eq!(shown.json(), want);
    assert_eq!(listed().await[0]["run"], RUN);

    let details = format!("/api/runs/{RUN}");
    let table = format!("{details}/tables/core.end");
    assert_eq!(get(&site.api, &table).await.status, 200);
    for _ in 0..2 {
        let out = site.send(Method::DELETE, &run_path(), b"").await;
        assert_eq!((out.status.as_u16(), out.body.len()), (204, 0));
        // Somebody is still watching it.
        for path in [&details, &table] {
            let gone = get(&site.api, path).await.code();
            assert_eq!(gone, (404, "unknown_run".into()));
        }
    }
    assert_eq!(listed().await, json!([]));
}

/// A body nobody may look at.
struct Untouched;

impl HttpBody for Untouched {
    type Data = Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Self::Error>>> {
        panic!("the body is read")
    }
}

#[tokio::test]
async fn without_the_right_signature_nothing_happens() {
    let site = Site::new();
    let (path, put) = (run_path(), Method::PUT);
    let body = sha256(b"");
    let other = SigningKey::from_bytes(&[8; 32]);
    let with = |key: &SigningKey, signed_for: (&Method, &str)| {
        let mut request = signed(key, signed_for, site.time(), &body, Body::new(Untouched));
        *request.uri_mut() = path.parse().unwrap();
        *request.method_mut() = Method::PUT;
        request
    };
    let mut none = with(&key(), (&put, &path));
    none.headers_mut().clear();
    let mut noise = with(&key(), (&put, &path));
    let headers = noise.headers_mut();
    headers.insert("x-hotwash-signature", "?".parse().unwrap());
    let mut later = with(&key(), (&put, &path));
    let headers = later.headers_mut();
    headers.insert("x-hotwash-time", site.time().into());
    for (why, request) in [
        ("no headers", none),
        ("no base64", noise),
        ("another time", later),
        ("another key", with(&other, (&put, &path))),
        ("another path", with(&key(), (&put, "/api/uploads/runs/x"))),
        (
            "another query",
            with(&key(), (&put, &format!("{path}?from=0"))),
        ),
        ("another method", with(&key(), (&Method::DELETE, &path))),
    ] {
        let reply = ask(&site.api, request).await;
        assert_eq!(reply.code(), (401, "not_signed".into()), "{why}");
    }
    assert!(site.untouched());
}

/// A body whose connection breaks after its first bytes.
struct Broken(Option<Bytes>);

impl HttpBody for Broken {
    type Data = Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Self::Error>>> {
        let broken = std::io::ErrorKind::ConnectionReset.into();
        Poll::Ready(Some(self.0.take().map(Frame::data).ok_or(broken)))
    }
}

#[tokio::test]
async fn a_body_must_be_the_signed_one() {
    let site = Site::new();
    let files = run("VR", None);
    site.put(&run_path(), &list(&files)).await;
    let bytes = &files
        .iter()
        .find(|(n, _)| n == "core.end.parquet")
        .unwrap()
        .1;
    let path = piece(&run_path(), "core.end.parquet", 0);
    let with = |body: Body| {
        let what = (&Method::PUT, path.as_str());
        signed(&key(), what, site.time(), &sha256(bytes), body)
    };
    let other = ask(&site.api, with(Body::from("other"))).await;
    assert_eq!(other.code(), (422, "wrong_body".into()));
    let first = Bytes::copy_from_slice(&bytes[..9]);
    let broken = ask(&site.api, with(Body::new(Broken(Some(first))))).await;
    assert_eq!(broken.code(), (400, "bad_request".into()));
    // Nothing of them counts: the same piece still begins at 0.
    assert_eq!(site.put(&path, bytes).await.status, 200);
}

#[tokio::test]
async fn a_request_counts_once() {
    let site = Site::new();
    let (path, out) = (run_path(), Method::DELETE);
    let at = |time: i64| signed(&key(), (&out, &path), time, &sha256(b""), Body::empty());
    let time = site.time();
    assert_eq!(ask(&site.api, at(time)).await.status, 204);
    for (why, wrong) in [
        ("the same again", time),
        ("an older one", time - 1),
        ("a clock behind", now() - 6 * MINUTE),
        ("a clock ahead", now() + 6 * MINUTE),
    ] {
        let reply = ask(&site.api, at(wrong)).await;
        assert_eq!(reply.code(), (401, "wrong_time".into()), "{why}");
        let json = reply.json();
        assert_eq!(json["after"], time, "{why}");
        assert!(json["now"].as_i64().unwrap().abs_diff(now()) < 5000);
    }

    // The viewer was started again, and the sender's clock is two minutes behind.
    let caught = at(now());
    tokio::time::sleep(Duration::from_millis(5)).await;
    let again = Site::start(site.folder.path(), true);
    assert_eq!(ask(&again, caught).await.code().1, "wrong_time");
    let reply = ask(&again, at(now() - 2 * MINUTE)).await;
    assert_eq!(reply.code().1, "wrong_time");
    let json = reply.json();
    let number = |name: &str| json[name].as_i64().unwrap();
    let next = number("now").max(number("after") + 1);
    assert_eq!(ask(&again, at(next)).await.status, 204);
}

#[tokio::test]
async fn each_upload_error_has_its_code() {
    let site = Site::new();
    let (path, files) = (run_path(), run("VR", None));
    let of = |path: &str| piece(path, "core.end.parquet", 0);
    let early = site.put(&of(&path), b"x").await;
    assert_eq!(early.code(), (404, "unknown_upload".into()));
    site.put(&path, &list(&files)).await;
    let end = &files
        .iter()
        .find(|(n, _)| n == "core.end.parquet")
        .unwrap()
        .1;

    let far = site.put(&piece(&path, "core.end.parquet", 5), b"x").await;
    assert_eq!(far.code(), (409, "wrong_place".into()));
    assert_eq!(far.json()["have"], 0);
    let early = site.finish(&path).await;
    assert_eq!(early.code(), (409, "incomplete".into()));
    assert_eq!(early.json()["files"].as_array().unwrap().len(), files.len());
    let no_end = format!("{path}/files/core.end.parquet");
    for (wrong, body, status, code) in [
        (no_end.clone(), &b"x"[..], 400, "bad_request"),
        (format!("{no_end}?from=x"), b"x", 400, "bad_request"),
        (of(&path), b"", 400, "bad_request"),
        (
            piece(&path, "core.none.parquet", 0),
            b"x",
            404,
            "unknown_upload",
        ),
        (of(&path), &vec![0; 4 * MIB + 1], 413, "too_large"),
        (path.clone(), &vec![b' '; MIB + 1], 413, "too_large"),
        (path.clone(), b"{}", 400, "bad_request"),
        (
            "/api/uploads/runs/..%2fx".to_owned(),
            b"{}",
            400,
            "bad_request",
        ),
        (
            "/api/uploads/maps/vr/1".to_owned(),
            b"{}",
            400,
            "bad_request",
        ),
        ("/api/uploads/other".to_owned(), b"{}", 404, "unknown_path"),
    ] {
        let reply = site.put(&wrong, body).await;
        assert_eq!(reply.code(), (status, code.into()), "{wrong}");
        assert_eq!(reply.keep(), "no-cache");
    }
    let read = get(&site.api, &path).await;
    assert_eq!(read.code(), (405, "wrong_method".into()));

    let mut wrong = end.clone();
    wrong[0] ^= 1;
    for (name, bytes) in &files {
        let bytes = if name == "core.end.parquet" {
            &wrong
        } else {
            bytes
        };
        site.put(&piece(&path, name, 0), bytes).await;
    }
    let reply = site.finish(&path).await;
    assert_eq!(reply.code(), (422, "wrong_digest".into()));
    let listed = reply.json()["files"].as_array().unwrap().clone();
    let again: Vec<_> = listed.iter().filter(|f| f["have"] == 0).collect();
    assert_eq!(again[0]["name"], "core.end.parquet");
    assert_eq!(again.len(), 1);

    let mut noise = files.clone();
    for (name, bytes) in &mut noise {
        if name == "core.end.parquet" {
            *bytes = b"noise".to_vec();
        }
    }
    let reply = site.upload(&path, &list(&noise), &noise).await;
    assert_eq!(reply.code(), (422, "unreadable".into()));
    assert!(reply.json()["why"].as_str().unwrap().contains("core.end"));

    site.upload(&path, &list(&files), &files).await;
    let other = site.put(&path, &list(&noise)).await;
    assert_eq!(other.code(), (409, "exists".into()));
    fs::create_dir(site.runs().join("recorded")).unwrap();
    let recorded = "/api/uploads/runs/recorded";
    let out = site.send(Method::DELETE, recorded, b"").await;
    assert_eq!(out.code(), (409, "not_uploaded".into()));
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_full_disk_has_its_code() {
    let site = Site::new();
    let files = run("VR", None);
    site.put(&run_path(), &list(&files)).await;
    let file = site.runs().join(format!(".upload-{RUN}/run.json"));
    std::os::unix::fs::symlink("/dev/full", file).unwrap();
    let full = site.put(&piece(&run_path(), "run.json", 0), b"{").await;
    assert_eq!(full.code(), (507, "no_space".into()));
}

#[tokio::test]
async fn a_missing_map_is_named() {
    let version = "01".repeat(20);
    let baked = tempfile::tempdir().unwrap();
    let terrain = write_map(baked.path(), &MapPlan::round("round")).unwrap();
    let parts = files_in(&terrain.folder(baked.path()));
    let index = &parts.iter().find(|(n, _)| n == "index.json").unwrap().1;
    let map = format!("/api/uploads/maps/round/{version}");

    for (recorded, without) in [
        (
            Some(version.as_str()),
            json!({"terrain": "round", "version": version}),
        ),
        (None, json!({"terrain": "round", "version": null})),
    ] {
        let site = Site::new();
        let files = run("Round", recorded);
        let shown = site.upload(&run_path(), &list(&files), &files).await;
        assert_eq!(shown.json()["missing_map"], without);
        let sent = site.upload(&map, index, &parts).await.json();
        assert_eq!(
            sent,
            json!({"state": "shown", "files": [], "missing_map": null})
        );
        let missing = || async { site.put(&run_path(), &list(&files)).await.json() };
        assert_eq!(missing().await["missing_map"], Value::Null);
        let about = get(&site.api, &format!("/api/maps/round/{version}")).await;
        assert_eq!(about.json()["parts"].as_array().unwrap().len(), 9);
        // A pack that cannot be opened is as good as none.
        let index = site.maps().join("round").join(&version).join("index.json");
        fs::write(index, "{").unwrap();
        assert_eq!(missing().await["missing_map"], without);
    }
    // One of another version does not help a run that says which it was.
    let site = Site::new();
    site.upload(&map, index, &parts).await;
    let other = "02".repeat(20);
    let files = run("round", Some(&other));
    let shown = site.upload(&run_path(), &list(&files), &files).await.json();
    assert_eq!(shown["missing_map"]["version"], other);
}

#[tokio::test]
async fn without_a_key_there_are_no_uploads() {
    let site = Site::new();
    let api = Site::start(site.folder.path(), false);
    let (path, list) = (run_path(), list(&run("VR", None)));
    let what = (&Method::PUT, path.as_str());
    let request = signed(&key(), what, site.time(), &sha256(&list), list.into());
    assert_eq!(
        ask(&api, request).await.code(),
        (404, "unknown_path".into())
    );
    assert!(site.untouched());
}

#[test]
fn a_key_is_32_bytes_of_ed25519() {
    let good = public(&key());
    assert!(good.parse::<UploadKey>().is_ok());
    let zeros = format!("ed25519:{}", BASE64_STANDARD.encode([0; 32]));
    let short = format!("ed25519:{}", BASE64_STANDARD.encode([7; 31]));
    for wrong in ["", "ed25519:", &good[8..], &zeros, &short] {
        assert!(wrong.parse::<UploadKey>().is_err(), "{wrong}");
    }
}
