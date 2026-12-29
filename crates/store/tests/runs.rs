//! Which folders are finished runs, and what is known about them.
#![expect(clippy::unwrap_used, reason = "a failure fails the test")]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use hotwash_format::core_tables;
use hotwash_store::{RunId, Runs, TableName};
use hotwash_writer::{EndReason, RunMeta, RunWriter, Value, WriterOpts};
use proptest::prelude::*;

const START: &str = "2026-11-20T19:03:12Z";

type Change = Box<dyn Fn(&Path)>;

fn writer(folder: &Path, id: &str, started: &str) -> RunWriter {
    let meta = RunMeta {
        mission: "demo".into(),
        world: "VR".into(),
        world_version: None,
        started_utc: started.into(),
        t0: 500,
        tags: serde_json::json!({}),
        settings: serde_json::json!({"gap_s": 5}),
    };
    let mut w = RunWriter::create(folder, id, &meta, WriterOpts::default()).unwrap();
    for def in core_tables() {
        let mark = def.name == "core.mark";
        let id = w.register(def).unwrap();
        if mark {
            for t in [1000, 2000, 7000] {
                let text = Value::Str("phase".into());
                let fields = Value::Json("{}".into());
                w.push(
                    id,
                    vec![Value::I64(t), text, fields, Value::Null, Value::Null],
                )
                .unwrap();
            }
        }
    }
    w
}

fn finished(folder: &Path, id: &str, started: &str) -> PathBuf {
    writer(folder, id, started).finish(EndReason::Stop).unwrap()
}

fn runs(folder: &Path) -> Runs {
    Runs::new(folder.to_owned(), Duration::ZERO)
}

fn listed(runs: &Runs) -> Vec<String> {
    let all = runs.list().unwrap();
    all.iter().map(|r| r.id().as_str().to_owned()).collect()
}

fn set_json(run: &Path, change: impl Fn(&mut serde_json::Map<String, serde_json::Value>)) {
    let path = run.join("run.json");
    let mut json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    change(json.as_object_mut().unwrap());
    fs::write(path, json.to_string()).unwrap();
}

#[test]
fn the_made_up_fight_is_a_finished_run() {
    let folder = tempfile::tempdir().unwrap();
    hotwash_synth::write_fight(folder.path()).unwrap();
    let all = runs(folder.path()).list().unwrap();
    let ends: Vec<(&str, i64)> = all
        .iter()
        .map(|r| (r.id().as_str(), r.info().end))
        .collect();
    assert_eq!(ends, [("fight", 240_000)]);
}

#[test]
fn names_are_plain() {
    for bad in ["", ".", "..", ".x", "a/b", "a\\b", "a b", "ä", "a\0"] {
        assert!(RunId::try_from(bad).is_err(), "{bad:?}");
    }
    assert!(RunId::try_from("co10_a.VR-2026").is_ok());
    for bad in [
        "",
        "core",
        "core.",
        ".unit",
        "Core.unit",
        "core.a.b",
        "core.a/b",
        "../a.b",
    ] {
        assert!(TableName::try_from(bad).is_err(), "{bad:?}");
    }
    let table = TableName::try_from("core.unit").unwrap();
    assert_eq!((table.namespace(), table.as_str()), ("core", "core.unit"));
}

proptest! {
    #[test]
    fn a_name_never_leaves_its_folder(text in "[a-c./\\\\ ]{0,6}") {
        let plain = |s: &str| Path::new(s).components().count() == 1
            && matches!(Path::new(s).components().next(), Some(std::path::Component::Normal(_)));
        if let Ok(id) = RunId::try_from(text.as_str()) {
            prop_assert!(plain(id.as_str()));
        }
        if let Ok(table) = TableName::try_from(text.as_str()) {
            prop_assert!(plain(table.as_str()));
        }
    }
}

#[test]
fn only_finished_runs_are_listed() {
    let part = |run: &Path, table: &str| {
        fs::create_dir(run.join(table)).unwrap();
        fs::write(run.join(table).join("part-0001.parquet"), "").unwrap();
    };
    let without = |key: &'static str| -> Change {
        Box::new(move |run| {
            set_json(run, |json| {
                json.remove(key);
            });
        })
    };
    let cases: Vec<(&str, bool, Change)> = vec![
        ("finished", true, Box::new(|_| ())),
        (
            "a lock nobody holds",
            true,
            Box::new(|run| fs::write(run.join("run.lock"), "").unwrap()),
        ),
        (
            "a plugin's parts",
            true,
            Box::new(move |run| part(run, "demo.ping")),
        ),
        (
            "a core table's parts",
            false,
            Box::new(move |run| part(run, "core.s")),
        ),
        (
            "no end",
            false,
            Box::new(|run| fs::remove_file(run.join("core.end.parquet")).unwrap()),
        ),
        (
            "a damaged end",
            false,
            Box::new(|run| fs::write(run.join("core.end.parquet"), "PAR1").unwrap()),
        ),
        (
            "no run.json",
            false,
            Box::new(|run| fs::remove_file(run.join("run.json")).unwrap()),
        ),
        (
            "a damaged run.json",
            false,
            Box::new(|run| fs::write(run.join("run.json"), "{").unwrap()),
        ),
        (
            "a newer format",
            false,
            Box::new(|run| {
                set_json(run, |json| {
                    json.insert("format".into(), "2.0".into());
                });
            }),
        ),
        ("no mission", false, without("mission")),
        ("no world", false, without("world")),
        ("no start", false, without("started_utc")),
        ("no t0", false, without("t0")),
        ("no plugins", false, without("plugins")),
    ];
    for (case, there, change) in cases {
        let folder = tempfile::tempdir().unwrap();
        finished(folder.path(), "good", START);
        change(&finished(folder.path(), "other", START));
        let runs = runs(folder.path());
        let want: &[&str] = if there { &["other", "good"] } else { &["good"] };
        assert_eq!(listed(&runs), want, "{case}");
        let other = runs.get(&RunId::try_from("other").unwrap()).unwrap();
        assert_eq!(other.is_some(), there, "{case}");
    }
}

/// The Parquet library panics on some damaged files instead of giving an error.
#[test]
fn no_damage_to_one_run_hides_the_others() {
    let folder = tempfile::tempdir().unwrap();
    finished(folder.path(), "good", START);
    let end = finished(folder.path(), "other", START).join("core.end.parquet");
    let whole = fs::read(&end).unwrap();
    let runs = runs(folder.path());
    for at in 0..whole.len() {
        let mut damaged = whole.clone();
        damaged[at] ^= 0xff;
        fs::write(&end, damaged).unwrap();
        assert!(listed(&runs).contains(&"good".to_owned()), "byte {at}");
    }
}

#[cfg(unix)]
#[test]
fn a_run_whose_lock_cannot_be_looked_at_is_not_listed() {
    let folder = tempfile::tempdir().unwrap();
    let lock = finished(folder.path(), "run", START).join("run.lock");
    fs::write(&lock, "").unwrap();
    fs::set_permissions(&lock, std::os::unix::fs::PermissionsExt::from_mode(0o000)).unwrap();
    assert_eq!(listed(&runs(folder.path())), [""; 0]);
}

#[test]
fn a_run_being_written_is_not_listed() {
    let folder = tempfile::tempdir().unwrap();
    let run = finished(folder.path(), "run", START);
    let lock = fs::File::create(run.join("run.lock")).unwrap();
    lock.lock().unwrap();
    assert_eq!(listed(&runs(folder.path())), [""; 0]);
}

#[test]
fn a_table_that_cannot_be_read_is_broken_not_gone() {
    let folder = tempfile::tempdir().unwrap();
    let run = finished(folder.path(), "run", START);
    fs::create_dir(run.join("demo.ping")).unwrap();
    fs::write(run.join("demo.ping/part-0001.parquet"), "").unwrap();
    fs::write(run.join("demo.pong.parquet"), "PAR1").unwrap();
    let all = runs(folder.path()).list().unwrap();
    let name = |s: &str| TableName::try_from(s).unwrap();
    assert!(all[0].broken(&name("demo.ping")) && all[0].broken(&name("demo.pong")));
    assert!(!all[0].broken(&name("core.mark")) && !all[0].broken(&name("demo.none")));
    let tables: Vec<(&str, u64)> = all[0].tables().map(|(t, n)| (t.as_str(), n)).collect();
    assert_eq!(tables, [("core.end", 1), ("core.mark", 3)]);
}

#[test]
fn a_run_says_what_run_json_and_its_end_say() {
    let folder = tempfile::tempdir().unwrap();
    finished(folder.path(), "run", START);
    let all = runs(folder.path()).list().unwrap();
    let info = all[0].info();
    assert_eq!((info.mission.as_str(), info.world.as_str()), ("demo", "VR"));
    assert_eq!((info.t0, info.end, info.gap_s), (500, 7000, Some(5.0)));
    assert_eq!(info.plugins["core"].to_string(), "1.0");
}

#[test]
fn runs_come_newest_first() {
    let folder = tempfile::tempdir().unwrap();
    finished(folder.path(), "a", "2026-11-20T19:03:12Z");
    finished(folder.path(), "b", "2026-11-21T19:03:12Z");
    finished(folder.path(), "c", "2026-11-20T19:03:12Z");
    assert_eq!(listed(&runs(folder.path())), ["b", "c", "a"]);
}

#[test]
fn a_new_run_shows_up_when_looked_for_again() {
    let folder = tempfile::tempdir().unwrap();
    let often = runs(folder.path());
    let seldom = Runs::new(folder.path().to_owned(), Duration::from_secs(3600));
    assert_eq!((listed(&often).len(), listed(&seldom).len()), (0, 0));
    let run = finished(folder.path(), "run", START);
    assert_eq!((listed(&often).len(), listed(&seldom).len()), (1, 0));
    fs::remove_dir_all(run).unwrap();
    assert_eq!(listed(&often), [""; 0]);
}

#[test]
fn a_changed_file_changes_the_stamp() {
    let folder = tempfile::tempdir().unwrap();
    let path = finished(folder.path(), "run", START);
    let runs = runs(folder.path());
    let run = runs.list().unwrap().remove(0);
    assert!(run.unchanged());
    fs::write(path.join("demo.ping.parquet"), "").unwrap();
    assert!(!run.unchanged());
    let again = runs.list().unwrap().remove(0);
    assert!(again.unchanged() && again.stamp() != run.stamp());
}
