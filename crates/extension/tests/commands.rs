//! The extension's commands end to end: `start`, `push`, `register`, `run`, `status`, `stop`,
//! through arma-rs's test harness, read back from the merged Parquet files.
#![expect(
    clippy::unwrap_used,
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::assert_is_empty,
    reason = "test helpers: a failure fails the test; short names follow the rows they build"
)]

use std::fs::File;
use std::path::{Path, PathBuf};

use arrow_array::{
    Array, Float32Array, Int64Array, ListArray, RecordBatch, StringArray, UInt32Array,
};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;

/// The code an `Err` comes back with (arma-rs's; SQF checks `_code != 0`).
const ERR: i32 = 9;

/// An argument as `callExtension` hands it over: quoted, inner quotes doubled.
fn arg(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

/// A string as SQF's `str` writes it inside an array.
fn sqf_str(s: &str) -> String {
    arg(s)
}

fn call(ext: &arma_rs::testing::Extension, cmd: &str, args: &[&str]) -> (String, i32) {
    let args = (!args.is_empty()).then(|| args.iter().map(|a| arg(a)).collect());
    ext.call(cmd, args)
}

const META: &str = r#"{"mission":"probe","world":"VR","t":"1000","settings":{"tick_s":0.25,"dev_m":1,"turn_deg":20,"gap_s":10,"dmg_step":0.05},"tags":{"site":"a"}}"#;

const WALK: &str = "amovpercmwlksraswrfldf";
const PRONE: &str = "amovppnemstpsraswrfldnon";

/// Man `u` at `x` (y 200), heading 90, moving east at `vx`.
fn state(u: u32, x: f64, anim: &str, vx: f64) -> String {
    format!(
        "[{u},[{x},200,0],90,{},\"AUTO\",0,0,[{vx},0,0]]",
        sqf_str(anim)
    )
}

/// A batch: `[t, [[t, [state, ...]], ...], [event, ...]]`, with `t` as a decimal string.
fn batch(t: i64, frames: &[(i64, Vec<String>)], events: &[String]) -> String {
    let frames: Vec<String> = frames
        .iter()
        .map(|(t, s)| format!("[\"{t}\",[{}]]", s.join(",")))
        .collect();
    format!("[\"{t}\",[{}],[{}]]", frames.join(","), events.join(","))
}

fn unit_event(t: i64, u: u32, name: &str) -> String {
    format!(
        "[\"unit\",\"{t}\",{u},1,\"WEST\",\"B_Soldier_F\",\"rifleman\",{},false]",
        sqf_str(name)
    )
}

/// Pushes man 1 walking east at 2 m/s from x 100, a frame every 250 ms from `from` to `to`
/// (inclusive), one batch a second; `f` may change a state's animation by its time.
fn walk(
    ext: &arma_rs::testing::Extension,
    from: i64,
    to: i64,
    x0: f64,
    anim: impl Fn(i64) -> &'static str,
) {
    let mut frames = Vec::new();
    let mut t = from;
    while t <= to {
        #[allow(clippy::cast_precision_loss)]
        let x = x0 + 2.0 * (t - from) as f64 / 1000.0;
        frames.push((t, vec![state(1, x, anim(t), 2.0)]));
        if frames.len() == 4 || t == to {
            let b = batch(t, &frames, &[]);
            assert_eq!(call(ext, "push", &[&b]), (String::new(), 0));
            frames.clear();
        }
        t += 250;
    }
}

fn read(path: &Path) -> Vec<RecordBatch> {
    let b = ParquetRecordBatchReaderBuilder::try_new(File::open(path).unwrap()).unwrap();
    b.build().unwrap().map(Result::unwrap).collect()
}

fn i64s(path: &Path, col: &str) -> Vec<i64> {
    read(path)
        .iter()
        .flat_map(|b| {
            let a = b.column_by_name(col).unwrap();
            let a = a.as_any().downcast_ref::<Int64Array>().unwrap();
            a.values().to_vec()
        })
        .collect()
}

fn u32s(path: &Path, col: &str) -> Vec<u32> {
    read(path)
        .iter()
        .flat_map(|b| {
            let a = b.column_by_name(col).unwrap();
            let a = a.as_any().downcast_ref::<UInt32Array>().unwrap();
            a.values().to_vec()
        })
        .collect()
}

fn strs(path: &Path, col: &str) -> Vec<String> {
    read(path)
        .iter()
        .flat_map(|b| {
            let a = b.column_by_name(col).unwrap();
            let a = a.as_any().downcast_ref::<StringArray>().unwrap();
            (0..a.len())
                .map(|i| a.value(i).to_owned())
                .collect::<Vec<_>>()
        })
        .collect()
}

fn f32s(path: &Path, col: &str) -> Vec<Option<f32>> {
    read(path)
        .iter()
        .flat_map(|b| {
            let a = b.column_by_name(col).unwrap();
            let a = a.as_any().downcast_ref::<Float32Array>().unwrap();
            (0..a.len())
                .map(|i| a.is_valid(i).then(|| a.value(i)))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn start(ext: &arma_rs::testing::Extension, runs: &Path, id: &str) -> PathBuf {
    let (out, code) = call(ext, "start", &[id, runs.to_str().unwrap(), META]);
    assert_eq!(code, 0, "{out}");
    PathBuf::from(out)
}

fn stop(ext: &arma_rs::testing::Extension) -> PathBuf {
    let (out, code) = call(ext, "stop", &["stop"]);
    assert_eq!(code, 0, "{out}");
    PathBuf::from(out)
}

#[test]
fn start_push_stop_writes_merged_tables() {
    let tmp = tempfile::tempdir().unwrap();
    let ext = hotwash::extension().testing();
    let run = start(&ext, tmp.path(), "run1");
    assert_eq!(run, tmp.path().join("run1"));
    let b = batch(1000, &[], &[unit_event(1000, 1, "Miller")]);
    assert_eq!(call(&ext, "push", &[&b]), (String::new(), 0));
    walk(&ext, 1000, 21_000, 100.0, |_| WALK);
    assert_eq!(stop(&ext), run);

    let s = run.join("core.s.parquet");
    let ts = i64s(&s, "t");
    assert_eq!(ts.first(), Some(&1000), "the first state is a sample");
    assert!(ts.windows(2).all(|w| w[1] - w[0] <= 10_000), "{ts:?}");
    assert_eq!(
        ts,
        [1000, 11_000, 21_000],
        "straight walking only at the gap"
    );
    assert_eq!(u32s(&s, "p"), [1, 1, 1], "standing");
    assert_eq!(u32s(&s, "h"), [90, 90, 90]);
    assert_eq!(strs(&run.join("core.unit.parquet"), "side"), ["west"]);
    assert_eq!(strs(&run.join("core.end.parquet"), "reason"), ["stop"]);
    assert!(!run.join("core.s").exists(), "parts merged and removed");
    let meta: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("run.json")).unwrap()).unwrap();
    assert_eq!(meta["mission"], "probe");
    assert_eq!(meta["t0"], 1000, "the mission time at the start, ms");
    assert_eq!(meta["t_base"], "time");
    assert_eq!(meta["settings"]["gap_s"], 10);
    assert_eq!(meta["tags"]["site"], "a");
}

#[test]
fn a_pose_change_samples_at_once() {
    let tmp = tempfile::tempdir().unwrap();
    let ext = hotwash::extension().testing();
    let run = start(&ext, tmp.path(), "pose");
    walk(&ext, 1000, 4000, 100.0, |t| {
        if t >= 2500 {
            PRONE
        } else {
            WALK
        }
    });
    stop(&ext);
    let s = run.join("core.s.parquet");
    assert_eq!(i64s(&s, "t"), [1000, 2500]);
    assert_eq!(u32s(&s, "p"), [1, 3]);
}

#[test]
fn start_in_an_unwritable_folder_is_an_error() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("a-file");
    std::fs::write(&file, "x").unwrap();
    let ext = hotwash::extension().testing();
    let (out, code) = call(
        &ext,
        "start",
        &["r", file.join("runs").to_str().unwrap(), META],
    );
    assert_eq!(code, ERR, "{out}");
    assert!(!out.is_empty());
    // Nothing is left half open: a good folder starts afterwards.
    let run = start(&ext, tmp.path(), "r");
    assert_eq!(stop(&ext), run);
}

#[test]
fn a_start_while_a_run_is_open_ends_that_run_abandoned() {
    // A mission left without Ended or MPEnded (#restart, #missions, a vote): the next
    // mission's start ends the old run first.
    let tmp = tempfile::tempdir().unwrap();
    let ext = hotwash::extension().testing();
    let first = start(&ext, tmp.path(), "one");
    let b = batch(1000, &[], &[unit_event(1000, 1, "Alpha")]);
    assert_eq!(call(&ext, "push", &[&b]), (String::new(), 0));
    walk(&ext, 1000, 3000, 100.0, |_| WALK);
    let second = start(&ext, tmp.path(), "two");
    assert_eq!(second, tmp.path().join("two"));
    assert_eq!(
        strs(&first.join("core.end.parquet"), "reason"),
        ["abandoned"]
    );
    assert_eq!(strs(&first.join("core.unit.parquet"), "name"), ["Alpha"]);
    assert_eq!(i64s(&first.join("core.s.parquet"), "t"), [1000]);
    assert!(!first.join("core.s").exists(), "merged");
    let (run, code) = call(&ext, "run", &[]);
    assert_eq!(code, 0);
    let run: serde_json::Value = serde_json::from_str(&run).unwrap();
    assert_eq!(run["run"], "two");
    assert_eq!(run["t0"], 1000);
    assert_eq!(stop(&ext), second);
    assert_eq!(strs(&second.join("core.end.parquet"), "reason"), ["stop"]);
    // Nothing recording: stop says so with an empty path.
    assert_eq!(call(&ext, "stop", &[""]), (String::new(), 0));
}

#[test]
fn stop_then_start_resets_state() {
    let tmp = tempfile::tempdir().unwrap();
    let ext = hotwash::extension().testing();
    let a = start(&ext, tmp.path(), "a");
    let b = batch(1000, &[], &[unit_event(1000, 1, "Alpha")]);
    assert_eq!(call(&ext, "push", &[&b]), (String::new(), 0));
    walk(&ext, 1000, 3000, 100.0, |_| WALK);
    stop(&ext);

    // The second mission's ids start at 1 again; man 1 goes on where the first one's man 1
    // was (on his extrapolation), so a kept capture state would not sample him.
    let second = start(&ext, tmp.path(), "b");
    let b = batch(3250, &[], &[unit_event(3250, 1, "Bravo")]);
    assert_eq!(call(&ext, "push", &[&b]), (String::new(), 0));
    walk(&ext, 3250, 5000, 104.5, |_| WALK);
    stop(&ext);

    assert_eq!(i64s(&a.join("core.s.parquet"), "t"), [1000]);
    assert_eq!(i64s(&second.join("core.s.parquet"), "t"), [3250]);
    assert_eq!(strs(&second.join("core.unit.parquet"), "name"), ["Bravo"]);
    assert_eq!(u32s(&second.join("core.unit.parquet"), "u"), [1]);
    assert_eq!(strs(&a.join("core.unit.parquet"), "name"), ["Alpha"]);
}

#[test]
fn a_shot_comes_late_with_its_impact_or_without() {
    // The addon sends a shot once its projectile hit, exploded or was deleted (or at the stop,
    // without an impact): after the part of its own time closed.
    let tmp = tempfile::tempdir().unwrap();
    let ext = hotwash::extension().testing();
    let run = start(&ext, tmp.path(), "shots");
    let b = batch(1000, &[], &[unit_event(1000, 1, "Miller")]);
    assert_eq!(call(&ext, "push", &[&b]), (String::new(), 0));
    walk(&ext, 1000, 75_000, 100.0, |_| WALK);
    let hit =
        r#"["shot","2000",1,"arifle_MX_F","B_65x39_Caseless",100.5,200,5.25,90,0.5,350.25,200,4]"#;
    let open = r#"["shot","3000",1,"arifle_MX_F","B_65x39_Caseless",102.5,200,5.25,90,0.5]"#;
    let b = batch(75_000, &[], &[open.into(), hit.into()]);
    assert_eq!(call(&ext, "push", &[&b]), (String::new(), 0));
    stop(&ext);
    let shot = run.join("core.shot.parquet");
    assert_eq!(i64s(&shot, "t"), [2000, 3000], "merged in time order");
    assert_eq!(f32s(&shot, "impact_x"), [Some(350.25), None]);
    assert_eq!(f32s(&shot, "impact_z"), [Some(4.0), None]);
    let status: serde_json::Value = serde_json::from_str(&call(&ext, "status", &[]).0).unwrap();
    assert_eq!(status["recording"], false);
}

#[test]
fn text_survives_the_push() {
    let tmp = tempfile::tempdir().unwrap();
    let ext = hotwash::extension().testing();
    let run = start(&ext, tmp.path(), "text");
    let name = "Ä \"x\", y\nz";
    let b = batch(1000, &[], &[unit_event(1000, 1, name)]);
    assert_eq!(call(&ext, "push", &[&b]), (String::new(), 0));
    stop(&ext);
    assert_eq!(strs(&run.join("core.unit.parquet"), "name"), [name]);
}

fn u32_opts(path: &Path, col: &str) -> Vec<Option<u32>> {
    read(path)
        .iter()
        .flat_map(|b| {
            let a = b.column_by_name(col).unwrap();
            let a = a.as_any().downcast_ref::<UInt32Array>().unwrap();
            (0..a.len())
                .map(|i| a.is_valid(i).then(|| a.value(i)))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn lists(path: &Path, col: &str) -> Vec<Option<Vec<f32>>> {
    read(path)
        .iter()
        .flat_map(|b| {
            let a = b.column_by_name(col).unwrap();
            let a = a.as_any().downcast_ref::<ListArray>().unwrap();
            (0..a.len())
                .map(|i| {
                    a.is_valid(i).then(|| {
                        let v = a.value(i);
                        let v = v.as_any().downcast_ref::<Float32Array>().unwrap();
                        v.values().to_vec()
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn markers_players_members_and_the_polls_take_rows() {
    // The rows the addon's task 9 handlers and polls push, as SQF's `str` writes them: the marker
    // owner `any` (nil) when unknown, poly left out unless a polyline.
    let tmp = tempfile::tempdir().unwrap();
    let ext = hotwash::extension().testing();
    let run = start(&ext, tmp.path(), "core9");
    let text = "a,\"b\"\n\u{e4}";
    let t = sqf_str(text);
    let events = [
        format!(r#"["marker","2000","m1","create",any,"script","mil_dot","ColorRed",{t},"ICON",1,1,0,1200,1200]"#),
        format!(r#"["marker","3000","m1","update",any,"script","mil_dot","ColorRed",{t},"ICON",1,1,0,1300,1300]"#),
        format!(r#"["marker","4000","m1","delete",7,"side","mil_dot","ColorRed",{t},"ICON",1,1,45,1300,1300]"#),
        r#"["marker","2500","p1","create",any,"script","","ColorBlack","","POLYLINE",1,1,0,0,0,[10,20,30.5,40]]"#.into(),
        r#"["player","2000","76561190000000001","Tester",3,"take"]"#.into(),
        r#"["player","3000","76561190000000001","Tester",3,"leave"]"#.into(),
        r#"["member","2000",3,2,"join"]"#.into(),
        r#"["member","2000",3,1,"leave"]"#.into(),
        r#"["member","2600",4,2,"leader"]"#.into(),
        r#"["server","10000",48.5,30.25,24,6,1.75]"#.into(),
        r#"["env","1000",0.3,0,0.1,1.5,-2,1,12.5]"#.into(),
        r#"["side","2000",3,"CIV"]"#.into(),
        r#"["respawn","2000",9]"#.into(),
        r#"["respawn","2100",10,3]"#.into(),
    ];
    let b = batch(4000, &[], &events);
    assert_eq!(call(&ext, "push", &[&b]), (String::new(), 0));
    stop(&ext);

    let m = run.join("core.marker.parquet");
    assert_eq!(strs(&m, "name"), ["m1", "p1", "m1", "m1"]);
    assert_eq!(strs(&m, "op"), ["create", "create", "update", "delete"]);
    assert_eq!(strs(&m, "text"), [text, "", text, text], "text unchanged");
    assert_eq!(u32_opts(&m, "owner"), [None, None, None, Some(7)]);
    assert_eq!(
        lists(&m, "poly"),
        [None, Some(vec![10.0, 20.0, 30.5, 40.0]), None, None]
    );
    assert_eq!(
        f32s(&m, "x"),
        [Some(1200.0), Some(0.0), Some(1300.0), Some(1300.0)]
    );

    let p = run.join("core.player.parquet");
    assert_eq!(strs(&p, "op"), ["take", "leave"]);
    assert_eq!(strs(&p, "uid"), ["76561190000000001"; 2]);
    assert_eq!(u32s(&p, "unit"), [3, 3]);
    let g = run.join("core.member.parquet");
    assert_eq!(strs(&g, "op"), ["join", "leave", "leader"]);
    assert_eq!(u32s(&g, "group"), [2, 1, 2]);
    assert_eq!(
        f32s(&run.join("core.server.parquet"), "rec_ms"),
        [Some(1.75)]
    );
    assert_eq!(f32s(&run.join("core.env.parquet"), "wind_y"), [Some(-2.0)]);
    assert_eq!(strs(&run.join("core.side.parquet"), "side"), ["civ"]);
    let r = run.join("core.respawn.parquet");
    assert_eq!(u32s(&r, "unit"), [9, 10]);
    assert_eq!(u32_opts(&r, "old_unit"), [None, Some(3)]);
}

#[test]
fn plugin_tables_register_and_take_rows() {
    let tmp = tempfile::tempdir().unwrap();
    let ext = hotwash::extension().testing();
    let run = start(&ext, tmp.path(), "plug");
    let def = r#"{"name":"ace.uncon","version":"1.0","columns":[{"name":"t","type":"I64","nullable":false},{"name":"unit","type":"U32","nullable":false},{"name":"on","type":"Bool","nullable":false},{"name":"note","type":"Str","nullable":true}]}"#;
    let (id, code) = call(&ext, "register", &[def]);
    assert_eq!(code, 0, "{id}");
    let b = batch(
        2000,
        &[],
        &[
            format!("[{id},[\"2000\",3,true,\"down\"]]"),
            // a plugin's object (str writes it bare): this record alone is dropped
            format!("[{id},[\"2100\",3,true,B Alpha 1-1:1]]"),
            format!("[{id},[\"2500\",3,false]]"),
        ],
    );
    assert_eq!(call(&ext, "push", &[&b]), (String::new(), 0));
    // The writer thread reads the batch: wait for its rows.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let st = loop {
        let (st, _) = call(&ext, "status", &[]);
        let st: serde_json::Value = serde_json::from_str(&st).unwrap();
        if st["rows"] == 2 || std::time::Instant::now() > deadline {
            break st;
        }
        std::thread::yield_now();
    };
    assert_eq!((&st["rows"], &st["bad"]), (&2.into(), &1.into()), "{st}");
    // Its rows are in: registering it again is refused; core tables never.
    assert_eq!(call(&ext, "register", &[def]).1, ERR);
    let core = def.replace("ace.uncon", "core.uncon");
    assert_eq!(call(&ext, "register", &[&core]).1, ERR);
    assert_eq!(call(&ext, "register", &["not json"]).1, ERR);
    stop(&ext);
    let p = run.join("ace.uncon.parquet");
    assert_eq!(i64s(&p, "t"), [2000, 2500]);
    assert_eq!(u32s(&p, "unit"), [3, 3]);
}

#[test]
fn status_reports_the_run() {
    let tmp = tempfile::tempdir().unwrap();
    let ext = hotwash::extension().testing();
    let (idle, code) = call(&ext, "status", &[]);
    assert_eq!(code, 0);
    let idle: serde_json::Value = serde_json::from_str(&idle).unwrap();
    assert_eq!(idle["recording"], false);
    start(&ext, tmp.path(), "st");
    assert_eq!(call(&ext, "push", &["[1,[],[[\"teleport\",1]]]"]).1, 0);
    let (st, code) = call(&ext, "status", &[]);
    assert_eq!(code, 0);
    let st: serde_json::Value = serde_json::from_str(&st).unwrap();
    assert_eq!(st["recording"], true);
    assert_eq!(st["run"], "st");
    stop(&ext);
}

#[test]
fn start_recovers_a_crashed_run_first() {
    use hotwash_writer::{RunWriter, Value, WriterOpts};
    let tmp = tempfile::tempdir().unwrap();
    // A run with a closed part and no end, as a crash leaves it: the process is gone, so
    // the OS has dropped its run.lock.
    let mut w =
        RunWriter::create(tmp.path(), "crashed", &run_meta(), WriterOpts::default()).unwrap();
    let mut ids = std::collections::HashMap::new();
    for def in hotwash_format::core_tables() {
        ids.insert(def.name.clone(), w.register(def).unwrap());
    }
    let mut row = vec![Value::I64(5_000), Value::U32(1), Value::U32(1)];
    row.extend([Value::Str("west".into()), Value::Str("B".into())]);
    row.extend([Value::Str("r".into()), Value::Str("Miller".into())]);
    row.extend([Value::Bool(false), Value::Null, Value::Null]);
    w.push(ids["core.unit"], row).unwrap();
    w.tick(80_000).unwrap();
    let crashed = tmp.path().join("crashed");
    assert!(crashed.join("core.unit/part-0001.parquet").exists());
    drop(w);
    let ext = hotwash::extension().testing();
    let run = start(&ext, tmp.path(), "next");
    assert_eq!(strs(&crashed.join("core.end.parquet"), "reason"), ["crash"]);
    assert_eq!(strs(&crashed.join("core.unit.parquet"), "name"), ["Miller"]);
    assert_eq!(stop(&ext), run);
}

#[test]
fn start_leaves_another_instances_live_run_alone() {
    let tmp = tempfile::tempdir().unwrap();
    // Server A records into the shared runs folder and has closed a part.
    let a = hotwash::extension().testing();
    start(&a, tmp.path(), "a-live");
    walk(&a, 1000, 75_000, 100.0, |_| WALK);
    let live = tmp.path().join("a-live");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !live.join("core.s/part-0001.parquet").exists() {
        assert!(std::time::Instant::now() < deadline, "part 1 never written");
        std::thread::yield_now();
    }
    // Server B starts its own run in the same folder: A's run is live, not a crash's.
    let b = hotwash::extension().testing();
    let run_b = start(&b, tmp.path(), "b");
    assert!(
        live.join("core.s/part-0001.parquet").exists(),
        "A's part left alone"
    );
    assert!(!live.join("core.end.parquet").exists(), "A's run not ended");
    assert_eq!(stop(&b), run_b);
    // A goes on and ends its run itself.
    walk(&a, 75_250, 80_000, 248.5, |_| WALK);
    assert_eq!(stop(&a), live);
    assert_eq!(strs(&live.join("core.end.parquet"), "reason"), ["stop"]);
    assert_eq!(i64s(&live.join("core.s.parquet"), "t").first(), Some(&1000));
}

#[test]
fn a_bad_run_id_or_meta_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let ext = hotwash::extension().testing();
    let dir = tmp.path().to_str().unwrap();
    assert_eq!(call(&ext, "start", &["../x", dir, META]).1, ERR);
    assert_eq!(call(&ext, "start", &["x", dir, "{"]).1, ERR);
    assert_eq!(call(&ext, "push", &["[1,[],[]]"]).1, ERR, "not recording");
    assert_eq!(call(&ext, "stop", &["sideways"]).1, ERR);
}

#[test]
fn start_leaves_unrelated_folders_untouched() {
    let tmp = tempfile::tempdir().unwrap();
    let notes = tmp.path().join("my-notes");
    std::fs::create_dir_all(notes.join("photos")).unwrap();
    std::fs::write(notes.join("photos/keep.txt"), "x").unwrap();
    std::fs::write(notes.join("photos/x.tmp"), "x").unwrap();
    std::fs::write(notes.join("scratch.tmp"), "x").unwrap();
    // Parts but no run.json: not a run either.
    let fake = tmp.path().join("fake");
    std::fs::create_dir_all(fake.join("t.x")).unwrap();
    std::fs::write(fake.join("t.x/part-0001.parquet"), "not parquet").unwrap();
    let ext = hotwash::extension().testing();
    let run = start(&ext, tmp.path(), "r");
    assert_eq!(stop(&ext), run);
    for kept in [
        "my-notes/photos/keep.txt",
        "my-notes/photos/x.tmp",
        "my-notes/scratch.tmp",
        "fake/t.x/part-0001.parquet",
    ] {
        assert!(tmp.path().join(kept).exists(), "{kept} removed");
    }
    assert!(!notes.join("core.end.parquet").exists());
    assert!(!fake.join("core.end.parquet").exists());
}

fn run_meta() -> hotwash_writer::RunMeta {
    hotwash_writer::RunMeta {
        mission: "m".into(),
        world: "VR".into(),
        started_utc: "2026-11-26T12:00:00Z".into(),
        t0: 0,
        tags: serde_json::json!({}),
        settings: serde_json::json!({}),
    }
}

#[test]
fn a_partial_finish_is_merged_at_the_next_start() {
    use hotwash_writer::{EndReason, RunWriter, Value, WriterOpts};
    let tmp = tempfile::tempdir().unwrap();
    let meta = run_meta();
    let plugin = hotwash_format::TableDef {
        name: "ace.uncon".into(),
        plugin: "ace".into(),
        version: hotwash_format::Version { major: 1, minor: 0 },
        columns: vec![hotwash_format::Column {
            name: "t".into(),
            ty: hotwash_format::Ty::I64,
            nullable: false,
        }],
        timed: true,
    };
    // Run p: the plugin's part written, then the process is lost.
    let mut w = RunWriter::create(tmp.path(), "p", &meta, WriterOpts::default()).unwrap();
    for def in hotwash_format::core_tables() {
        w.register(def).unwrap();
    }
    let id = w.register(plugin).unwrap();
    w.push(id, vec![Value::I64(5_000)]).unwrap();
    w.tick(80_000).unwrap();
    drop(w);
    // Its core.end merged already (a finish that stopped before the plugin's merge).
    let mut q = RunWriter::create(tmp.path(), "q", &meta, WriterOpts::default()).unwrap();
    for def in hotwash_format::core_tables() {
        q.register(def).unwrap();
    }
    let q = q.finish(EndReason::Stop).unwrap();
    let p = tmp.path().join("p");
    std::fs::copy(q.join("core.end.parquet"), p.join("core.end.parquet")).unwrap();
    assert!(p.join("ace.uncon/part-0001.parquet").exists());

    let ext = hotwash::extension().testing();
    let run = start(&ext, tmp.path(), "next");
    assert_eq!(i64s(&p.join("ace.uncon.parquet"), "t"), [5_000]);
    assert!(!p.join("ace.uncon").exists());
    assert_eq!(
        strs(&p.join("core.end.parquet"), "reason"),
        ["stop"],
        "no second end"
    );
    assert_eq!(stop(&ext), run);
}
