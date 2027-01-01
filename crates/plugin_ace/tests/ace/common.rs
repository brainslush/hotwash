//! Runs of a few rows.

use std::sync::Arc;

use hotwash_plugin_api::arrow_array::{
    ArrayRef, BooleanArray, Float32Array, Int64Array, RecordBatch, StringArray, UInt32Array,
};
use hotwash_plugin_api::view_core::MissionTime;
use hotwash_plugin_api::Tables;

type Text = &'static str;

/// The rows of the tables; times are in ms.
#[derive(Default)]
pub struct Run {
    /// Time, man, on.
    pub out: Vec<(i64, u32, bool)>,
    /// Time, man, part, kind, severity, shooter, ammunition.
    pub wounds: Vec<Wound>,
    /// Time, man, instigator, cause.
    pub deaths: Vec<(i64, u32, Option<u32>, Text)>,
    /// Time, man, instigator.
    pub kills: Vec<(i64, u32, u32)>,
    /// Time, man, medic, what, item, part, done. None for a run of version 1.0.
    pub treats: Option<Vec<Treat>>,
    /// Time, man, bleeding, arrest; tourniquets, fractures, splints and open wounds. None as above.
    pub bodies: Option<Vec<Body>>,
    /// Time, man; blood, pulse, low, high, pain; oxygen. Only there with `bodies`.
    pub vitals: Vec<(i64, u32, [f32; 5], Option<f32>)>,
}

pub type Body = (i64, u32, f32, bool, [u32; 4]);

pub type Wound = (i64, u32, Text, Text, Text, Option<u32>, Option<Text>);

pub type Treat = (
    i64,
    u32,
    Option<u32>,
    Text,
    Option<Text>,
    Option<Text>,
    bool,
);

pub fn t(ms: i64) -> MissionTime {
    MissionTime::try_from(ms).unwrap()
}

fn i64s<T>(rows: &[T], of: impl Fn(&T) -> i64) -> ArrayRef {
    Arc::new(Int64Array::from_iter_values(rows.iter().map(of)))
}

fn f32s<T>(rows: &[T], of: impl Fn(&T) -> Option<f32>) -> ArrayRef {
    Arc::new(rows.iter().map(of).collect::<Float32Array>())
}

fn u32s<T>(rows: &[T], of: impl Fn(&T) -> Option<u32>) -> ArrayRef {
    Arc::new(rows.iter().map(of).collect::<UInt32Array>())
}

fn texts<T>(rows: &[T], of: impl Fn(&T) -> Option<Text>) -> ArrayRef {
    Arc::new(rows.iter().map(of).collect::<StringArray>())
}

fn flags<T>(rows: &[T], of: impl Fn(&T) -> bool) -> ArrayRef {
    Arc::new(BooleanArray::from_iter(
        rows.iter().map(|row| Some(of(row))),
    ))
}

impl Run {
    /// Anna (1) and Björn (2) are players, Carl (3) and Dimitri (4) are not. Dora plays Dimitri from 30 s on.
    pub fn tables(&self) -> Tables {
        let mut tables = Tables::default();
        let mut add = |name: &str, columns: Vec<(&str, ArrayRef)>| {
            let batch = RecordBatch::try_from_iter_with_nullable(
                columns.into_iter().map(|(name, all)| (name, all, true)),
            );
            tables.insert(name.to_owned(), vec![batch.unwrap()]);
        };
        let men = [
            (1, "Anna", true),
            (2, "Björn", true),
            (3, "Carl", false),
            (4, "Dimitri", false),
        ];
        let units = vec![
            ("u", u32s(&men, |m| Some(m.0))),
            ("name", texts(&men, |m| Some(m.1))),
            ("player", flags(&men, |m| m.2)),
        ];
        add("core.unit", units);
        let took = [()];
        let players = vec![
            ("t", i64s(&took, |()| 30_000)),
            ("unit", u32s(&took, |()| Some(4))),
            ("name", texts(&took, |()| Some("Dora"))),
            ("op", texts(&took, |()| Some("take"))),
        ];
        add("core.player", players);
        let kills = vec![
            ("t", i64s(&self.kills, |r| r.0)),
            ("u", u32s(&self.kills, |r| Some(r.1))),
            ("by", u32s(&self.kills, |r| Some(r.2))),
        ];
        add("core.kill", kills);
        let out = vec![
            ("t", i64s(&self.out, |r| r.0)),
            ("unit", u32s(&self.out, |r| Some(r.1))),
            ("on", flags(&self.out, |r| r.2)),
        ];
        add("ace.uncon", out);
        let wounds = vec![
            ("t", i64s(&self.wounds, |r| r.0)),
            ("unit", u32s(&self.wounds, |r| Some(r.1))),
            ("part", texts(&self.wounds, |r| Some(r.2))),
            ("type", texts(&self.wounds, |r| Some(r.3))),
            ("severity", texts(&self.wounds, |r| Some(r.4))),
            ("shooter", u32s(&self.wounds, |r| r.5)),
            ("ammo", texts(&self.wounds, |r| r.6)),
        ];
        add("ace.wound", wounds);
        let deaths = vec![
            ("t", i64s(&self.deaths, |r| r.0)),
            ("unit", u32s(&self.deaths, |r| Some(r.1))),
            ("instigator", u32s(&self.deaths, |r| r.2)),
            ("cause", texts(&self.deaths, |r| Some(r.3))),
        ];
        add("ace.death", deaths);
        if let Some(treats) = &self.treats {
            let treats = vec![
                ("t", i64s(treats, |r| r.0)),
                ("unit", u32s(treats, |r| Some(r.1))),
                ("medic", u32s(treats, |r| r.2)),
                ("what", texts(treats, |r| Some(r.3))),
                ("item", texts(treats, |r| r.4)),
                ("part", texts(treats, |r| r.5)),
                ("done", flags(treats, |r| r.6)),
            ];
            add("ace.treat", treats);
        }
        if let Some(bodies) = &self.bodies {
            let bits = |at: usize| u32s(bodies, move |r| Some(r.4[at]));
            let bodies = vec![
                ("t", i64s(bodies, |r| r.0)),
                ("unit", u32s(bodies, |r| Some(r.1))),
                ("bleeding", f32s(bodies, |r| Some(r.2))),
                ("arrest", flags(bodies, |r| r.3)),
                ("tourniquets", bits(0)),
                ("fractures", bits(1)),
                ("splints", bits(2)),
                ("open", bits(3)),
            ];
            add("ace.body", bodies);
            let number = |at: usize| f32s(&self.vitals, move |r| Some(r.2[at]));
            let vitals = vec![
                ("t", i64s(&self.vitals, |r| r.0)),
                ("unit", u32s(&self.vitals, |r| Some(r.1))),
                ("blood", number(0)),
                ("pulse", number(1)),
                ("low", number(2)),
                ("high", number(3)),
                ("pain", number(4)),
                ("spo2", f32s(&self.vitals, |r| r.3)),
            ];
            add("ace.vitals", vitals);
        }
        tables
    }
}
