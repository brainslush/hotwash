//! A made-up fight of four minutes: three groups, three vehicles, and one of everything the viewer has
//! to get right. `tests` of the viewer count on what is here.

use std::path::{Path, PathBuf};

use hotwash_format::{Column, TableDef, Ty, FORMAT_VERSION};
use hotwash_writer::{RunMeta, Value, WriteError};

use crate::ace::ace_tables;
use crate::rows::{text, Rows};

const END_S: i64 = 240;

impl Rows {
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

    fn hit(&mut self, t: f64, victim: u32, by: u32) {
        let (victim, by) = (Value::U32(victim), Value::U32(by));
        self.add(
            "core.hit",
            t,
            [victim, by, Value::F32(0.5), Value::F32(0.5)],
        );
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
            Value::F32(marker.alpha),
            text(marker.brush),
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
    alpha: f32,
    brush: &'static str,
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
    alpha: 1.0,
    brush: "Solid",
    line: None,
};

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

/// The men of Charlie, who are away from the others. Two of them go round from 60 s on.
const SQUAD: std::ops::RangeInclusive<u32> = 11..=16;
const FLANKERS: u32 = 15;

/// Where a man of Charlie is, his heading and his speed to the east: they run east, and those who go
/// round run north.
fn squad(id: u32, t: f64) -> ([f32; 2], u32, f32) {
    let is_round = id >= FLANKERS && t >= 60.0;
    let east = if is_round { 60.0 } else { t };
    #[expect(clippy::cast_possible_truncation, reason = "metres")]
    let (east, north) = ((600.0 + 3.0 * east) as f32, (3.0 * (t - 60.0)) as f32);
    let beside = [11, 12, 13, 14, 15, 16].iter().position(|one| *one == id);
    let beside = f32::from(u8::try_from(beside.unwrap_or(0)).unwrap_or(0)) * 6.0;
    if is_round {
        ([east + beside, 780.0 + north], 0, 0.0)
    } else {
        ([east, 780.0 + beside], 90, 3.0)
    }
}

fn roster(rows: &mut Rows) {
    for (group, side, callsign) in [
        (1, "west", "Alpha"),
        (2, "east", "Bravo"),
        (3, "west", "Charlie"),
    ] {
        rows.group(group, side, callsign);
    }
    rows.man(1, 1, "west", "Anna", true);
    rows.man(2, 1, "west", "Björn", true);
    rows.man(3, 1, "west", "Carl", false);
    rows.man(4, 2, "east", "Dimitri", false);
    rows.man(5, 2, "east", "Egon", false);
    rows.man(6, 2, "east", "Fjodor", false);
    for (id, side) in [(7, "civ"), (8, "west"), (9, "unknown")] {
        let values = [Value::U32(id), text("Made_Up_Truck_F"), text(side)];
        rows.add("core.vehicle", 0.0, values);
    }
    for id in SQUAD {
        rows.man(id, 3, "west", "Gustav", false);
    }
    // A player takes over an AI man.
    let take = [text("not-an-id"), text("Dora"), Value::U32(4), text("take")];
    rows.add("core.player", 30.0, take);
}

fn moves(rows: &mut Rows) {
    for five in 0..=END_S / 5 {
        #[expect(clippy::cast_precision_loss, reason = "a few minutes")]
        let t = (five * 5) as f64;
        rows.sample(t, 1, walker(t), 90, [1.5, 0.0], 0);
        // He gets out of his truck right at the start. Nobody ever uses the third one.
        let parked = [1200.0, 1400.0];
        let (place, veh, crew) = if t < 5.0 {
            (parked, 8, r#"[[2,"driver"]]"#)
        } else {
            ([1000.0, 1250.0], 0, "[]")
        };
        rows.sample(t, 2, place, 90, [0.0, 0.0], veh);
        rows.vehicle(t, 8, parked, 45, 0.0, crew);
        rows.vehicle(t, 9, [1250.0, 1180.0], 90, 0.0, "[]");
        for id in SQUAD {
            let (place, heading, speed) = squad(id, t);
            rows.sample(t, id, place, heading, [speed, 0.0], 0);
        }
        rows.sample(t, 4, [1350.0, 1300.0], 270, [0.0, 0.0], 0);
        if t <= 90.0 {
            rows.sample(t, 5, [1350.0, 1250.0], 270, [0.0, 0.0], 0);
        }
        if t <= 120.0 {
            rows.sample(t, 6, [1350.0, 1200.0], 270, [0.0, 0.0], 0);
        }
        let is_in = t >= 60.0;
        let speed = if t >= 65.0 { 3.0 } else { 0.0 };
        if t <= 150.0 {
            let veh = if is_in { 7 } else { 0 };
            let place = if is_in { car(t) } else { [1040.0, 1150.0] };
            rows.sample(t, 3, place, 90, [speed, 0.0], veh);
            let crew = if is_in { r#"[[3,"driver"]]"# } else { "[]" };
            rows.vehicle(t, 7, car(t), 90, speed, crew);
        }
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
    for (t, victim, by) in [(89.6, 5, 1), (148.0, 3, 4), (149.5, 3, 4)] {
        rows.hit(t, victim, by);
    }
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

/// Dora shoots Björn, whom Anna treats. Nobody treats Fjodor.
fn medical(rows: &mut Rows) {
    let wounds = [
        (99.0, 2, "leftleg", "VelocityWound", "large", 4),
        (99.4, 2, "leftleg", "Contusion", "minor", 4),
        (109.0, 6, "body", "VelocityWound", "large", 2),
    ];
    for (t, man, part, kind, severity, by) in wounds {
        let [part, kind, severity] = [part, kind, severity].map(text);
        let (man, by) = (Value::U32(man), Value::U32(by));
        let values = [man, part, kind, severity, by, text("B_556x45_Ball")];
        rows.add("ace.wound", t, values);
    }
    let death = text("CardiacArrest:Bleedout");
    rows.add("ace.death", 120.1, [Value::U32(6), Value::U32(2), death]);
    for (t, what, item, part, is_done) in [
        (108.0, "tourniquet", None, "leftleg", true),
        (114.0, "medicine", Some("ACE_morphine"), "rightarm", true),
        (118.0, "bandage", None, "leftleg", true),
        (122.0, "bandage", None, "leftleg", true),
        (125.0, "bandage", None, "body", false),
    ] {
        let item = item.map_or(Value::Null, text);
        let (man, medic, is_done) = (Value::U32(2), Value::U32(1), Value::Bool(is_done));
        let values = [man, medic, text(what), item, text(part), is_done];
        rows.add("ace.treat", t, values);
    }
    // Tourniquets and open wounds: a bit for each part of the body, 16 is the left leg.
    for (t, man, bleeding, is_arrested, tourniquets, open) in [
        (99.0, 2, 0.3, false, 0, 16),
        (108.0, 2, 0.0, false, 16, 16),
        (122.0, 2, 0.0, false, 16, 0),
        (109.0, 6, 0.6, false, 0, 2),
        (112.0, 6, 0.6, true, 0, 2),
    ] {
        let [none, tourniquets, open] = [0, tourniquets, open].map(Value::U32);
        let (man, bleeding) = (Value::U32(man), Value::F32(bleeding));
        let is_arrested = Value::Bool(is_arrested);
        let values = [
            man,
            bleeding,
            is_arrested,
            tourniquets,
            none.clone(),
            none,
            open,
        ];
        rows.add("ace.body", t, values);
    }
    for (t, numbers) in [
        (104.0, [4.6, 131.0, 55.0, 88.0, 0.8]),
        (124.0, [4.1, 118.0, 60.0, 95.0, 0.1]),
    ] {
        let numbers = numbers.map(Value::F32);
        let values = [Value::U32(2)].into_iter().chain(numbers);
        rows.add("ace.vitals", t, values.chain([Value::Null]));
    }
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
        brush: "Border",
        ..area
    };
    let ellipse = Marker {
        colour: "ColorBlue",
        shape: "ELLIPSE",
        size: [50.0, 80.0],
        place: [1010.0, 1270.0],
        alpha: 0.5,
        brush: "SolidBorder",
        ..area
    };
    let hatched = Marker {
        colour: "ColorGreen",
        shape: "ELLIPSE",
        size: [40.0, 40.0],
        place: [1100.0, 1180.0],
        brush: "FDiagonal",
        ..area
    };
    // The mission hides where it puts men; nobody sees it.
    let hidden = Marker {
        colour: "ColorOrange",
        shape: "RECTANGLE",
        size: [300.0, 300.0],
        place: [1200.0, 1200.0],
        alpha: 0.0,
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
        ("hatched", hatched),
        ("hidden", hidden),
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
    medical(&mut rows);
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
    let demo = table("demo.note", &[("text", Ty::Str), ("uid", Ty::Str)]);
    let own = ace_tables().into_iter().chain([demo]);
    rows.write(runs, "fight", &meta, own, END_S)
}
