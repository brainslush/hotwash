//! Works out `core.way` on the server: where everybody was at each mark, for trails that go far back.

use std::collections::BTreeMap;
use std::sync::Arc;

use hotwash_plugin_api::arrow_array::types::{Int64Type, UInt32Type};
use hotwash_plugin_api::arrow_array::{
    ArrayRef, BooleanArray, Float32Array, Int64Array, RecordBatch, UInt32Array,
};
use hotwash_plugin_api::view_core::{MissionTime, Place, SampleGap};
use hotwash_plugin_api::{DeriveError, RunRead, TableError, Tables};

use crate::samples::{self, All, Samples};
use crate::{MARK_MS, WAY};

/// Where a man or vehicle was at a mark.
pub(crate) struct Row {
    pub(crate) t: i64,
    pub(crate) id: u32,
    pub(crate) is_vehicle: bool,
    /// He sits in a vehicle that is on the map, and is where it is.
    pub(crate) rides: bool,
    pub(crate) place: Place,
    joined: bool,
}

/// The table: a row for every man and vehicle at each mark at which he or it was there and not
/// killed. The run's own sample gap is not known here; the recorder's default counts.
pub(crate) fn way(run: &dyn RunRead) -> Result<RecordBatch, DeriveError> {
    table(&rows(run)?).map_err(|e| DeriveError::failed(WAY, e))
}

/// The rows by their time and then by who.
pub(crate) fn rows(run: &dyn RunRead) -> Result<Vec<Row>, DeriveError> {
    let mut tables = Tables::default();
    for (table, columns) in [
        ("core.kill", &["t", "u"][..]),
        (
            "core.s",
            &["t", "u", "x", "y", "z", "h", "d", "veh", "vx", "vy"],
        ),
        (
            "core.vs",
            &["t", "veh", "x", "y", "z", "h", "vx", "vy", "crew"],
        ),
    ] {
        tables.insert(table.into(), run.columns(table, columns)?);
    }
    let killed = killed(&tables)?;
    let men = samples::men(&tables, SampleGap::default())?;
    let vehicles = samples::vehicles(&tables, SampleGap::default())?;
    let mut rows = Vec::new();
    for (id, samples) in &vehicles {
        for t in marks(samples, killed.get(id)) {
            rows.extend(samples.track().at(t).map(|place| Row {
                t: t.ms(),
                id: *id,
                is_vehicle: true,
                rides: false,
                place,
                joined: is_joined(samples, t),
            }));
        }
    }
    for (id, samples) in &men {
        for t in marks(samples, killed.get(id)) {
            let Some((place, newest)) = samples.at(t) else {
                continue;
            };
            let ride = ride(&vehicles, newest.vehicle, t);
            let is_whole = |killed: &i64| t.ms() < *killed;
            let ride = ride.filter(|_| killed.get(&newest.vehicle).is_none_or(is_whole));
            let before = before(t).and_then(|t| samples.at(t));
            let stayed = before.is_some_and(|(_, old)| old.vehicle == newest.vehicle);
            rows.push(Row {
                t: t.ms(),
                id: *id,
                is_vehicle: false,
                rides: ride.is_some(),
                place: ride.map_or(place, |(place, _)| place),
                joined: match ride {
                    Some((_, joined)) if stayed => joined,
                    _ => is_joined(samples, t),
                },
            });
        }
    }
    rows.sort_by_key(|row| (row.t, row.id));
    Ok(rows)
}

/// When each was killed first.
fn killed(tables: &Tables) -> Result<BTreeMap<u32, i64>, TableError> {
    let mut all = BTreeMap::new();
    for batch in tables.table("core.kill")?.batches() {
        let t = batch.numbers::<Int64Type>("t")?;
        let id = batch.numbers::<UInt32Type>("u")?;
        for i in 0..batch.rows() {
            let first = all.entry(id.value(i)).or_insert(i64::MAX);
            *first = t.value(i).min(*first);
        }
    }
    Ok(all)
}

/// The marks from the first sample of somebody to where his last one reaches, before his kill.
fn marks<T>(samples: &Samples<T>, killed: Option<&i64>) -> impl Iterator<Item = MissionTime> {
    let (first, last) = samples.span();
    let until = last + i64::from(SampleGap::default().reach_ms());
    let until = killed.map_or(until, |killed| until.min(killed - 1));
    let marks = first.div_euclid(MARK_MS)..=until.div_euclid(MARK_MS);
    marks.filter_map(|mark| MissionTime::try_from(mark * MARK_MS).ok())
}

fn before(t: MissionTime) -> Option<MissionTime> {
    MissionTime::try_from(t.ms() - MARK_MS).ok()
}

/// Whether the way from the mark before is unbroken.
fn is_joined<T>(samples: &Samples<T>, t: MissionTime) -> bool {
    let Some(before) = before(t).filter(|before| samples.track().at(*before).is_some()) else {
        return false;
    };
    samples.track().way(before, t).len() == 1
}

/// Where the vehicle is that a man sits in, and whether its way there is unbroken.
fn ride(vehicles: &All<Vec<u32>>, vehicle: u32, t: MissionTime) -> Option<(Place, bool)> {
    let samples = vehicles.get(&vehicle)?;
    Some((samples.track().at(t)?, is_joined(samples, t)))
}

fn table(rows: &[Row]) -> Result<RecordBatch, impl std::error::Error + Send + Sync + 'static> {
    let number = |of: fn(&Row) -> f32| -> ArrayRef {
        Arc::new(Float32Array::from_iter_values(rows.iter().map(of)))
    };
    let flag = |of: fn(&Row) -> bool| -> ArrayRef {
        Arc::new(BooleanArray::from_iter(
            rows.iter().map(|row| Some(of(row))),
        ))
    };
    let t = Int64Array::from_iter_values(rows.iter().map(|row| row.t));
    let id = UInt32Array::from_iter_values(rows.iter().map(|row| row.id));
    RecordBatch::try_from_iter([
        ("t", Arc::new(t) as ArrayRef),
        ("id", Arc::new(id)),
        ("vehicle", flag(|row| row.is_vehicle)),
        // Whole metres are enough from far, and make the table small.
        ("x", number(|row| row.place.x.round())),
        ("y", number(|row| row.place.y.round())),
        ("joined", flag(|row| row.joined)),
    ])
}
