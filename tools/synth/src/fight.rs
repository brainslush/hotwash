//! A made-up fight of four minutes: two groups, two vehicles, and one of everything the viewer has
//! to get right. `tests` of the viewer count on what is here.

use std::path::{Path, PathBuf};

use hotwash_format::{core_tables, Column, TableDef, Ty, FORMAT_VERSION};
use hotwash_writer::{EndReason, Row, RunMeta, RunWriter, TableId, Value, WriteError, WriterOpts};

const END_S: i64 = 240;

/// Rows by table and time; the writer gets them sorted.
#[derive(Default)]
struct Rows(Vec<(i64, &'static str, Row)>);

impl Rows {
    /// Adds a row; `t` in seconds goes first, the columns `src` and `arrived` are empty.
    fn add(&mut self, table: &'static str, t: f64, values: impl IntoIterator<Item = Value>) {
        #[expect(clippy::cast_possible_truncation, reason = "a few minutes")]
        let ms = (t * 1000.0).round() as i64;
        let mut row = vec![Value::I64(ms)];
        row.extend(values);
        row.extend([Value::Null, Value::Null]);
        self.0.push((ms, table, row));
    }

    fn man(&mut self, id: u32, group: u32, side: &str, name: &str, is_player: bool) {
        let role = if is_player { "Leader" } else { "Rifleman" };
        let values = [
            Value::U32(id),
            Value::U32(group),
            text(side),
            text("Made_Up_Man_F"),
            text(role),
            text(name),
            Value::Bool(is_player),
        ];
        self.add("core.unit", 0.0, values);
        let join = [Value::U32(id), Value::U32(group), text("join")];
        self.add("core.member", 0.0, join);
    }

    /// A sample of a man; `speed` is in m/s to the east.
    fn sample(&mut self, t: f64, id: u32, [x, y]: [f32; 2], heading: u32, speed: f32, veh: u32) {
        let values = [
            Value::U32(id),
            Value::F32(x),
            Value::F32(y),
            Value::F32(0.0),
            Value::U32(heading),
            Value::U32(1),
            Value::U32(0),
            Value::U32(0),
            Value::F32(0.0),
            Value::U32(veh),
            Value::F32(speed),
            Value::F32(0.0),
        ];
        self.add("core.s", t, values);
    }

    fn vehicle(&mut self, t: f64, id: u32, [x, y]: [f32; 2], heading: u32, speed: f32, crew: &str) {
        let values = [
            Value::U32(id),
            Value::F32(x),
            Value::F32(y),
            Value::F32(0.0),
            Value::U32(heading),
            Value::F32(0.0),
            Value::F32(speed),
            Value::F32(0.0),
            Value::Json(crew.into()),
        ];
        self.add("core.vs", t, values);
    }

    fn kill(&mut self, t: f64, victim: u32, by: u32) {
        let values = [victim, by, by].map(Value::U32);
        self.add("core.kill", t, values);
    }

    /// A marker row; the shape says what it is.
    fn marker(&mut self, t: f64, name: &str, op: &str, marker: &Marker) {
        let values = [
            text(name),
            text(op),
            Value::Null,
            text("global"),
            text(marker.kind),
            text(marker.colour),
            text(marker.text),
            text(marker.shape),
            Value::F32(marker.size[0]),
            Value::F32(marker.size[1]),
            Value::F32(marker.dir),
            Value::F32(marker.place[0]),
            Value::F32(marker.place[1]),
            marker
                .line
                .map_or(Value::Null, |l| Value::ListF32(l.into())),
        ];
        self.add("core.marker", t, values);
    }
}

#[derive(Clone, Copy)]
struct Marker {
    kind: &'static str,
    colour: &'static str,
    text: &'static str,
    shape: &'static str,
    size: [f32; 2],
    dir: f32,
    place: [f32; 2],
    line: Option<&'static [f32]>,
}

const ICON: Marker = Marker {
    kind: "mil_objective",
    colour: "ColorBLUFOR",
    text: "Übergabe",
    shape: "ICON",
    size: [1.0, 1.0],
    dir: 0.0,
    place: [1200.0, 1350.0],
    line: None,
};

fn text(text: &str) -> Value {
    Value::Str(text.into())
}

/// Where man 1 is: he walks east.
fn walker(t: f64) -> [f32; 2] {
    #[expect(clippy::cast_possible_truncation, reason = "metres")]
    let east = (1000.0 + 1.5 * t) as f32;
    [east, 1300.0]
}

/// Where vehicle 7 is: from 65 s on it drives east.
fn car(t: f64) -> [f32; 2] {
    #[expect(clippy::cast_possible_truncation, reason = "metres")]
    let east = (1040.0 + 3.0 * (t - 65.0).max(0.0)) as f32;
    [east, 1120.0]
}

fn roster(rows: &mut Rows) {
    for (group, side, callsign) in [(1, "west", "Alpha"), (2, "east", "Bravo")] {
        let values = [
            Value::U32(group),
            text(callsign),
            text(side),
            text(callsign),
        ];
        rows.add("core.group", 0.0, values);
    }
    rows.man(1, 1, "west", "Anna", true);
    rows.man(2, 1, "west", "Björn", true);
    rows.man(3, 1, "west", "Carl", false);
    rows.man(4, 2, "east", "Dimitri", false);
    rows.man(5, 2, "east", "Egon", false);
    rows.man(6, 2, "east", "Fjodor", false);
    for (id, side) in [(7, "east"), (8, "west")] {
        let values = [Value::U32(id), text("Made_Up_Truck_F"), text(side)];
        rows.add("core.vehicle", 0.0, values);
    }
    // A player takes over an AI man.
    let take = [text("not-an-id"), text("Dora"), Value::U32(4), text("take")];
    rows.add("core.player", 30.0, take);
}

fn moves(rows: &mut Rows) {
    for five in 0..=END_S / 5 {
        #[expect(clippy::cast_precision_loss, reason = "a few minutes")]
        let t = (five * 5) as f64;
        rows.sample(t, 1, walker(t), 90, 1.5, 0);
        rows.sample(t, 2, [1000.0, 1250.0], 90, 0.0, 0);
        rows.sample(t, 4, [1350.0, 1300.0], 270, 0.0, 0);
        if t <= 90.0 {
            rows.sample(t, 5, [1350.0, 1250.0], 270, 0.0, 0);
        }
        if t <= 120.0 {
            rows.sample(t, 6, [1350.0, 1200.0], 270, 0.0, 0);
        }
        let is_in = t >= 60.0;
        let speed = if t >= 65.0 { 3.0 } else { 0.0 };
        if t <= 150.0 {
            let veh = if is_in { 7 } else { 0 };
            let place = if is_in { car(t) } else { [1040.0, 1150.0] };
            rows.sample(t, 3, place, 90, speed, veh);
            let crew = if is_in { r#"[[3,"driver"]]"# } else { "[]" };
            rows.vehicle(t, 7, car(t), 90, speed, crew);
        }
        rows.vehicle(t, 8, [1200.0, 1400.0], 45, 0.0, "[]");
    }
}

fn fight(rows: &mut Rows) {
    let shot = |id: u32, [x, y]: [f32; 2], impact: Option<[f32; 2]>| {
        let impact = |i: usize| impact.map_or(Value::Null, |place| Value::F32(place[i]));
        [
            Value::U32(id),
            text("made_up_rifle"),
            text("made_up_round"),
            Value::F32(x),
            Value::F32(y),
            Value::F32(1.5),
            Value::F32(90.0),
            Value::F32(0.0),
            impact(0),
            impact(1),
            impact(0),
        ]
    };
    let hits = shot(1, walker(89.5), Some([1350.0, 1250.0]));
    rows.add("core.shot", 89.5, hits);
    rows.add("core.shot", 89.8, shot(4, [1350.0, 1300.0], None));
    rows.kill(90.0, 5, 1);
    let leaves = [Value::U32(5), Value::U32(2), text("leave")];
    rows.add("core.member", 90.0, leaves);
    // A captive to the game, as ACE makes unconscious men.
    rows.add("core.side", 100.0, [Value::U32(2), text("civ")]);
    for (t, id, on) in [(100.0, 2, true), (130.0, 2, false), (110.0, 6, true)] {
        rows.add("ace.uncon", t, [Value::U32(id), Value::Bool(on)]);
    }
    rows.kill(120.0, 6, 2);
    rows.kill(150.0, 7, 4);
    rows.kill(150.0, 3, 4);
}

fn markers(rows: &mut Rows) {
    let moved = Marker {
        place: [1250.0, 1350.0],
        ..ICON
    };
    rows.marker(10.0, "handover", "create", &ICON);
    rows.marker(50.0, "handover", "update", &moved);
    rows.marker(200.0, "handover", "delete", &moved);
    let empty = Marker {
        kind: "Empty",
        place: [1100.0, 1400.0],
        ..ICON
    };
    let odd = Marker {
        colour: "Made_Up_Colour",
        text: "?",
        place: [1150.0, 1080.0],
        ..ICON
    };
    let area = Marker {
        kind: "",
        text: "",
        ..ICON
    };
    let rectangle = Marker {
        colour: "ColorOPFOR",
        shape: "RECTANGLE",
        size: [60.0, 90.0],
        dir: 30.0,
        place: [1350.0, 1250.0],
        ..area
    };
    let ellipse = Marker {
        colour: "ColorBlue",
        shape: "ELLIPSE",
        size: [50.0, 80.0],
        place: [1010.0, 1270.0],
        ..area
    };
    let line = Marker {
        colour: "ColorRed",
        shape: "POLYLINE",
        line: Some(&[1000.0, 1000.0, 1200.0, 1050.0, 1400.0, 1000.0]),
        ..area
    };
    for (name, marker) in [
        ("empty", empty),
        ("odd", odd),
        ("rectangle", rectangle),
        ("ellipse", ellipse),
        ("line", line),
    ] {
        rows.marker(0.0, name, "create", &marker);
    }
}

/// A plugin's table; `columns` stand between `t` and the two columns every table ends with.
fn table(name: &str, columns: &[(&str, Ty)]) -> TableDef {
    let column = |(name, ty, nullable): (&str, Ty, bool)| Column {
        name: name.into(),
        ty,
        nullable,
    };
    let own = columns.iter().map(|(name, ty)| (*name, *ty, false));
    let all = [("t", Ty::I64, false)].into_iter().chain(own);
    let all = all.chain([("src", Ty::U32, true), ("arrived", Ty::I64, true)]);
    TableDef {
        name: name.into(),
        plugin: name.split('.').next().unwrap_or(name).into(),
        timed: true,
        version: FORMAT_VERSION,
        columns: all.map(column).collect(),
    }
}

/// Writes the finished run `fight` into a folder of runs and gives its own folder. It lies within
/// 400 m of the middle of the map `round` and has a table of a plugin `demo` that no viewer knows.
///
/// # Errors
/// [`WriteError`], also when the run is there already.
pub fn write_fight(runs: &Path) -> Result<PathBuf, WriteError> {
    let mut rows = Rows::default();
    roster(&mut rows);
    moves(&mut rows);
    fight(&mut rows);
    markers(&mut rows);
    for i in 0..250_i32 {
        let note = [text(&format!("note {i}")), text("not-an-id")];
        rows.add("demo.note", 60.0 + f64::from(i) * 0.2, note);
    }
    let meta = RunMeta {
        mission: "made_up_fight".into(),
        world: "round".into(),
        world_version: None,
        started_utc: "2026-12-01T18:00:00Z".into(),
        t0: 0,
        tags: serde_json::json!({}),
        settings: serde_json::json!({"gap_s": 5}),
    };
    let mut writer = RunWriter::create(runs, "fight", &meta, WriterOpts::default())?;
    let mut tables: Vec<(String, TableId)> = Vec::new();
    let own = [
        table("ace.uncon", &[("unit", Ty::U32), ("on", Ty::Bool)]),
        table("demo.note", &[("text", Ty::Str), ("uid", Ty::Str)]),
    ];
    for def in core_tables().into_iter().chain(own) {
        let name = def.name.clone();
        tables.push((name, writer.register(def)?));
    }
    // Stable, so rows of one time stay in the order they were added.
    rows.0.sort_by_key(|(t, ..)| *t);
    for (_, name, row) in rows.0 {
        let table = tables.iter().find(|(known, _)| known == name);
        let (_, id) = table.ok_or_else(|| WriteError::Row(format!("no table {name}")))?;
        writer.push(*id, row)?;
    }
    writer.tick(END_S * 1000)?;
    writer.finish(EndReason::Stop)
}
