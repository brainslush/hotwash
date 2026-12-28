//! The rows of a run's tables: whole, or cut by time, columns and size.
#![expect(clippy::unwrap_used, reason = "a failure fails the test")]

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use arrow_array::cast::AsArray;
use arrow_array::types::Int64Type;
use arrow_array::{ArrayRef, RecordBatch};
use hotwash_format::{core_tables, Column, TableDef, Ty, Version};
use hotwash_store::{Cut, Run, Runs, StoreError, TableName};
use hotwash_writer::{EndReason, RunMeta, RunWriter, Value, WriterOpts};
use proptest::prelude::*;

const ALL: usize = usize::MAX;

/// A run with a `demo.ping` at each of these times.
fn run(folder: &Path, times: &[i64]) -> Arc<Run> {
    let meta = RunMeta {
        mission: "demo".into(),
        world: "VR".into(),
        world_version: None,
        started_utc: "2026-11-20T19:03:12Z".into(),
        t0: 0,
        tags: serde_json::json!({}),
        settings: serde_json::json!({}),
    };
    let mut w = RunWriter::create(folder, "run", &meta, WriterOpts::default()).unwrap();
    for def in core_tables() {
        w.register(def).unwrap();
    }
    let column = |name: &str, ty| Column {
        name: name.into(),
        ty,
        nullable: false,
    };
    let ping = TableDef {
        name: "demo.ping".into(),
        plugin: "demo".into(),
        version: Version { major: 1, minor: 0 },
        columns: vec![column("t", Ty::I64), column("u", Ty::U32)],
        timed: true,
    };
    let ping = w.register(ping).unwrap();
    for t in times {
        w.push(ping, vec![Value::I64(*t), Value::U32(7)]).unwrap();
    }
    w.finish(EndReason::Stop).unwrap();
    open(folder)
}

fn open(folder: &Path) -> Arc<Run> {
    let runs = Runs::new(folder.to_owned(), Duration::ZERO);
    runs.list().unwrap().remove(0)
}

fn name(table: &str) -> TableName {
    TableName::try_from(table).unwrap()
}

fn cut(time: Option<std::ops::Range<i64>>) -> Cut<'static> {
    Cut {
        time,
        keep: &|_| true,
        max_bytes: ALL,
    }
}

fn times(batches: &[RecordBatch]) -> Vec<i64> {
    let column = |b: &RecordBatch| {
        b.column_by_name("t")
            .unwrap()
            .as_primitive::<Int64Type>()
            .values()
            .to_vec()
    };
    batches.iter().flat_map(column).collect()
}

/// Puts a table of one text column into the run's folder.
fn write_untimed(folder: &Path) {
    let who: ArrayRef = Arc::new(arrow_array::StringArray::from(vec!["a"]));
    let batch = RecordBatch::try_from_iter([("who", who)]).unwrap();
    let file = std::fs::File::create(folder.join("run/demo.list.parquet")).unwrap();
    let mut w = parquet::arrow::ArrowWriter::try_new(file, batch.schema(), None).unwrap();
    w.write(&batch).unwrap();
    w.close().unwrap();
}

#[test]
fn a_time_cut_takes_its_start_but_not_its_end() {
    let folder = tempfile::tempdir().unwrap();
    let run = run(folder.path(), &[59_999, 60_000, 119_999, 120_000]);
    let rows = run.read(&name("demo.ping"), &cut(Some(60_000..120_000)));
    assert_eq!(times(&rows.unwrap()), [60_000, 119_999]);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    /// Three row groups of the writer's size, so whole groups are passed over.
    #[test]
    fn a_time_cut_is_the_table_without_the_other_rows(from in 0i64..300_000, len in 1i64..200_000) {
        static RUN: std::sync::OnceLock<(tempfile::TempDir, Arc<Run>)> = std::sync::OnceLock::new();
        let (_, run) = RUN.get_or_init(|| {
            let folder = tempfile::tempdir().unwrap();
            let run = run(folder.path(), &(0..300_000).collect::<Vec<_>>());
            (folder, run)
        });
        let rows = run.read(&name("demo.ping"), &cut(Some(from..from + len))).unwrap();
        let want: Vec<i64> = (from..(from + len).min(300_000)).collect();
        prop_assert_eq!(times(&rows), want);
    }
}

#[test]
fn columns_not_kept_are_left_out() {
    let folder = tempfile::tempdir().unwrap();
    let run = run(folder.path(), &[1, 2]);
    for time in [None, Some(0..10), Some(5..10)] {
        let cut = Cut {
            keep: &|column| column != "t",
            ..cut(time)
        };
        let rows = run.read(&name("demo.ping"), &cut).unwrap();
        let schema = rows[0].schema();
        let columns: Vec<&String> = schema.fields().iter().map(|f| f.name()).collect();
        assert_eq!(columns, ["u"]);
        assert!(schema.metadata().is_empty());
    }
}

#[test]
fn reading_stops_at_the_limit() {
    let folder = tempfile::tempdir().unwrap();
    let run = run(folder.path(), &(0..100_000).collect::<Vec<_>>());
    // 12 bytes a row.
    for (time, max_bytes, fits) in [
        (None, 4_000_000, true),
        (None, 500_000, false),
        (Some(0..10_000), 500_000, true),
        (Some(0..90_000), 500_000, false),
    ] {
        let cut = Cut {
            max_bytes,
            ..cut(time)
        };
        let rows = run.read(&name("demo.ping"), &cut);
        assert_eq!(
            !matches!(rows, Err(StoreError::TooLarge)),
            fits,
            "{max_bytes}"
        );
        assert_eq!(rows.is_ok(), fits);
    }
}

#[test]
fn what_cannot_be_read_is_an_error() {
    let folder = tempfile::tempdir().unwrap();
    run(folder.path(), &[1]);
    write_untimed(folder.path());
    let run = open(folder.path());
    let untimed = run.read(&name("demo.list"), &cut(Some(0..10)));
    assert!(matches!(untimed, Err(StoreError::NoTime)));
    assert!(run.read(&name("demo.list"), &cut(None)).is_ok());
    let none = run.read(&name("demo.none"), &cut(None));
    assert!(matches!(none, Err(StoreError::NoTable)));
    std::fs::write(folder.path().join("run/demo.ping.parquet"), "PAR1").unwrap();
    assert!(run.read(&name("demo.ping"), &cut(None)).is_err());
}
