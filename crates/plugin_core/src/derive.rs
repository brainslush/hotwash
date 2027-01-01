//! Works out `core.fallen` and `core.driver` on the server.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use hotwash_plugin_api::arrow_array::types::{Float32Type, Int64Type, UInt32Type};
use hotwash_plugin_api::arrow_array::{
    ArrayRef, BooleanArray, Float32Array, Int64Array, RecordBatch, UInt32Array,
};
use hotwash_plugin_api::{Batch, DeriveError, RunRead, TableError, Tables};

use crate::samples::{crew, degrees, seats};
use crate::{DRIVER, FALLEN};

/// Someone who was killed, and his newest sample until then.
struct Last {
    killed: i64,
    /// When, where and with which heading.
    sample: Option<(i64, [f32; 3])>,
    /// When a vehicle last had a crew, and the first man of it.
    man: Option<(i64, u32)>,
}

/// The table: a row for every man and vehicle that was killed and has a sample before it.
pub(crate) fn fallen(run: &dyn RunRead) -> Result<RecordBatch, DeriveError> {
    let mut tables = Tables::default();
    for (table, columns) in [
        ("core.kill", &["t", "u"][..]),
        ("core.vehicle", &["veh"]),
        ("core.s", &["t", "u", "x", "y", "h"]),
        ("core.vs", &["t", "veh", "x", "y", "h", "crew"]),
    ] {
        tables.insert(table.into(), run.columns(table, columns)?);
    }
    let mut all: BTreeMap<u32, Last> = BTreeMap::new();
    for batch in tables.table("core.kill")?.batches() {
        let t = batch.numbers::<Int64Type>("t")?;
        let id = batch.numbers::<UInt32Type>("u")?;
        for i in (0..batch.rows()).filter(|i| id.value(*i) != 0) {
            let last = all.entry(id.value(i)).or_insert(Last {
                killed: i64::MAX,
                sample: None,
                man: None,
            });
            last.killed = last.killed.min(t.value(i));
        }
    }
    let mut vehicles = BTreeSet::new();
    for batch in tables.table("core.vehicle")?.batches() {
        vehicles.extend(batch.numbers::<UInt32Type>("veh")?.values());
    }
    for batch in tables.table("core.s")?.batches() {
        newest(&mut all, batch, "u")?;
    }
    for batch in tables.table("core.vs")?.batches() {
        newest(&mut all, batch, "veh")?;
        crews(&mut all, batch)?;
    }
    table(&all, &vehicles).map_err(|e| DeriveError::failed(FALLEN, e))
}

/// The table of who drove each vehicle last: a row whenever that changes. In one that never had a driver,
/// such as a static gun, it is the first man of its last crew.
pub(crate) fn drivers(run: &dyn RunRead) -> Result<RecordBatch, DeriveError> {
    let mut tables = Tables::default();
    let read = run.columns("core.vs", &["t", "veh", "crew"])?;
    tables.insert("core.vs".into(), read);
    let mut crews = Vec::new();
    for batch in tables.table("core.vs")?.batches() {
        let t = batch.numbers::<Int64Type>("t")?;
        let vehicle = batch.numbers::<UInt32Type>("veh")?;
        let men = batch.texts("crew")?;
        crews.extend((0..batch.rows()).filter_map(|i| {
            let first = *seats(men.value(i)).first()?;
            Some((t.value(i), vehicle.value(i), first))
        }));
    }
    crews.sort_by_key(|(t, vehicle, _)| (*t, *vehicle));
    let mut last: BTreeMap<u32, (u32, bool)> = BTreeMap::new();
    crews.retain(|(_, vehicle, (man, drives))| {
        let before = last.get(vehicle).copied();
        if before.is_some_and(|(_, drove)| drove && !drives) {
            return false;
        }
        last.insert(*vehicle, (*man, *drives));
        before.is_none_or(|(old, _)| old != *man)
    });
    let t = Int64Array::from_iter_values(crews.iter().map(|row| row.0));
    let vehicle = UInt32Array::from_iter_values(crews.iter().map(|row| row.1));
    let man = UInt32Array::from_iter_values(crews.iter().map(|row| row.2 .0));
    RecordBatch::try_from_iter([
        ("t", Arc::new(t) as ArrayRef),
        ("veh", Arc::new(vehicle)),
        ("man", Arc::new(man)),
    ])
    .map_err(|e| DeriveError::failed(DRIVER, e))
}

fn newest(all: &mut BTreeMap<u32, Last>, batch: Batch<'_>, id: &str) -> Result<(), TableError> {
    let t = batch.numbers::<Int64Type>("t")?;
    let id = batch.numbers::<UInt32Type>(id)?;
    let x = batch.numbers::<Float32Type>("x")?;
    let y = batch.numbers::<Float32Type>("y")?;
    let heading = batch.numbers::<UInt32Type>("h")?;
    for i in 0..batch.rows() {
        let (t, Some(last)) = (t.value(i), all.get_mut(&id.value(i))) else {
            continue;
        };
        let place = [x.value(i), y.value(i), degrees(heading.value(i))];
        let is_newer = last.sample.is_none_or(|(old, _)| t >= old);
        if t <= last.killed && is_newer && place.iter().all(|n| n.is_finite()) {
            last.sample = Some((t, place));
        }
    }
    Ok(())
}

fn crews(all: &mut BTreeMap<u32, Last>, batch: Batch<'_>) -> Result<(), TableError> {
    let t = batch.numbers::<Int64Type>("t")?;
    let id = batch.numbers::<UInt32Type>("veh")?;
    let men = batch.texts("crew")?;
    for i in 0..batch.rows() {
        let (t, Some(last)) = (t.value(i), all.get_mut(&id.value(i))) else {
            continue;
        };
        if t <= last.killed && last.man.is_none_or(|(old, _)| t >= old) {
            if let Some(man) = crew(men.value(i)).first() {
                last.man = Some((t, *man));
            }
        }
    }
    Ok(())
}

fn table(
    all: &BTreeMap<u32, Last>,
    vehicles: &BTreeSet<u32>,
) -> Result<RecordBatch, impl std::error::Error + Send + Sync + 'static> {
    let there = |(id, last): (&u32, &Last)| Some((*id, last.killed, last.sample?.1, last.man));
    let mut rows: Vec<_> = all.iter().filter_map(there).collect();
    rows.sort_by_key(|(id, killed, ..)| (*killed, *id));
    let is_vehicle = |id: u32| vehicles.contains(&id);
    let man = |(id, _, _, man): &(u32, i64, [f32; 3], Option<(i64, u32)>)| {
        if is_vehicle(*id) {
            man.map_or(0, |(_, man)| man)
        } else {
            *id
        }
    };
    let number = |n: usize| -> ArrayRef {
        Arc::new(Float32Array::from_iter_values(rows.iter().map(|r| r.2[n])))
    };
    let t = Int64Array::from_iter_values(rows.iter().map(|r| r.1));
    let id = UInt32Array::from_iter_values(rows.iter().map(|r| r.0));
    let vehicle: BooleanArray = rows.iter().map(|r| Some(is_vehicle(r.0))).collect();
    let man = UInt32Array::from_iter_values(rows.iter().map(man));
    RecordBatch::try_from_iter([
        ("t", Arc::new(t) as ArrayRef),
        ("id", Arc::new(id)),
        ("vehicle", Arc::new(vehicle)),
        ("man", Arc::new(man)),
        ("x", number(0)),
        ("y", number(1)),
        ("h", number(2)),
    ])
}
