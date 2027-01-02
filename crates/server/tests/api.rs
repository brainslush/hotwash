//! The HTTP API, asked as a client does. The contract is `docs/api.md`.
#![expect(clippy::unwrap_used, reason = "a failure fails the test")]

mod client;
mod common;

use std::io::Cursor;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use arrow_array::cast::AsArray;
use arrow_array::types::Int64Type;
use arrow_array::{Array, ArrayRef, Int64Array, RecordBatch};
use arrow_ipc::reader::StreamReader;
use axum::body::Body;
use axum::http::header::{ACCEPT_ENCODING, CONTENT_ENCODING, VARY};
use axum::http::{Method, Request, StatusCode};
use axum::Router;
use client::{ask, get, send, Reply};
use common::{plugins, runs, write_run, write_table, RUN, SECRETS, TIMES};
use hotwash_plugin_api::view_core::SampleGap;
use hotwash_plugin_api::{DeriveError, Plugin, Read, RunRead, Scene, TableError, Tables};
use hotwash_server::Foreign;
use hotwash_store::Maps;
use hotwash_synth::{write_map, MapPlan};

fn columns(reply: &Reply) -> Vec<String> {
    let reader = StreamReader::try_new(Cursor::new(&reply.body), None).unwrap();
    let schema = reader.schema();
    schema.fields().iter().map(|f| f.name().clone()).collect()
}

/// The made-up map packs beside the run.
fn maps(folder: &Path) -> Maps {
    Maps::new(folder.join("maps"))
}

fn api(folder: &Path) -> Router {
    hotwash_server::router(
        runs(folder),
        maps(folder),
        plugins(folder).0,
        Foreign::Hidden,
        "test 1",
        None,
    )
}

fn table(name: &str) -> String {
    format!("/api/runs/{RUN}/tables/{name}")
}

fn times(batches: &[RecordBatch]) -> Vec<i64> {
    let column = |b: &RecordBatch| {
        let t = b.column_by_name("t").unwrap();
        t.as_primitive::<Int64Type>().values().to_vec()
    };
    batches.iter().flat_map(column).collect()
}

fn run() -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    write_run(folder.path());
    folder
}

#[tokio::test]
async fn the_docs_examples_are_the_replies() {
    let folder = run();
    write_map(&folder.path().join("maps"), &MapPlan::round("round")).unwrap();
    // The build of the document has only the plugin `viewer`.
    let mut plugins = plugins(folder.path()).0;
    plugins.retain(|p| p.name() == "viewer");
    let api = hotwash_server::router(
        runs(folder.path()),
        maps(folder.path()),
        plugins,
        Foreign::Hidden,
        "test 1",
        None,
    );
    let doc = include_str!("../../../docs/api.md");
    let mut examples = 0;
    for part in doc.split("<!-- GET ").skip(1) {
        let (path, rest) = part.split_once(" -->").unwrap();
        let json = rest.split_once("```json\n").unwrap().1;
        let mut want: serde_json::Value =
            serde_json::from_str(json.split_once("```").unwrap().0).unwrap();
        let mut found = get(&api, path).await.json();
        // Depends on the times of the files.
        for side in [&mut want, &mut found] {
            if let Some(rev) = side.get_mut("rev") {
                let hex = rev.as_str().unwrap().bytes().all(|b| b.is_ascii_hexdigit());
                assert!(hex && rev.as_str().unwrap().len() == 12);
                *rev = "".into();
            }
        }
        assert_eq!(found, want, "{path}");
        examples += 1;
    }
    assert_eq!(examples, 5);
}

#[tokio::test]
async fn nothing_private_leaves() {
    let folder = run();
    let api = api(folder.path());
    let mut names: Vec<String> = hotwash_format::core_tables()
        .into_iter()
        .map(|def| def.name)
        .collect();
    for more in [
        "core.secret",
        "demo.ping",
        "demo.unused",
        "demo.seen",
        "demo.fails",
        "demo.panics",
        "demo.none",
        "hidden.thing",
        "hidden.none",
        "viewer.count",
        "old.count",
    ] {
        names.push(more.into());
    }
    let mut paths = vec!["/api/runs".to_owned(), format!("/api/runs/{RUN}")];
    for name in names {
        paths.push(table(&name));
        paths.extend((0..6).map(|minute| format!("{}/{minute}", table(&name))));
    }
    for path in paths {
        let reply = get(&api, &path).await;
        let body = String::from_utf8_lossy(&reply.body);
        for secret in SECRETS {
            assert!(!body.contains(secret), "{path}: {secret} in the body");
            assert!(
                !format!("{:?}", reply.headers).contains(secret),
                "{path}: {secret} in a header"
            );
        }
    }
}

#[tokio::test]
async fn a_column_named_uid_is_left_out_and_the_others_stay() {
    let folder = run();
    let api = api(folder.path());
    let player = get(&api, &table("core.player")).await;
    assert_eq!(
        columns(&player),
        ["t", "name", "unit", "op", "src", "arrived"]
    );
    assert_eq!(
        columns(&get(&api, &table("demo.ping")).await),
        ["t", "name"]
    );
    // What a plugin can read has none either, nor the table it makes.
    let seen = get(&api, &table("demo.seen")).await;
    assert_eq!(columns(&seen), ["t", "seen"]);
    let rows = seen.rows();
    let read = rows[0].column(1).as_string::<i32>();
    assert!(read.iter().all(|column| column == Some("t")) && !read.is_empty());
}

#[tokio::test]
async fn tables_of_unknown_plugins_are_served_only_on_request() {
    let folder = run();
    let build = |foreign| {
        let (runs, maps) = (runs(folder.path()), maps(folder.path()));
        hotwash_server::router(
            runs,
            maps,
            plugins(folder.path()).0,
            foreign,
            "test 1",
            None,
        )
    };
    for (foreign, is_shown) in [(Foreign::Hidden, false), (Foreign::Shown, true)] {
        let api = build(foreign);
        let details = get(&api, &format!("/api/runs/{RUN}")).await.json();
        for (list, name) in [("plugins", "hidden"), ("tables", "hidden.thing")] {
            let mut entries = details[list].as_array().unwrap().iter();
            let is_named = entries.any(|entry| entry["name"] == name);
            assert_eq!(is_named, is_shown, "{name} in the details, {foreign:?}");
        }
        let thing = get(&api, &table("hidden.thing")).await;
        if is_shown {
            assert_eq!(columns(&thing), ["t", "name"]);
            assert_eq!(times(&thing.rows()), TIMES);
            assert_eq!(columns(&get(&api, &table("core.mark")).await), ["t"]);
        } else {
            assert_eq!(thing.code(), (404, "unknown_table".into()));
        }
        for name in ["core.secret", "hidden.none"] {
            let reply = get(&api, &table(name)).await.code();
            assert_eq!(reply, (404, "unknown_table".into()), "{name}");
        }
    }
}

#[tokio::test]
async fn the_minutes_give_every_row_once() {
    let folder = run();
    let api = api(folder.path());
    for name in ["core.player", "core.client", "demo.ping"] {
        let mut found = Vec::new();
        for minute in 1..=4 {
            let rows = get(&api, &format!("{}/{minute}", table(name))).await.rows();
            let rows = times(&rows);
            assert!(rows.iter().all(|t| t / 60_000 == minute), "{name} {minute}");
            found.extend(rows);
        }
        assert_eq!(found, TIMES, "{name}");
        assert_eq!(times(&get(&api, &table(name)).await.rows()), TIMES);
    }
    let seen = get(&api, &format!("{}/1", table("demo.seen"))).await.rows();
    assert_ne!(times(&seen), [0; 0]);
    let later = get(&api, &format!("{}/2", table("demo.seen"))).await.rows();
    assert_eq!(times(&later), [0; 0]);
}

#[tokio::test]
async fn a_known_table_without_rows_is_empty() {
    let folder = run();
    let parts = folder.path().join(RUN).join("demo.torn");
    std::fs::create_dir(&parts).unwrap();
    std::fs::write(parts.join("part-0001.parquet"), "").unwrap();
    let api = api(folder.path());
    for name in ["core.kill", "demo.unused"] {
        for path in [table(name), format!("{}/2", table(name))] {
            let reply = get(&api, &path).await;
            assert_eq!(
                reply
                    .rows()
                    .iter()
                    .map(RecordBatch::num_rows)
                    .sum::<usize>(),
                0
            );
        }
    }
    let torn = get(&api, &table("demo.torn")).await.code();
    assert_eq!(torn, (500, "internal".into()));
}

#[tokio::test]
async fn a_derived_table_needs_its_plugin_on() {
    let folder = run();
    let api = api(folder.path());
    let count = get(&api, &table("viewer.count")).await.rows();
    assert_eq!(count[0].column(0).as_primitive::<Int64Type>().value(0), 6);
    let off = get(&api, &table("old.count")).await.code();
    assert_eq!(off, (404, "unknown_table".into()));
}

#[tokio::test]
async fn each_error_has_its_code() {
    let folder = run();
    // 5 000 000 times are 40 MB.
    let many: ArrayRef = Arc::new(Int64Array::from(vec![90_000; 5_000_000]));
    write_table(&folder.path().join(RUN), "demo.big", [("t", many)]);
    let api = api(folder.path());
    let run = format!("/api/runs/{RUN}");
    for (path, status, code) in [
        ("/api/runs/none".to_owned(), 404, "unknown_run"),
        (
            "/api/runs/none/tables/core.unit".to_owned(),
            404,
            "unknown_run",
        ),
        ("/api/runs/..%2f..".to_owned(), 400, "bad_request"),
        ("/api/runs/%2e%2e".to_owned(), 400, "bad_request"),
        ("/api/runs/%ff".to_owned(), 400, "bad_request"),
        (format!("{run}/tables/..%2frun"), 400, "bad_request"),
        (format!("{run}/tables/core"), 400, "bad_request"),
        (table("core.units"), 404, "unknown_table"),
        (table("demo.none"), 404, "unknown_table"),
        (table("core.secret"), 404, "unknown_table"),
        (table("hidden.thing"), 404, "unknown_table"),
        (table("core.player/0"), 404, "unknown_minute"),
        (table("core.player/5"), 404, "unknown_minute"),
        (table("core.player/-1"), 400, "bad_request"),
        (table("core.player/x"), 400, "bad_request"),
        (table("core.player/99999999999"), 400, "bad_request"),
        (table("viewer.count/1"), 400, "no_time"),
        (table("demo.big"), 413, "too_large"),
        (table("demo.big/1"), 413, "too_large"),
        ("/api".to_owned(), 404, "unknown_path"),
        ("/api/other".to_owned(), 404, "unknown_path"),
        (format!("{run}/tables"), 404, "unknown_path"),
    ] {
        let reply = get(&api, &path).await;
        assert_eq!(reply.code(), (status, code.into()), "{path}");
        assert_eq!(reply.keep(), "no-cache", "{path}");
    }
    let post = send(&api, Method::POST, "/api/runs").await;
    assert_eq!(post.code(), (405, "wrong_method".into()));
    let head = send(&api, Method::HEAD, "/api/runs").await;
    assert_eq!((head.status.as_u16(), head.body.len()), (200, 0));
}

#[tokio::test]
async fn an_unfinished_run_is_unknown() {
    let folder = run();
    let lock = std::fs::File::create(folder.path().join(RUN).join("run.lock")).unwrap();
    lock.lock().unwrap();
    let api = api(folder.path());
    let list = get(&api, "/api/runs").await.json();
    assert_eq!(list, serde_json::json!({"runs": []}));
    for path in [format!("/api/runs/{RUN}"), table("core.player")] {
        assert_eq!(get(&api, &path).await.code(), (404, "unknown_run".into()));
    }
}

const FOR_A_YEAR: &str = "public, max-age=31536000, immutable";

async fn rev(api: &Router) -> String {
    let json = get(api, &format!("/api/runs/{RUN}")).await.json();
    json["rev"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn only_the_current_rev_may_be_kept() {
    let folder = run();
    let api = api(folder.path());
    let old = rev(&api).await;
    let ping = |rev: &str| format!("{}/2?rev={rev}", table("demo.ping"));
    assert_eq!(get(&api, &ping(&old)).await.keep(), FOR_A_YEAR);
    assert_eq!(get(&api, &ping("000000000000")).await.keep(), "no-cache");
    assert_eq!(get(&api, &table("demo.ping")).await.keep(), "no-cache");

    let one: ArrayRef = Arc::new(Int64Array::from(vec![120_000]));
    write_table(&folder.path().join(RUN), "demo.ping", [("t", one)]);
    let reply = get(&api, &ping(&old)).await;
    assert_eq!(
        (reply.keep(), times(&reply.rows())),
        ("no-cache", vec![120_000])
    );
    let new = rev(&api).await;
    assert_ne!(new, old);

    let next = hotwash_server::router(
        runs(folder.path()),
        maps(folder.path()),
        plugins(folder.path()).0,
        Foreign::Hidden,
        "test 2",
        None,
    );
    assert_ne!(rev(&next).await, new);
}

#[tokio::test]
async fn a_run_that_changes_while_it_is_read_is_not_kept() {
    let folder = run();
    let api = api(folder.path());
    let path = format!("{}?rev={}", table("demo.touches"), rev(&api).await);
    let reply = get(&api, &path).await;
    assert_eq!((reply.status.as_u16(), reply.keep()), (200, "no-cache"));
}

#[tokio::test]
async fn a_failing_derive_fails_only_its_table() {
    let folder = run();
    let api = api(folder.path());
    for name in ["demo.fails", "demo.panics"] {
        for _ in 0..10 {
            let failed = get(&api, &table(name)).await.code();
            assert_eq!(failed, (500, "internal".into()));
        }
    }
    assert_eq!(times(&get(&api, &table("demo.ping")).await.rows()), TIMES);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_derived_table_is_made_once() {
    let folder = run();
    let (plugins, made) = plugins(folder.path());
    let api = hotwash_server::router(
        runs(folder.path()),
        maps(folder.path()),
        plugins,
        Foreign::Hidden,
        "test 1",
        None,
    );
    let asked: Vec<_> = (0..8)
        .map(|i| {
            let api = api.clone();
            let part = if i % 2 == 0 { "" } else { "/1" };
            let path = format!("{}{part}", table("demo.seen"));
            tokio::spawn(async move { get(&api, &path).await.status })
        })
        .collect();
    for reply in asked {
        assert_eq!(reply.await.unwrap(), StatusCode::OK);
    }
    assert_eq!(made.load(Ordering::SeqCst), 1);
}

/// Derives eight tables, slowly, and counts how many at once.
struct Slow {
    now: Arc<AtomicU32>,
    most: Arc<AtomicU32>,
}

impl Plugin for Slow {
    fn name(&self) -> &'static str {
        "slow"
    }

    fn reads(&self) -> &'static [Read] {
        &[]
    }

    fn derived(&self) -> &'static [&'static str] {
        &[
            "slow.a", "slow.b", "slow.c", "slow.d", "slow.e", "slow.f", "slow.g", "slow.h",
            "slow.i", "slow.j", "slow.k", "slow.l", "slow.m", "slow.n", "slow.o", "slow.p",
        ]
    }

    fn scene(&self, _: &Tables, _: SampleGap) -> Result<Box<dyn Scene>, TableError> {
        unreachable!("the server draws nothing")
    }

    fn derive(&self, table: &str, _: &dyn RunRead) -> Result<RecordBatch, DeriveError> {
        let now = self.now.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(now, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(300));
        self.now.fetch_sub(1, Ordering::SeqCst);
        Err(DeriveError::failed(table, "slow"))
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn deriving_given_up_still_holds_its_place() {
    let folder = run();
    let (now, most) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
    let slow = Slow {
        now: now.clone(),
        most: most.clone(),
    };
    let names = slow.derived();
    let api = hotwash_server::router(
        runs(folder.path()),
        maps(folder.path()),
        vec![Box::new(slow)],
        Foreign::Hidden,
        "test 1",
        None,
    );
    for half in names.chunks(8) {
        let asked: Vec<_> = half
            .iter()
            .map(|name| {
                let (api, path) = (api.clone(), table(name));
                let gives_up = Duration::from_millis(50);
                tokio::spawn(async move {
                    let reply = tokio::time::timeout(gives_up, get(&api, &path)).await;
                    assert!(reply.is_err(), "{path} was answered");
                })
            })
            .collect();
        for one in asked {
            one.await.unwrap();
        }
    }
    let most = most.load(Ordering::SeqCst);
    assert!((1..=2).contains(&most), "{most} at once");
    while now.load(Ordering::SeqCst) > 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Asks for a table in the codings a client takes.
async fn coded(api: &Router, name: &str, takes: &str) -> Reply {
    let request = Request::builder().uri(table(name));
    let request = request.header(ACCEPT_ENCODING, takes);
    ask(api, request.body(Body::empty()).unwrap()).await
}

fn coding(reply: &Reply) -> &str {
    let coding = reply.headers.get(CONTENT_ENCODING);
    coding.map_or("", |coding| coding.to_str().unwrap())
}

/// A run with a table large enough to be worth packing.
fn run_with_large_table() -> tempfile::TempDir {
    let folder = run();
    let many: ArrayRef = Arc::new(Int64Array::from(vec![90_000; 1000]));
    write_table(&folder.path().join(RUN), "demo.ping", [("t", many)]);
    folder
}

#[tokio::test]
async fn a_table_comes_in_the_coding_asked_for() {
    let folder = run_with_large_table();
    let api = api(folder.path());
    let plain = get(&api, &table("demo.ping")).await.body;
    for (takes, want) in [
        ("zstd, gzip", "zstd"),
        ("gzip, deflate, br, ZSTD", "zstd"),
        ("gzip", "gzip"),
        ("zstd;q=0, gzip;q=0.5", "gzip"),
        ("zstd; q=0.000", ""),
        ("br", ""),
        ("", ""),
    ] {
        let reply = coded(&api, "demo.ping", takes).await;
        assert_eq!(coding(&reply), want, "{takes}");
        let vary: Vec<_> = reply.headers.get_all(VARY).iter().collect();
        let is_there = |v: &&axum::http::HeaderValue| **v == "accept-encoding";
        assert_eq!(vary.into_iter().filter(is_there).count(), 1, "{takes}");
        let mut unpacked = Vec::new();
        match want {
            "zstd" => zstd::stream::copy_decode(&*reply.body, &mut unpacked).unwrap(),
            "gzip" => {
                let mut reader = flate2::read::GzDecoder::new(&*reply.body);
                std::io::Read::read_to_end(&mut reader, &mut unpacked).unwrap();
            }
            _ => unpacked = reply.body.to_vec(),
        }
        assert_eq!(unpacked, plain, "{takes}");
    }
    let small = coded(&api, "core.mark", "zstd, gzip").await;
    assert_eq!(coding(&small), "", "too small to be worth it");
}

#[tokio::test]
async fn a_kept_reply_is_not_compressed_again() {
    let folder = run_with_large_table();
    let api = api(folder.path());
    for takes in ["zstd", "gzip"] {
        let first = coded(&api, "demo.ping", takes).await.body;
        let again = coded(&api, "demo.ping", takes).await.body;
        assert_eq!(first.as_ptr(), again.as_ptr(), "{takes}: the same memory");
    }
}

/// Derives eight tables, each only once the test lets it.
struct Stuck(Mutex<mpsc::Receiver<()>>);

impl Plugin for Stuck {
    fn name(&self) -> &'static str {
        "stuck"
    }

    fn reads(&self) -> &'static [Read] {
        &[]
    }

    fn derived(&self) -> &'static [&'static str] {
        &[
            "stuck.a", "stuck.b", "stuck.c", "stuck.d", "stuck.e", "stuck.f", "stuck.g", "stuck.h",
        ]
    }

    fn scene(&self, _: &Tables, _: SampleGap) -> Result<Box<dyn Scene>, TableError> {
        unreachable!("the server draws nothing")
    }

    fn derive(&self, _: &str, _: &dyn RunRead) -> Result<RecordBatch, DeriveError> {
        // An error once the test has dropped its end.
        let _ = self.0.lock().unwrap().recv();
        let one: ArrayRef = Arc::new(Int64Array::from(vec![1]));
        Ok(RecordBatch::try_from_iter([("one", one)]).unwrap())
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn slow_deriving_does_not_hold_up_the_rest() {
    let folder = run();
    let (go, wait) = mpsc::channel();
    let stuck = Stuck(Mutex::new(wait));
    let names = stuck.derived();
    let api = hotwash_server::router(
        runs(folder.path()),
        maps(folder.path()),
        vec![Box::new(stuck)],
        Foreign::Hidden,
        "test 1",
        None,
    );
    let ask = |name: &&str| {
        let (api, path) = (api.clone(), table(name));
        tokio::spawn(async move { get(&api, &path).await.status })
    };
    let derived: Vec<_> = names.iter().map(ask).collect();
    tokio::time::sleep(Duration::from_millis(200)).await;
    for path in ["/api/runs".to_owned(), table("core.player/2")] {
        let reply = tokio::time::timeout(Duration::from_secs(5), get(&api, &path)).await;
        assert_eq!(reply.unwrap().status, StatusCode::OK, "{path}");
    }
    assert!(derived.iter().all(|reply| !reply.is_finished()));
    drop(go);
    for reply in derived {
        assert_eq!(reply.await.unwrap(), StatusCode::OK);
    }
}
