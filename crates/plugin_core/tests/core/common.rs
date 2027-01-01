//! Runs of a few rows, and what is drawn of them.

use std::sync::Arc;

use hotwash_plugin_api::arrow_array::types::Float32Type;
use hotwash_plugin_api::arrow_array::{
    ArrayRef, BooleanArray, Float32Array, Int64Array, ListArray, RecordBatch, StringArray,
    UInt32Array,
};
use hotwash_plugin_api::view_core::{MissionTime, SampleGap};
use hotwash_plugin_api::{
    DeriveError, Label, Layer, Line, Now, Plugin, Read, RunRead, Scene, Settings, State, Symbol,
    Tables, ThingId, Tone,
};
use hotwash_plugin_core::Core;
use hotwash_synth::Meeting;

/// The rows of the core tables; times are in ms.
#[derive(Default)]
pub struct Run {
    /// Number, group, side, name, player.
    pub men: Vec<(u32, u32, &'static str, &'static str, bool)>,
    /// Number, side, callsign.
    pub groups: Vec<(u32, &'static str, &'static str)>,
    /// Number, side.
    pub vehicles: Vec<(u32, &'static str)>,
    /// Time, man, group, what.
    pub members: Vec<(i64, u32, u32, &'static str)>,
    /// Time, name, man, what.
    pub players: Vec<(i64, &'static str, u32, &'static str)>,
    /// Time, man, east and north, vehicle.
    pub samples: Vec<(i64, u32, [f32; 2], u32)>,
    /// Time, vehicle, east and north, crew.
    pub vehicle_samples: Vec<(i64, u32, [f32; 2], &'static str)>,
    /// Time, victim, killer, instigator.
    pub kills: Vec<(i64, u32, u32, u32)>,
    /// Time, victim, instigator.
    pub hits: Vec<(i64, u32, u32)>,
    /// Time, shooter, muzzle, azimuth, impact.
    pub shots: Vec<Shot>,
    pub markers: Vec<Marker>,
    pub gap: SampleGap,
}

pub type Shot = (i64, u32, [f32; 2], f32, Option<[f32; 2]>);

/// A row of `core.marker`.
#[derive(Debug, Clone, Copy)]
pub struct Marker {
    pub t: i64,
    pub name: &'static str,
    pub op: &'static str,
    pub kind: &'static str,
    pub colour: &'static str,
    pub text: &'static str,
    pub shape: &'static str,
    pub size: [f32; 2],
    pub dir: f32,
    pub place: [f32; 2],
    pub line: Option<&'static [f32]>,
    pub alpha: Option<f32>,
    pub brush: Option<&'static str>,
}

fn u32s(values: impl Iterator<Item = u32>) -> ArrayRef {
    Arc::new(UInt32Array::from_iter_values(values))
}

fn i64s(values: impl Iterator<Item = i64>) -> ArrayRef {
    Arc::new(Int64Array::from_iter_values(values))
}

fn f32s(values: impl Iterator<Item = f32>) -> ArrayRef {
    Arc::new(Float32Array::from_iter_values(values))
}

fn texts(values: impl Iterator<Item = &'static str>) -> ArrayRef {
    Arc::new(StringArray::from_iter_values(values))
}

fn rows<const N: usize>(columns: [(&str, ArrayRef); N]) -> RecordBatch {
    RecordBatch::try_from_iter(columns).unwrap()
}

impl Run {
    /// Men 1, 2 and 3 of Alpha, west, and 5 of Bravo, east, each standing at (his number times
    /// 10, 0) from 0 to 200 s.
    pub fn two_groups() -> Self {
        let mut run = Self {
            groups: vec![(1, "west", "Alpha"), (2, "east", "Bravo")],
            men: vec![
                (1, 1, "west", "Anna", true),
                (2, 1, "west", "Bo", false),
                (3, 1, "west", "Carl", false),
                (5, 2, "east", "Egon", false),
            ],
            ..Self::default()
        };
        for t in (0..=200_000).step_by(10_000) {
            for (man, x) in [(1, 10.0), (2, 20.0), (3, 30.0), (5, 50.0)] {
                run.samples.push((t, man, [x, 0.0], 0));
            }
        }
        run
    }

    /// A made-up case, with a sample each 5 s until 100 s after it.
    pub fn meeting(meeting: &Meeting) -> Self {
        let mut run = Self::default();
        for man in &meeting.men {
            if run.groups.last().is_none_or(|group| group.0 != man.group) {
                run.groups.push((man.group, "west", "Squad"));
            }
            run.men.push((man.id, man.group, "west", "Gustav", false));
            for second in (0..=meeting.until_s + 100).step_by(5) {
                let t = i64::from(second) * 1000;
                run.samples.push((t, man.id, man.at(second), 0));
            }
        }
        run
    }

    fn recorded(&self, table: &str) -> RecordBatch {
        match table {
            "core.unit" => rows([
                ("t", i64s(self.men.iter().map(|_| 0))),
                ("u", u32s(self.men.iter().map(|m| m.0))),
                ("g", u32s(self.men.iter().map(|m| m.1))),
                ("side", texts(self.men.iter().map(|m| m.2))),
                ("role", texts(self.men.iter().map(|_| "Rifleman"))),
                ("name", texts(self.men.iter().map(|m| m.3))),
                (
                    "player",
                    Arc::new(BooleanArray::from_iter(self.men.iter().map(|m| Some(m.4)))),
                ),
            ]),
            "core.group" => rows([
                ("g", u32s(self.groups.iter().map(|g| g.0))),
                ("side", texts(self.groups.iter().map(|g| g.1))),
                ("callsign", texts(self.groups.iter().map(|g| g.2))),
            ]),
            "core.vehicle" => rows([
                ("veh", u32s(self.vehicles.iter().map(|v| v.0))),
                ("class", texts(self.vehicles.iter().map(|_| "Truck"))),
                ("side", texts(self.vehicles.iter().map(|v| v.1))),
            ]),
            "core.member" => rows([
                ("t", i64s(self.members.iter().map(|m| m.0))),
                ("unit", u32s(self.members.iter().map(|m| m.1))),
                ("group", u32s(self.members.iter().map(|m| m.2))),
                ("op", texts(self.members.iter().map(|m| m.3))),
            ]),
            "core.player" => rows([
                ("t", i64s(self.players.iter().map(|p| p.0))),
                ("name", texts(self.players.iter().map(|p| p.1))),
                ("unit", u32s(self.players.iter().map(|p| p.2))),
                ("op", texts(self.players.iter().map(|p| p.3))),
            ]),
            "core.s" => rows([
                ("t", i64s(self.samples.iter().map(|s| s.0))),
                ("u", u32s(self.samples.iter().map(|s| s.1))),
                ("x", f32s(self.samples.iter().map(|s| s.2[0]))),
                ("y", f32s(self.samples.iter().map(|s| s.2[1]))),
                ("z", f32s(self.samples.iter().map(|_| 0.0))),
                ("h", u32s(self.samples.iter().map(|_| 90))),
                ("d", f32s(self.samples.iter().map(|_| 0.25))),
                ("veh", u32s(self.samples.iter().map(|s| s.3))),
                ("vx", f32s(self.samples.iter().map(|_| 0.0))),
                ("vy", f32s(self.samples.iter().map(|_| 0.0))),
            ]),
            "core.vs" => {
                let all = &self.vehicle_samples;
                rows([
                    ("t", i64s(all.iter().map(|s| s.0))),
                    ("veh", u32s(all.iter().map(|s| s.1))),
                    ("x", f32s(all.iter().map(|s| s.2[0]))),
                    ("y", f32s(all.iter().map(|s| s.2[1]))),
                    ("z", f32s(all.iter().map(|_| 0.0))),
                    ("h", u32s(all.iter().map(|_| 90))),
                    ("vx", f32s(all.iter().map(|_| 0.0))),
                    ("vy", f32s(all.iter().map(|_| 0.0))),
                    ("crew", texts(all.iter().map(|s| s.3))),
                ])
            }
            "core.kill" => rows([
                ("t", i64s(self.kills.iter().map(|k| k.0))),
                ("u", u32s(self.kills.iter().map(|k| k.1))),
                ("killer", u32s(self.kills.iter().map(|k| k.2))),
                ("by", u32s(self.kills.iter().map(|k| k.3))),
            ]),
            "core.hit" => rows([
                ("t", i64s(self.hits.iter().map(|h| h.0))),
                ("u", u32s(self.hits.iter().map(|h| h.1))),
                ("by", u32s(self.hits.iter().map(|h| h.2))),
            ]),
            other => self.shown_for_a_while(other),
        }
    }

    fn shown_for_a_while(&self, table: &str) -> RecordBatch {
        match table {
            "core.shot" => {
                let all = &self.shots;
                let impact = |i: usize| -> ArrayRef {
                    let of = all.iter().map(|s| s.4.map(|place| place[i]));
                    Arc::new(of.collect::<Float32Array>())
                };
                rows([
                    ("t", i64s(all.iter().map(|s| s.0))),
                    ("u", u32s(all.iter().map(|s| s.1))),
                    ("x", f32s(all.iter().map(|s| s.2[0]))),
                    ("y", f32s(all.iter().map(|s| s.2[1]))),
                    ("az", f32s(all.iter().map(|s| s.3))),
                    ("impact_x", impact(0)),
                    ("impact_y", impact(1)),
                ])
            }
            "core.marker" => {
                let all = &self.markers;
                let line = |m: &Marker| m.line.map(|line| line.iter().copied().map(Some));
                let lines =
                    ListArray::from_iter_primitive::<Float32Type, _, _>(all.iter().map(line));
                rows([
                    ("t", i64s(all.iter().map(|m| m.t))),
                    ("name", texts(all.iter().map(|m| m.name))),
                    ("op", texts(all.iter().map(|m| m.op))),
                    ("type", texts(all.iter().map(|m| m.kind))),
                    ("color", texts(all.iter().map(|m| m.colour))),
                    ("text", texts(all.iter().map(|m| m.text))),
                    ("shape", texts(all.iter().map(|m| m.shape))),
                    ("size_x", f32s(all.iter().map(|m| m.size[0]))),
                    ("size_y", f32s(all.iter().map(|m| m.size[1]))),
                    ("dir", f32s(all.iter().map(|m| m.dir))),
                    ("x", f32s(all.iter().map(|m| m.place[0]))),
                    ("y", f32s(all.iter().map(|m| m.place[1]))),
                    (
                        "alpha",
                        Arc::new(all.iter().map(|m| m.alpha).collect::<Float32Array>()),
                    ),
                    (
                        "brush",
                        Arc::new(all.iter().map(|m| m.brush).collect::<StringArray>()),
                    ),
                    ("poly", Arc::new(lines)),
                ])
            }
            other => panic!("the plugin does not say that it reads {other}"),
        }
    }

    /// What the server makes of the run.
    pub fn fallen(&self) -> RecordBatch {
        Core.derive("core.fallen", self).unwrap()
    }

    /// All tables the plugin reads.
    pub fn tables(&self) -> Tables {
        self.tables_it(|_| true)
    }

    /// Some of the tables the plugin reads.
    pub fn tables_it(&self, reads: impl Fn(&Read) -> bool) -> Tables {
        let mut tables = Tables::default();
        for read in Core.reads().iter().filter(|read| reads(read)) {
            let batch = match read.table {
                "core.fallen" => self.fallen(),
                "core.driver" | "core.way" | "core.together" => {
                    Core.derive(read.table, self).unwrap()
                }
                recorded => self.recorded(recorded),
            };
            tables.insert(read.table.into(), vec![batch]);
        }
        tables
    }

    /// Asks the scene of the whole run.
    pub fn ask<T>(
        &self,
        ms: i64,
        metres_per_pixel: f32,
        chosen: &[(&str, &str)],
        ask: impl FnOnce(&dyn Scene, &Now<'_>) -> T,
    ) -> T {
        self.ask_picked(ms, metres_per_pixel, &[], chosen, ask)
    }

    /// Asks the scene of the whole run while something is picked.
    pub fn ask_picked<T>(
        &self,
        ms: i64,
        metres_per_pixel: f32,
        picked: &[ThingId],
        chosen: &[(&str, &str)],
        ask: impl FnOnce(&dyn Scene, &Now<'_>) -> T,
    ) -> T {
        let tables = self.tables();
        let scene = Core.scene(&tables, self.gap).unwrap();
        let settings = Settings::new(&Core.options(&tables), chosen.iter().copied());
        let t = MissionTime::try_from(ms).unwrap();
        ask(&*scene, &Now::new(t, metres_per_pixel, picked, &settings))
    }

    /// The layers from near.
    pub fn layers(&self, ms: i64, chosen: &[(&str, &str)]) -> Vec<Layer> {
        self.ask(ms, 1.0, chosen, |scene, now| scene.layers(now).unwrap())
    }

    /// What is on the map from near.
    pub fn drawn(&self, ms: i64, chosen: &[(&str, &str)]) -> Vec<Drawn> {
        drawn(&self.layers(ms, chosen))
    }

    /// The labels from near.
    pub fn labels(&self, ms: i64, chosen: &[(&str, &str)]) -> Vec<String> {
        labels(&self.layers(ms, chosen))
    }
}

impl RunRead for Run {
    fn columns(&self, table: &str, columns: &[&str]) -> Result<Vec<RecordBatch>, DeriveError> {
        let batch = self.recorded(table);
        let schema = batch.schema();
        let asked: Vec<usize> = columns
            .iter()
            .filter_map(|c| schema.index_of(c).ok())
            .collect();
        Ok(vec![batch.project(&asked).unwrap()])
    }

    fn gap(&self) -> SampleGap {
        self.gap
    }
}

/// A symbol: what, where, tone and state.
pub type Drawn = (ThingId, [f32; 2], Tone, State);

/// The symbols of all layers.
pub fn drawn(layers: &[Layer]) -> Vec<Drawn> {
    let symbols = layers.iter().flat_map(|layer| match layer {
        Layer::Symbols(all) => all.entries(),
        _ => &[],
    });
    let short = |s: &Symbol| (s.thing.unwrap(), [s.place[0], s.place[1]], s.tone, s.state);
    symbols.map(short).collect()
}

/// The lines of a layer.
pub fn lines(layers: &[Layer], id: &str) -> Vec<Line> {
    let lines = layers.iter().flat_map(|layer| match layer {
        Layer::Lines(all) if all.id() == id => all.entries(),
        _ => &[],
    });
    lines.cloned().collect()
}

/// The texts of all label layers.
pub fn labels(layers: &[Layer]) -> Vec<String> {
    let labels = layers.iter().flat_map(|layer| match layer {
        Layer::Labels(all) => all.entries(),
        _ => &[],
    });
    labels.map(|label: &Label| label.text.clone()).collect()
}
