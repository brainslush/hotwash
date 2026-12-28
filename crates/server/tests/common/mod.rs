//! A made-up run with private values in every place they could be, and two plugins of a build.

use std::fs::File;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use hotwash_format::{core_tables, Column, TableDef, Ty, Version};
use hotwash_plugin_api::arrow_array::{ArrayRef, Int64Array, RecordBatch, StringArray};
use hotwash_plugin_api::view_core::SampleGap;
use hotwash_plugin_api::{
    DeriveError, Load, Need, Plugin, Read, RunRead, Scene, TableError, Tables,
};
use hotwash_store::Runs;
use hotwash_writer::{EndReason, RunMeta, RunWriter, Value, WriterOpts};

pub const RUN: &str = "demo_night-20261120-190312";
/// What must never leave: in every `uid`, in what this build does not know, and the name of a
/// plugin it does not have.
pub const SECRETS: [&str; 3] = ["PRIVATE", "steam", "hidden"];
/// Times of rows: the start, minute borders and the end, which is on one.
pub const TIMES: [i64; 6] = [90_000, 119_999, 120_000, 150_000, 180_000, 240_000];

const V1: Version = Version { major: 1, minor: 0 };

fn def(name: &str, columns: &[(&str, Ty)]) -> TableDef {
    let column = |(name, ty): &(&str, Ty)| Column {
        name: (*name).into(),
        ty: *ty,
        nullable: false,
    };
    TableDef {
        name: name.into(),
        plugin: name.split_once('.').unwrap().0.into(),
        version: V1,
        columns: columns.iter().map(column).collect(),
        timed: true,
    }
}

fn text(s: &str) -> Value {
    Value::Str(s.into())
}

/// Writes the run into `folder`.
pub fn write_run(folder: &Path) {
    let meta = RunMeta {
        mission: "demo_night".into(),
        world: "VR".into(),
        world_version: None,
        started_utc: "2026-11-20T19:03:12Z".into(),
        t0: 90_000,
        tags: serde_json::json!({"note": "PRIVATE"}),
        settings: serde_json::json!({"gap_s": 5, "addon": "PRIVATE"}),
    };
    let mut w = RunWriter::create(folder, RUN, &meta, WriterOpts::default()).unwrap();
    let mut ids = std::collections::HashMap::new();
    for def in core_tables() {
        let name = def.name.clone();
        ids.insert(name, w.register(def).unwrap());
    }
    let who = [("t", Ty::I64), ("uid", Ty::Str), ("name", Ty::Str)];
    let ping = w.register(def("demo.ping", &who)).unwrap();
    let thing = w.register(def("hidden.thing", &who)).unwrap();
    for t in TIMES {
        let at = Value::I64(t);
        let machine = || [Value::Null, Value::Null];
        let mut player = vec![
            at.clone(),
            text("PRIVATE"),
            text("Anna"),
            Value::U32(1),
            text("take"),
        ];
        player.extend(machine());
        w.push(ids["core.player"], player).unwrap();
        let mut client = vec![
            at.clone(),
            Value::U32(3),
            text("PRIVATE"),
            text("1.0"),
            text("on"),
        ];
        client.extend(machine());
        w.push(ids["core.client"], client).unwrap();
        w.push(ping, vec![at.clone(), text("PRIVATE"), text("Anna")])
            .unwrap();
        w.push(thing, vec![at, text("PRIVATE"), text("PRIVATE")])
            .unwrap();
    }
    w.finish(EndReason::Stop).unwrap();
    // What a newer recorder might add to core.
    let run = folder.join(RUN);
    let t: ArrayRef = Arc::new(Int64Array::from(vec![90_000]));
    let secret: ArrayRef = Arc::new(StringArray::from(vec!["PRIVATE"]));
    write_table(
        &run,
        "core.secret",
        [("t", t.clone()), ("note", secret.clone())],
    );
    write_table(&run, "core.mark", [("t", t), ("steam", secret)]);
}

pub fn write_table<const N: usize>(run: &Path, name: &str, columns: [(&str, ArrayRef); N]) {
    let batch = RecordBatch::try_from_iter(columns).unwrap();
    let file = File::create(run.join(format!("{name}.parquet"))).unwrap();
    let mut w = parquet::arrow::ArrowWriter::try_new(file, batch.schema(), None).unwrap();
    w.write(&batch).unwrap();
    w.close().unwrap();
}

pub fn runs(folder: &Path) -> Runs {
    Runs::new(folder.to_owned(), Duration::ZERO)
}

fn whole(table: &'static str, major: u16, need: Need) -> Read {
    Read {
        table,
        major,
        min_minor: 0,
        need,
        load: Load::Whole,
    }
}

/// A plugin of the build. Its name, reads and derived tables are given; `derive` answers by the
/// kind of the table.
pub struct Test {
    pub name: &'static str,
    pub reads: &'static [Read],
    pub derived: &'static [&'static str],
    pub made: Arc<AtomicU32>,
    pub folder: std::path::PathBuf,
}

/// The build's plugins: `demo`, recorded in the run; `viewer`, which only derives from core; and
/// `old`, which is off because it wants another version of core.
pub fn plugins(folder: &Path) -> (Vec<Box<dyn Plugin>>, Arc<AtomicU32>) {
    let made = Arc::new(AtomicU32::new(0));
    let test = |name, reads: Vec<Read>, derived: &'static [&'static str]| -> Box<dyn Plugin> {
        Box::new(Test {
            name,
            reads: reads.leak(),
            derived,
            made: made.clone(),
            folder: folder.to_owned(),
        })
    };
    let demo = vec![
        whole("demo.ping", 1, Need::Must),
        whole("demo.unused", 1, Need::May),
        whole("demo.torn", 1, Need::May),
    ];
    let derived = &["demo.seen", "demo.fails", "demo.panics", "demo.touches"];
    let all = vec![
        test("demo", demo, derived),
        test(
            "viewer",
            vec![whole("core.player", 1, Need::Must)],
            &["viewer.count"],
        ),
        test(
            "old",
            vec![whole("core.player", 2, Need::Must)],
            &["old.count"],
        ),
    ];
    (all, made)
}

impl Plugin for Test {
    fn name(&self) -> &'static str {
        self.name
    }

    fn reads(&self) -> &'static [Read] {
        self.reads
    }

    fn derived(&self) -> &'static [&'static str] {
        self.derived
    }

    fn scene(&self, _: &Tables, _: SampleGap) -> Result<Box<dyn Scene>, TableError> {
        unreachable!("the server draws nothing")
    }

    fn derive(&self, table: &str, run: &dyn RunRead) -> Result<RecordBatch, DeriveError> {
        self.made.fetch_add(1, Ordering::SeqCst);
        match table {
            // Tries all it could get hold of, and names a column of its own uid.
            "demo.seen" => {
                std::thread::sleep(Duration::from_millis(50));
                let mut seen = Vec::new();
                for table in ["core.player", "core.client", "core.mark", "demo.ping"] {
                    for batch in run.columns(table, &["t", "uid", "steam"])? {
                        let schema = batch.schema();
                        seen.extend(schema.fields().iter().map(|f| f.name().clone()));
                    }
                }
                for table in ["core.secret", "hidden.thing", "../x"] {
                    assert!(run.columns(table, &["t"]).is_err());
                }
                let t: ArrayRef = Arc::new(Int64Array::from(vec![90_000; seen.len()]));
                let uid: ArrayRef = Arc::new(StringArray::from(vec!["PRIVATE"; seen.len()]));
                let seen: ArrayRef = Arc::new(StringArray::from(seen));
                RecordBatch::try_from_iter([("t", t), ("uid", uid), ("seen", seen)])
                    .map_err(|e| DeriveError::failed(table, e))
            }
            "demo.panics" => panic!("PRIVATE"),
            "demo.fails" => Err(DeriveError::failed(table, "PRIVATE")),
            "demo.touches" => {
                let one: ArrayRef = Arc::new(Int64Array::from(vec![1]));
                write_table(&self.folder.join(RUN), "demo.new", [("t", one.clone())]);
                RecordBatch::try_from_iter([("one", one)])
                    .map_err(|e| DeriveError::failed(table, e))
            }
            _ => {
                let rows = run.columns("core.player", &["name"])?;
                let rows: usize = rows.iter().map(RecordBatch::num_rows).sum();
                let rows = i64::try_from(rows).map_err(|e| DeriveError::failed(table, e))?;
                let count: ArrayRef = Arc::new(Int64Array::from(vec![rows]));
                RecordBatch::try_from_iter([("count", count)])
                    .map_err(|e| DeriveError::failed(table, e))
            }
        }
    }
}
