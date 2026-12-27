//! The part writer: parts by `t`, the late window, the merge and recovery.
#![expect(
    clippy::unwrap_used,
    clippy::many_single_char_names,
    clippy::map_unwrap_or,
    reason = "test helpers: a failure fails the test; short names follow the rows they build"
)]

use std::fs::File;
use std::path::{Path, PathBuf};

use arrow_array::{Array, Int64Array, RecordBatch, StringArray};
use hotwash_format::{core_tables, Column, TableDef, Ty, Version};
use hotwash_writer::{
    is_live, recover, EndReason, Row, RunMeta, RunWriter, TableId, Value, WorldVersion, WriteError,
    WriterOpts,
};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use proptest::prelude::*;

const OPTS: WriterOpts = WriterOpts {
    part_ms: 60_000,
    late_ms: 10_000,
};

fn meta() -> RunMeta {
    RunMeta {
        mission: "probe".into(),
        world: "VR".into(),
        world_version: None,
        started_utc: "2026-11-26T12:00:00Z".into(),
        t0: 0,
        tags: serde_json::json!(["test"]),
        settings: serde_json::json!({}),
    }
}

/// A writer with every core table registered, as the extension does; returns `core.s`'s id.
fn writer(dir: &Path) -> (RunWriter, TableId) {
    let mut w = RunWriter::create(dir, "run1", &meta(), OPTS).unwrap();
    let mut s = None;
    for def in core_tables() {
        let name = def.name.clone();
        let id = w.register(def).unwrap();
        if name == "core.s" {
            s = Some(id);
        }
    }
    (w, s.unwrap())
}

/// A `core.s` row at `t` for unit `u`.
fn s_row(t: i64, u: u32) -> Row {
    vec![
        Value::I64(t),
        Value::U32(u),
        Value::F32(1.0),
        Value::F32(2.0),
        Value::F32(3.0),
        Value::U32(90),
        Value::U32(0),
        Value::U32(0),
        Value::U32(0),
        Value::F32(1.0),
        Value::U32(0),
        Value::F32(0.0),
        Value::F32(0.0),
        Value::Null,
        Value::I64(t),
    ]
}

fn read(path: &Path) -> (Vec<RecordBatch>, Vec<(String, String)>) {
    let b = ParquetRecordBatchReaderBuilder::try_new(File::open(path).unwrap()).unwrap();
    let kv = b
        .metadata()
        .file_metadata()
        .key_value_metadata()
        .map(|kv| {
            kv.iter()
                .map(|e| (e.key.clone(), e.value.clone().unwrap_or_default()))
                .collect()
        })
        .unwrap_or_default();
    let batches = b.build().unwrap().map(Result::unwrap).collect();
    (batches, kv)
}

fn ts(path: &Path) -> Vec<i64> {
    let (batches, _) = read(path);
    batches
        .iter()
        .flat_map(|b| {
            let a = b
                .column_by_name("t")
                .unwrap()
                .as_any()
                .downcast_ref::<Int64Array>()
                .unwrap()
                .clone();
            a.values().to_vec()
        })
        .collect()
}

fn kv(path: &Path, key: &str) -> String {
    let (_, kv) = read(path);
    kv.into_iter()
        .find(|(k, _)| k == key)
        .unwrap_or_else(|| panic!("no {key}"))
        .1
}

fn run(dir: &Path) -> PathBuf {
    dir.join("run1")
}

#[test]
fn a_part_closes_after_span_and_late_window() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut w, s) = writer(tmp.path());
    w.push(s, s_row(1_000, 1)).unwrap();
    w.push(s, s_row(59_000, 1)).unwrap();
    let part = run(tmp.path()).join("core.s/part-0001.parquet");
    w.tick(69_999).unwrap();
    assert!(!part.exists(), "part 1 is still open");
    w.tick(70_000).unwrap();
    assert!(part.exists(), "part 1 is closed");
    assert_eq!(ts(&part), vec![1_000, 59_000]);
}

#[test]
fn a_closed_part_is_in_the_part_writes_once() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut w, s) = writer(tmp.path());
    w.push(s, s_row(1_000, 1)).unwrap();
    w.push(s, s_row(2_000, 2)).unwrap();
    w.tick(69_999).unwrap();
    assert!(w.take_part_writes().is_empty(), "nothing closed yet");
    w.tick(70_000).unwrap();
    let parts = w.take_part_writes();
    assert_eq!(parts.len(), 1, "{parts:?}");
    assert_eq!(
        (parts[0].table.as_str(), parts[0].part, parts[0].rows),
        ("core.s", 1, 2)
    );
    assert!(parts[0].ms >= 0.0);
    assert!(w.take_part_writes().is_empty(), "taken");
}

#[test]
fn end_writes_the_last_parts_before_the_merge_and_finish_keeps_one_end_row() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut w, s) = writer(tmp.path());
    w.push(s, s_row(1_000, 1)).unwrap();
    w.end(EndReason::Stop).unwrap();
    let parts = w.take_part_writes();
    assert!(
        parts.iter().any(|p| p.table == "core.s" && p.rows == 1),
        "{parts:?}"
    );
    assert!(
        parts.iter().any(|p| p.table == "core.end" && p.rows == 1),
        "{parts:?}"
    );
    w.end(EndReason::Stop).unwrap();
    let out = w.finish(EndReason::Stop).unwrap();
    assert_eq!(ts(&out.join("core.end.parquet")), vec![1_000]);
    assert_eq!(ts(&out.join("core.s.parquet")), vec![1_000]);
}

#[test]
fn a_late_row_goes_into_its_part_while_open() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut w, s) = writer(tmp.path());
    w.push(s, s_row(61_000, 1)).unwrap();
    w.tick(65_000).unwrap();
    w.push(s, s_row(55_000, 2)).unwrap();
    w.tick(70_000).unwrap();
    let dir = run(tmp.path()).join("core.s");
    assert_eq!(ts(&dir.join("part-0001.parquet")), vec![55_000]);
    assert!(!dir.join("part-0002.parquet").exists());
}

#[test]
fn a_row_later_than_the_window_goes_into_the_open_part() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut w, s) = writer(tmp.path());
    w.push(s, s_row(10_000, 1)).unwrap();
    w.push(s, s_row(62_000, 1)).unwrap();
    w.tick(75_000).unwrap();
    w.push(s, s_row(30_000, 2)).unwrap();
    w.tick(130_000).unwrap();
    let dir = run(tmp.path()).join("core.s");
    assert_eq!(ts(&dir.join("part-0001.parquet")), vec![10_000]);
    assert_eq!(ts(&dir.join("part-0002.parquet")), vec![30_000, 62_000]);
    let out = w.finish(EndReason::Stop).unwrap();
    assert_eq!(
        ts(&out.join("core.s.parquet")),
        vec![10_000, 30_000, 62_000]
    );
}

#[test]
fn finish_merges_and_removes_parts() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut w, s) = writer(tmp.path());
    w.push(s, s_row(150_000, 1)).unwrap();
    w.push(s, s_row(5_000, 1)).unwrap();
    w.push(s, s_row(70_000, 1)).unwrap();
    w.push(s, s_row(5_000, 2)).unwrap();
    w.tick(80_000).unwrap();
    w.push(s, s_row(130_000, 1)).unwrap();
    let out = w.finish(EndReason::Stop).unwrap();
    assert_eq!(out, run(tmp.path()));
    let merged = out.join("core.s.parquet");
    assert_eq!(ts(&merged), vec![5_000, 5_000, 70_000, 130_000, 150_000]);
    // stable: the two rows at 5 000 keep their push order (u = 1, then 2)
    let (b, _) = read(&merged);
    let u = b[0]
        .column_by_name("u")
        .unwrap()
        .as_any()
        .downcast_ref::<arrow_array::UInt32Array>()
        .unwrap()
        .clone();
    assert_eq!(&u.values()[..2], &[1, 2]);
    assert!(!out.join("core.s").exists());
    let end = out.join("core.end.parquet");
    assert_eq!(ts(&end), vec![150_000]);
    let (b, _) = read(&end);
    let r = b[0]
        .column_by_name("reason")
        .unwrap()
        .as_any()
        .downcast_ref::<StringArray>()
        .unwrap()
        .value(0)
        .to_owned();
    assert_eq!(r, "stop");
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("run.json")).unwrap()).unwrap();
    assert_eq!(json["format"], "1.0");
    assert_eq!(json["run"], "run1");
    assert_eq!(json["world"], "VR");
    assert_eq!(
        json["plugins"],
        serde_json::json!([{"name": "core", "version": "1.0"}])
    );
}

#[test]
fn recover_merges_leftovers_and_ends_with_crash() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut w, s) = writer(tmp.path());
    w.push(s, s_row(1_000, 1)).unwrap();
    w.push(s, s_row(61_000, 1)).unwrap();
    w.push(s, s_row(125_000, 1)).unwrap();
    w.tick(200_000).unwrap();
    w.push(s, s_row(250_000, 1)).unwrap(); // open, lost with the crash
    drop(w);
    let dir = run(tmp.path());
    assert!(dir.join("core.s/part-0003.parquet").exists());
    recover(&dir).unwrap();
    assert_eq!(
        ts(&dir.join("core.s.parquet")),
        vec![1_000, 61_000, 125_000]
    );
    assert!(!dir.join("core.s").exists());
    let end = dir.join("core.end.parquet");
    assert_eq!(ts(&end), vec![125_000]);
    let (b, _) = read(&end);
    assert_eq!(b.iter().map(RecordBatch::num_rows).sum::<usize>(), 1);
    let r = b[0]
        .column_by_name("reason")
        .unwrap()
        .as_any()
        .downcast_ref::<StringArray>()
        .unwrap()
        .value(0)
        .to_owned();
    assert_eq!(r, "crash");
    assert!(!dir.join("core.end").exists());
}

#[test]
fn register_after_rows_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut w, s) = writer(tmp.path());
    w.push(s, s_row(1_000, 1)).unwrap();
    let s_def = core_tables()
        .into_iter()
        .find(|t| t.name == "core.s")
        .unwrap();
    assert!(matches!(w.register(s_def), Err(WriteError::Register(..))));
    let fresh = TableDef {
        name: "ace.wound".into(),
        plugin: "ace".into(),
        version: Version { major: 2, minor: 1 },
        columns: vec![
            Column {
                name: "t".into(),
                ty: Ty::I64,
                nullable: false,
            },
            Column {
                name: "u".into(),
                ty: Ty::U32,
                nullable: false,
            },
        ],
        timed: true,
    };
    w.register(fresh).unwrap();
}

#[test]
fn a_bad_row_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut w, s) = writer(tmp.path());
    assert!(matches!(
        w.push(s, vec![Value::I64(1)]),
        Err(WriteError::Row(..))
    ));
    let mut wrong = s_row(1, 1);
    wrong[1] = Value::Str("x".into());
    assert!(matches!(w.push(s, wrong), Err(WriteError::Row(..))));
    let mut null = s_row(1, 1);
    null[1] = Value::Null;
    assert!(matches!(w.push(s, null), Err(WriteError::Row(..))));
}

#[test]
fn an_existing_run_folder_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::create_dir(tmp.path().join("run1")).unwrap();
    assert!(matches!(
        RunWriter::create(tmp.path(), "run1", &meta(), OPTS),
        Err(WriteError::Exists(_))
    ));
}

#[test]
fn metadata_carries_versions_and_span() {
    let tmp = tempfile::tempdir().unwrap();
    let mut w = RunWriter::create(tmp.path(), "run1", &meta(), OPTS).unwrap();
    for def in core_tables() {
        w.register(def).unwrap();
    }
    let ace = w
        .register(TableDef {
            name: "ace.wound".into(),
            plugin: "ace".into(),
            version: Version { major: 2, minor: 1 },
            columns: vec![
                Column {
                    name: "t".into(),
                    ty: Ty::I64,
                    nullable: false,
                },
                Column {
                    name: "parts".into(),
                    ty: Ty::ListF32,
                    nullable: true,
                },
                Column {
                    name: "info".into(),
                    ty: Ty::Json,
                    nullable: false,
                },
            ],
            timed: true,
        })
        .unwrap();
    w.push(
        ace,
        vec![
            Value::I64(61_000),
            Value::ListF32(vec![0.5, 1.0]),
            Value::Json("{}".into()),
        ],
    )
    .unwrap();
    w.push(
        ace,
        vec![
            Value::I64(200_000),
            Value::Null,
            Value::Json("{\"a\":1}".into()),
        ],
    )
    .unwrap();
    w.tick(130_000).unwrap();
    let part = run(tmp.path()).join("ace.wound/part-0002.parquet");
    assert_eq!(kv(&part, "hotwash.format"), "1.0");
    assert_eq!(kv(&part, "hotwash.plugin"), "ace");
    assert_eq!(kv(&part, "hotwash.plugin_version"), "2.1");
    assert_eq!(kv(&part, "hotwash.span"), "60000-120000");
    let out = w.finish(EndReason::MissionEnd).unwrap();
    let merged = out.join("ace.wound.parquet");
    assert_eq!(kv(&merged, "hotwash.plugin_version"), "2.1");
    assert_eq!(kv(&merged, "hotwash.span"), "60000-240000");
    let (b, _) = read(&merged);
    assert!(b[0].column_by_name("parts").unwrap().is_null(1));
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("run.json")).unwrap()).unwrap();
    assert_eq!(
        json["plugins"],
        serde_json::json!([{"name": "ace", "version": "2.1"}, {"name": "core", "version": "1.0"}])
    );
}

#[test]
fn the_merge_streams_many_rows_in_t_order() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut w, s) = writer(tmp.path());
    let mut x: u64 = 7;
    let mut want = Vec::new();
    for i in 0..30_000u32 {
        x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let now = i64::from(i) * 10; // 0 .. 300 s
        let t = (now - i64::try_from(x >> 49).unwrap() % 40_000).max(0); // up to 40 s late
        w.push(s, s_row(t, i)).unwrap();
        want.push(t);
        if i % 100 == 0 {
            w.tick(now).unwrap();
        }
    }
    want.sort_unstable();
    let out = w.finish(EndReason::Stop).unwrap();
    let merged = out.join("core.s.parquet");
    assert_eq!(ts(&merged), want);
    let (b, _) = read(&merged);
    let mut u: Vec<u32> = b
        .iter()
        .flat_map(|b| {
            b.column_by_name("u")
                .unwrap()
                .as_any()
                .downcast_ref::<arrow_array::UInt32Array>()
                .unwrap()
                .values()
                .to_vec()
        })
        .collect();
    u.sort_unstable();
    assert_eq!(u, (0..30_000).collect::<Vec<_>>());
}

#[test]
fn recover_twice_adds_no_second_end() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut w, s) = writer(tmp.path());
    w.push(s, s_row(1_000, 1)).unwrap();
    w.tick(80_000).unwrap();
    drop(w);
    let dir = run(tmp.path());
    recover(&dir).unwrap();
    recover(&dir).unwrap();
    assert_eq!(ts(&dir.join("core.end.parquet")), vec![1_000]);
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("run.json")).unwrap()).unwrap();
    assert_eq!(
        json["plugins"],
        serde_json::json!([{"name": "core", "version": "1.0"}])
    );
}

proptest! {
    #[test]
    fn a_world_version_is_40_hex_digits(text in "[0-9a-fA-F]{40}") {
        let version: WorldVersion = text.parse().unwrap();
        prop_assert_eq!(version.to_string(), text.to_lowercase());
        for bad in [&text[1..], &format!("{text}0"), &format!("g{}", &text[1..]), "", &"é".repeat(20)] {
            prop_assert!(bad.parse::<WorldVersion>().is_err(), "{:?}", bad);
        }
    }
}

#[test]
fn run_json_names_the_world_version_when_known() {
    let version = "ab".repeat(20);
    for known in [Some(version.as_str()), None] {
        let tmp = tempfile::tempdir().unwrap();
        let meta = RunMeta {
            world_version: known.map(|v| v.parse().unwrap()),
            ..meta()
        };
        drop(RunWriter::create(tmp.path(), "run1", &meta, OPTS).unwrap());
        // After a crash too.
        recover(&run(tmp.path())).unwrap();
        let text = std::fs::read_to_string(run(tmp.path()).join("run.json")).unwrap();
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        let named = json.get("world_version").map(|v| v.as_str().unwrap());
        assert_eq!(named, known);
    }
}

#[test]
fn a_failed_part_write_keeps_the_rows_for_the_next_tick() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut w, s) = writer(tmp.path());
    let ace = w
        .register(TableDef {
            name: "ace.wound".into(),
            plugin: "ace".into(),
            version: Version { major: 1, minor: 0 },
            columns: vec![Column {
                name: "t".into(),
                ty: Ty::I64,
                nullable: false,
            }],
            timed: true,
        })
        .unwrap();
    w.push(s, s_row(1_000, 1)).unwrap();
    w.push(ace, vec![Value::I64(2_000)]).unwrap();
    // a file where core.s's part folder should be: writing core.s's part fails
    let blocker = run(tmp.path()).join("core.s");
    std::fs::write(&blocker, b"").unwrap();
    assert!(w.tick(70_000).is_err());
    std::fs::remove_file(&blocker).unwrap();
    w.push(s, s_row(5_000, 2)).unwrap();
    w.tick(70_000).unwrap();
    let dir = run(tmp.path());
    assert_eq!(
        ts(&dir.join("core.s/part-0001.parquet")),
        vec![1_000, 5_000]
    );
    assert_eq!(ts(&dir.join("ace.wound/part-0001.parquet")), vec![2_000]);
    let out = w.finish(EndReason::Stop).unwrap();
    assert_eq!(ts(&out.join("core.s.parquet")), vec![1_000, 5_000]);
    assert_eq!(ts(&out.join("ace.wound.parquet")), vec![2_000]);
}

#[test]
fn recover_leaves_what_is_not_the_writers_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut w, s) = writer(tmp.path());
    w.push(s, s_row(1_000, 1)).unwrap();
    w.tick(80_000).unwrap();
    drop(w);
    let dir = run(tmp.path());
    // Foreign content: a folder without parts, a file and temp files beside the parts.
    std::fs::create_dir_all(dir.join("photos/deeper")).unwrap();
    std::fs::write(dir.join("photos/keep.txt"), "x").unwrap();
    std::fs::write(dir.join("photos/deeper/x.tmp"), "x").unwrap();
    std::fs::write(dir.join("core.s/notes.txt"), "x").unwrap();
    std::fs::write(dir.join("core.s/other.tmp"), "x").unwrap();
    std::fs::write(dir.join("core.s/part-0009.parquet.tmp"), "torn").unwrap();
    std::fs::write(dir.join("scratch.tmp"), "x").unwrap();
    assert!(hotwash_writer::has_parts(&dir));
    recover(&dir).unwrap();
    assert_eq!(ts(&dir.join("core.s.parquet")), vec![1_000]);
    for kept in [
        "photos/keep.txt",
        "photos/deeper/x.tmp",
        "core.s/notes.txt",
        "core.s/other.tmp",
        "scratch.tmp",
    ] {
        assert!(dir.join(kept).exists(), "{kept} removed");
    }
    assert!(!dir.join("core.s/part-0001.parquet").exists());
    assert!(!dir.join("core.s/part-0009.parquet.tmp").exists());
    assert!(!dir.join("photos.parquet").exists());
    assert!(!hotwash_writer::has_parts(&dir));
}

#[test]
fn a_folder_without_parts_is_no_table_and_no_run_to_recover() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(tmp.path().join("photos")).unwrap();
    std::fs::write(tmp.path().join("photos/keep.txt"), "x").unwrap();
    assert!(!hotwash_writer::has_parts(tmp.path()));
}

#[test]
fn a_part_written_before_another_tables_write_failed_is_never_written_again() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut w, s) = writer(tmp.path());
    // registered after the core tables: written after core.s in the same tick
    let ace = w
        .register(TableDef {
            name: "ace.wound".into(),
            plugin: "ace".into(),
            version: Version { major: 1, minor: 0 },
            columns: vec![Column {
                name: "t".into(),
                ty: Ty::I64,
                nullable: false,
            }],
            timed: true,
        })
        .unwrap();
    w.push(s, s_row(1_000, 1)).unwrap();
    w.push(ace, vec![Value::I64(2_000)]).unwrap();
    // a folder where ace.wound's part 1 temp file goes: core.s's part 1 is written, then the
    // tick fails at ace.wound's
    let squat = run(tmp.path()).join("ace.wound/part-0001.parquet.tmp");
    std::fs::create_dir_all(&squat).unwrap();
    assert!(w.tick(70_000).is_err());
    let dir = run(tmp.path());
    assert_eq!(ts(&dir.join("core.s/part-0001.parquet")), vec![1_000]);
    // a row of core.s's written part comes now: it must not make a second part 1 file
    w.push(s, s_row(5_000, 2)).unwrap();
    std::fs::remove_dir(&squat).unwrap();
    w.tick(70_000).unwrap();
    assert_eq!(
        ts(&dir.join("core.s/part-0001.parquet")),
        vec![1_000],
        "part 1 not overwritten"
    );
    assert_eq!(ts(&dir.join("ace.wound/part-0001.parquet")), vec![2_000]);
    let out = w.finish(EndReason::Stop).unwrap();
    assert_eq!(ts(&out.join("core.s.parquet")), vec![1_000, 5_000]);
    assert_eq!(ts(&out.join("ace.wound.parquet")), vec![2_000]);
}

#[test]
fn a_live_run_holds_its_lock_and_is_not_recovered() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut w, s) = writer(tmp.path());
    w.push(s, s_row(1_000, 1)).unwrap();
    w.tick(80_000).unwrap();
    let dir = run(tmp.path());
    assert!(dir.join("run.lock").exists());
    assert!(is_live(&dir), "the writer holds run.lock");
    assert!(recover(&dir).is_err(), "a live run is refused");
    assert!(dir.join("core.s/part-0001.parquet").exists(), "left alone");
    assert!(!dir.join("core.end.parquet").exists());
    // the process is lost: the OS drops the lock with the file handle
    drop(w);
    assert!(!is_live(&dir));
    recover(&dir).unwrap();
    assert_eq!(ts(&dir.join("core.s.parquet")), vec![1_000]);
    assert!(
        !dir.join("run.lock").exists(),
        "recovered: the lock file removed"
    );
}

#[test]
fn a_finished_run_leaves_no_lock() {
    let tmp = tempfile::tempdir().unwrap();
    let (w, _) = writer(tmp.path());
    let out = w.finish(EndReason::Stop).unwrap();
    assert!(!out.join("run.lock").exists());
    assert!(!is_live(&out));
}
