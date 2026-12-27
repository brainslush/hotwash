//! A native plugin attached to a run (design 5.1): its own writer in the core's run folder,
//! merged by the core's `finish` or, for parts written after it, by `recover`.
#![expect(
    clippy::unwrap_used,
    reason = "test helpers: a failure fails the test; short names follow the rows they build"
)]

use std::fs::File;
use std::path::{Path, PathBuf};

use arrow_array::{Array, Int64Array, UInt32Array};
use hotwash_format::{core_tables, Column, TableDef, Ty, Version};
use hotwash_writer::{recover, EndReason, RunMeta, RunWriter, TableId, Value, WriterOpts};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

const OPTS: WriterOpts = WriterOpts {
    part_ms: 60_000,
    late_ms: 10_000,
};

const V1: Version = Version { major: 1, minor: 0 };

fn meta() -> RunMeta {
    RunMeta {
        mission: "probe".into(),
        world: "VR".into(),
        world_version: None,
        started_utc: "2026-11-28T12:00:00Z".into(),
        t0: 0,
        tags: serde_json::json!({}),
        settings: serde_json::json!({}),
    }
}

fn core(dir: &Path, opts: WriterOpts) -> RunWriter {
    let mut w = RunWriter::create(dir, "run1", &meta(), opts).unwrap();
    for def in core_tables() {
        w.register(def).unwrap();
    }
    w
}

fn col(name: &str, ty: Ty, nullable: bool) -> Column {
    Column {
        name: name.into(),
        ty,
        nullable,
    }
}

fn ping_def() -> TableDef {
    TableDef {
        name: "demo.ping".into(),
        plugin: "demo".into(),
        version: V1,
        columns: vec![col("t", Ty::I64, false), col("u", Ty::U32, false)],
        timed: true,
    }
}

fn demo(run_dir: &Path) -> (RunWriter, TableId) {
    let mut w = RunWriter::attach(run_dir, "demo", V1).unwrap();
    let id = w.register(ping_def()).unwrap();
    (w, id)
}

fn ping(t: i64, u: u32) -> Vec<Value> {
    vec![Value::I64(t), Value::U32(u)]
}

fn column<A: Array + Clone + 'static>(path: &Path, name: &str) -> Vec<A> {
    let b = ParquetRecordBatchReaderBuilder::try_new(File::open(path).unwrap()).unwrap();
    b.build()
        .unwrap()
        .map(|b| {
            b.unwrap()
                .column_by_name(name)
                .unwrap()
                .as_any()
                .downcast_ref::<A>()
                .unwrap()
                .clone()
        })
        .collect()
}

fn ts(path: &Path) -> Vec<i64> {
    column::<Int64Array>(path, "t")
        .iter()
        .flat_map(|a| a.values().to_vec())
        .collect()
}

fn plugins(run_dir: &Path) -> serde_json::Value {
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(run_dir.join("run.json")).unwrap()).unwrap();
    json["plugins"].clone()
}

fn run(dir: &Path) -> PathBuf {
    dir.join("run1")
}

#[test]
fn an_attached_plugin_writes_parts_the_core_merges() {
    let tmp = tempfile::tempdir().unwrap();
    let mut c = core(tmp.path(), OPTS);
    let dir = run(tmp.path());
    let before = std::fs::read_to_string(dir.join("run.json")).unwrap();
    let (mut d, p) = demo(&dir);
    d.push(p, ping(65_000, 2)).unwrap();
    d.push(p, ping(1_000, 1)).unwrap();
    d.tick(80_000).unwrap();
    assert!(dir.join("demo.ping/part-0001.parquet").exists());
    d.push(p, ping(90_000, 3)).unwrap();
    // The rule: the plugin finishes before the core's stop.
    assert_eq!(d.finish(EndReason::Stop).unwrap(), dir);
    assert!(dir.join("demo.ping/part-0002.parquet").exists());
    assert!(
        !dir.join("demo.ping.parquet").exists(),
        "the plugin merges nothing"
    );
    assert!(!dir.join("core.end").exists(), "the plugin writes no end");
    assert_eq!(
        std::fs::read_to_string(dir.join("run.json")).unwrap(),
        before,
        "the plugin leaves run.json alone"
    );
    c.tick(80_000).unwrap();
    c.finish(EndReason::Stop).unwrap();
    let merged = dir.join("demo.ping.parquet");
    assert_eq!(ts(&merged), vec![1_000, 65_000, 90_000]);
    let u: Vec<u32> = column::<UInt32Array>(&merged, "u")
        .iter()
        .flat_map(|a| a.values().to_vec())
        .collect();
    assert_eq!(u, vec![1, 2, 3]);
    assert!(!dir.join("demo.ping").exists());
    assert_eq!(ts(&dir.join("core.end.parquet")).len(), 1);
    assert_eq!(
        plugins(&dir),
        serde_json::json!([{"name": "core", "version": "1.0"}, {"name": "demo", "version": "1.0"}])
    );
    assert!(!hotwash_writer::has_parts(&dir));
}

#[test]
fn late_parts_of_an_attached_plugin_are_merged_by_recover() {
    let tmp = tempfile::tempdir().unwrap();
    let c = core(tmp.path(), OPTS);
    let dir = run(tmp.path());
    let (mut d, p) = demo(&dir);
    d.push(p, ping(1_000, 1)).unwrap();
    d.tick(80_000).unwrap();
    d.push(p, ping(70_000, 2)).unwrap();
    // The core stops first: it merges the one part there is.
    c.finish(EndReason::Stop).unwrap();
    assert_eq!(ts(&dir.join("demo.ping.parquet")), vec![1_000]);
    d.push(p, ping(130_000, 3)).unwrap();
    d.finish(EndReason::Stop).unwrap();
    assert!(
        hotwash_writer::has_parts(&dir),
        "the late parts wait for recover"
    );
    recover(&dir).unwrap();
    assert_eq!(
        ts(&dir.join("demo.ping.parquet")),
        vec![1_000, 70_000, 130_000]
    );
    assert!(!dir.join("demo.ping").exists());
    assert_eq!(ts(&dir.join("core.end.parquet")).len(), 1, "no crash end");
    assert!(!hotwash_writer::has_parts(&dir));
}

#[test]
fn a_plugin_only_in_late_parts_still_joins_the_plugins_list() {
    let tmp = tempfile::tempdir().unwrap();
    let c = core(tmp.path(), OPTS);
    let dir = run(tmp.path());
    let (mut d, p) = demo(&dir);
    d.push(p, ping(1_000, 1)).unwrap();
    c.finish(EndReason::Stop).unwrap();
    d.finish(EndReason::Stop).unwrap();
    recover(&dir).unwrap();
    assert_eq!(ts(&dir.join("demo.ping.parquet")), vec![1_000]);
    assert_eq!(
        plugins(&dir),
        serde_json::json!([{"name": "core", "version": "1.0"}, {"name": "demo", "version": "1.0"}])
    );
}

#[test]
fn leftover_parts_already_in_the_merged_file_are_not_merged_twice() {
    let tmp = tempfile::tempdir().unwrap();
    let c = core(tmp.path(), OPTS);
    let dir = run(tmp.path());
    let (mut d, p) = demo(&dir);
    d.push(p, ping(1_000, 1)).unwrap();
    d.push(p, ping(65_000, 2)).unwrap();
    d.finish(EndReason::Stop).unwrap();
    let keep = tmp.path().join("keep");
    std::fs::create_dir(&keep).unwrap();
    for n in ["part-0001.parquet", "part-0002.parquet"] {
        std::fs::copy(dir.join("demo.ping").join(n), keep.join(n)).unwrap();
    }
    c.finish(EndReason::Stop).unwrap();
    // a crash between the merged file's rename and the parts' removal
    std::fs::create_dir(dir.join("demo.ping")).unwrap();
    for n in ["part-0001.parquet", "part-0002.parquet"] {
        std::fs::copy(keep.join(n), dir.join("demo.ping").join(n)).unwrap();
    }
    recover(&dir).unwrap();
    assert_eq!(ts(&dir.join("demo.ping.parquet")), vec![1_000, 65_000]);
    assert!(!dir.join("demo.ping").exists());
}

#[test]
fn the_attached_writer_cuts_parts_like_the_core() {
    let tmp = tempfile::tempdir().unwrap();
    let opts = WriterOpts {
        part_ms: 10_000,
        late_ms: 2_000,
    };
    let _c = core(tmp.path(), opts);
    let dir = run(tmp.path());
    let (mut d, p) = demo(&dir);
    d.push(p, ping(15_000, 1)).unwrap();
    d.tick(21_999).unwrap();
    assert!(!dir.join("demo.ping/part-0002.parquet").exists());
    d.tick(22_000).unwrap();
    assert_eq!(ts(&dir.join("demo.ping/part-0002.parquet")), vec![15_000]);
}

#[test]
fn an_attached_writer_registers_only_its_own_tables() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(
        RunWriter::attach(&tmp.path().join("nope"), "demo", V1).is_err(),
        "no run there"
    );
    let _c = core(tmp.path(), OPTS);
    let dir = run(tmp.path());
    assert!(RunWriter::attach(&dir, "core", V1).is_err());
    let mut d = RunWriter::attach(&dir, "demo", V1).unwrap();
    let mut end = core_tables()
        .into_iter()
        .find(|t| t.name == "core.end")
        .unwrap();
    assert!(d.register(end.clone()).is_err(), "core.end");
    end.name = "demo.end".into();
    assert!(d.register(end).is_err(), "plugin core under demo's name");
    let mut other = ping_def();
    other.name = "ace.ping".into();
    other.plugin = "ace".into();
    assert!(d.register(other).is_err(), "another plugin's table");
    let mut v2 = ping_def();
    v2.version = Version { major: 2, minor: 0 };
    assert!(d.register(v2).is_err(), "another version");
    assert!(d.register(ping_def()).is_ok());
}

#[test]
fn a_late_part_with_rows_before_the_merged_end_is_sorted_in() {
    let tmp = tempfile::tempdir().unwrap();
    let c = core(tmp.path(), OPTS);
    let dir = run(tmp.path());
    let (mut d, p) = demo(&dir);
    d.push(p, ping(1_000, 1)).unwrap();
    d.push(p, ping(50_000, 2)).unwrap();
    d.tick(80_000).unwrap();
    c.finish(EndReason::Stop).unwrap();
    assert_eq!(ts(&dir.join("demo.ping.parquet")), vec![1_000, 50_000]);
    // a row of the closed part 1 goes into part 2, written after the core's finish
    d.push(p, ping(30_000, 3)).unwrap();
    d.finish(EndReason::Stop).unwrap();
    assert!(dir.join("demo.ping/part-0002.parquet").exists());
    recover(&dir).unwrap();
    assert_eq!(
        ts(&dir.join("demo.ping.parquet")),
        vec![1_000, 30_000, 50_000]
    );
}

#[test]
fn a_broken_plugin_table_does_not_fail_the_core_stop() {
    let tmp = tempfile::tempdir().unwrap();
    let c = core(tmp.path(), OPTS);
    let dir = run(tmp.path());
    std::fs::create_dir(dir.join("demo.ping")).unwrap();
    std::fs::write(dir.join("demo.ping/part-0001.parquet"), b"not parquet").unwrap();
    c.finish(EndReason::Stop).unwrap();
    assert!(dir.join("core.end.parquet").exists());
    assert!(
        dir.join("demo.ping/part-0001.parquet").exists(),
        "left for recover"
    );
    assert_eq!(
        plugins(&dir),
        serde_json::json!([{"name": "core", "version": "1.0"}])
    );
}

#[test]
fn the_core_finish_leaves_a_plugins_tmp_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let c = core(tmp.path(), OPTS);
    let dir = run(tmp.path());
    let (mut d, p) = demo(&dir);
    d.push(p, ping(1_000, 1)).unwrap();
    d.tick(80_000).unwrap();
    // the plugin writing its next part right now
    std::fs::write(dir.join("demo.ping/part-0002.parquet.tmp"), b"in progress").unwrap();
    c.finish(EndReason::Stop).unwrap();
    assert_eq!(ts(&dir.join("demo.ping.parquet")), vec![1_000]);
    assert!(dir.join("demo.ping/part-0002.parquet.tmp").exists());
}

#[test]
fn flush_writes_the_open_parts_and_later_rows_go_to_a_new_part() {
    let tmp = tempfile::tempdir().unwrap();
    let _c = core(tmp.path(), OPTS);
    let dir = run(tmp.path());
    let (mut d, p) = demo(&dir);
    d.push(p, ping(1_000, 1)).unwrap();
    d.flush().unwrap();
    assert_eq!(ts(&dir.join("demo.ping/part-0001.parquet")), vec![1_000]);
    d.push(p, ping(2_000, 2)).unwrap();
    d.finish(EndReason::Stop).unwrap();
    assert_eq!(ts(&dir.join("demo.ping/part-0001.parquet")), vec![1_000]);
    assert_eq!(ts(&dir.join("demo.ping/part-0002.parquet")), vec![2_000]);
}

#[test]
fn attach_refuses_a_run_of_another_major_format() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("old");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("run.json"), r#"{"format": "2.0", "run": "old"}"#).unwrap();
    assert!(RunWriter::attach(&dir, "demo", V1).is_err());
    std::fs::write(dir.join("run.json"), r#"{"format": "1.3", "run": "old"}"#).unwrap();
    assert!(RunWriter::attach(&dir, "demo", V1).is_ok());
}
