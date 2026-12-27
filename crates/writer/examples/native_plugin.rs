//! A native plugin (design 5.1, `docs/plugins.md`): its own writer attached to the core's run
//! folder, writing `example.beat` rows on the run's clock.
//!
//! ```text
//! cargo run -p hotwash_writer --example native_plugin -- <run_dir>   attach to a run (run.json there)
//! cargo run -p hotwash_writer --example native_plugin                a throwaway run of its own
//! ```
//!
//! In a real plugin the extension gets `run_dir` and `t0` from `[] call hotwash_fnc_run`, attaches in
//! the CBA event `hotwash_started`, takes every `t` from the core's clock (ms of the mission's `time`) and
//! finishes in `hotwash_stopping`, before the core's stop merges the run.

use std::path::PathBuf;

use hotwash_format::{core_tables, Column, TableDef, Ty, Version};
use hotwash_writer::{EndReason, RunMeta, RunWriter, Value, WriterOpts};

const PLUGIN: &str = "example";
const VERSION: Version = Version { major: 1, minor: 0 };

fn beat_table() -> TableDef {
    let col = |name: &str, ty, nullable| Column {
        name: name.into(),
        ty,
        nullable,
    };
    TableDef {
        name: format!("{PLUGIN}.beat"),
        plugin: PLUGIN.into(),
        version: VERSION,
        columns: vec![
            col("t", Ty::I64, false),
            // an id from hotwash_fnc_id, so the rows join core.unit
            col("u", Ty::U32, false),
            col("note", Ty::Str, true),
        ],
        timed: true,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arg = std::env::args().nth(1).map(PathBuf::from);
    // Without a run folder: a core run of its own, in a temp folder, to attach to.
    let tmp = tempfile::tempdir()?;
    let (core, run_dir) = if let Some(d) = arg {
        (None, d)
    } else {
        {
            let meta = RunMeta {
                mission: "example".into(),
                world: "VR".into(),
                world_version: None,
                started_utc: "2026-11-28T00:00:00Z".into(),
                t0: 0,
                tags: serde_json::json!({}),
                settings: serde_json::json!({}),
            };
            let mut c = RunWriter::create(tmp.path(), "run", &meta, WriterOpts::default())?;
            for def in core_tables() {
                c.register(def)?;
            }
            let dir = c.dir().to_owned();
            (Some(c), dir)
        }
    };

    let mut w = RunWriter::attach(&run_dir, PLUGIN, VERSION)?;
    let beat = w.register(beat_table())?;
    for s in 0..130_i64 {
        let t = s * 1000;
        w.push(
            beat,
            vec![
                Value::I64(t),
                Value::U32(1),
                Value::Str(format!("beat {s}")),
            ],
        )?;
        w.tick(t)?;
    }
    // The plugin's parts first, then the core's stop merges them.
    w.finish(EndReason::Stop)?;
    if let Some(c) = core {
        let out = c.finish(EndReason::Stop)?;
        println!("{}", std::fs::read_to_string(out.join("run.json"))?);
        for e in std::fs::read_dir(&out)? {
            println!("{}", e?.file_name().to_string_lossy());
        }
    } else {
        println!(
            "parts written under {}",
            run_dir.join(format!("{PLUGIN}.beat")).display()
        );
    }
    Ok(())
}
