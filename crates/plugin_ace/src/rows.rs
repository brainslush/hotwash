//! The rows of ACE's tables.

use std::collections::BTreeMap;

use hotwash_plugin_api::arrow_array::types::{Float32Type, Int64Type, UInt32Type};
use hotwash_plugin_api::arrow_array::{Array, PrimitiveArray, StringArray};
use hotwash_plugin_api::{Table, TableError, Tables};

/// A wound; severity and kind are ACE's words.
#[derive(Debug, Clone)]
pub(crate) struct Wound {
    pub(crate) part: String,
    pub(crate) kind: String,
    pub(crate) severity: String,
    pub(crate) shooter: Option<u32>,
    pub(crate) ammo: Option<String>,
}

/// A treatment that ended.
#[derive(Debug, Clone)]
pub(crate) struct Treat {
    pub(crate) medic: Option<u32>,
    pub(crate) what: String,
    pub(crate) item: Option<String>,
    pub(crate) part: Option<String>,
    /// False if it was broken off.
    pub(crate) is_done: bool,
}

/// How somebody died.
#[derive(Debug, Clone)]
pub(crate) struct Death {
    pub(crate) t: i64,
    /// ACE's cause; none if ACE did not say it.
    pub(crate) cause: Option<String>,
    pub(crate) by: Option<u32>,
}

/// How a man is; for tourniquets and the like a bit for each part of the body, the head's first.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Body {
    /// ACE's rate; 0 is none.
    pub(crate) bleeding: f32,
    pub(crate) is_arrested: bool,
    pub(crate) tourniquets: u32,
    pub(crate) fractures: u32,
    pub(crate) splints: u32,
    pub(crate) open: u32,
}

/// What a medic would measure.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Vitals {
    /// In litres.
    pub(crate) blood: f32,
    pub(crate) pulse: f32,
    /// The lower and the higher blood pressure.
    pub(crate) pressure: [f32; 2],
    /// Of the blood, in percent.
    pub(crate) oxygen: Option<f32>,
}

/// A row's time, its man and what it says.
pub(crate) type Rows<T> = Vec<(i64, u32, T)>;

/// A table the run may not have: one of a version of the plugin before it.
fn optional<'a>(whole: &'a Tables, name: &str) -> Result<Option<Table<'a>>, TableError> {
    match whole.table(name) {
        Err(TableError::Missing { .. }) => Ok(None),
        table => table.map(Some),
    }
}

fn number(column: &PrimitiveArray<UInt32Type>, i: usize) -> Option<u32> {
    // 0 is nobody.
    (column.is_valid(i) && column.value(i) != 0).then(|| column.value(i))
}

fn text(column: &StringArray, i: usize) -> Option<String> {
    column.is_valid(i).then(|| column.value(i).to_owned())
}

pub(crate) fn wounds(whole: &Tables) -> Result<Rows<Wound>, TableError> {
    let mut rows = Vec::new();
    for batch in whole.table("ace.wound")?.batches() {
        let t = batch.numbers::<Int64Type>("t")?;
        let man = batch.numbers::<UInt32Type>("unit")?;
        let (part, kind) = (batch.texts("part")?, batch.texts("type")?);
        let severity = batch.texts("severity")?;
        let shooter = batch.numbers::<UInt32Type>("shooter")?;
        let ammo = batch.texts("ammo")?;
        rows.extend((0..batch.rows()).map(|i| {
            let wound = Wound {
                part: part.value(i).to_owned(),
                kind: kind.value(i).to_owned(),
                severity: severity.value(i).to_owned(),
                shooter: number(shooter, i),
                ammo: text(ammo, i),
            };
            (t.value(i), man.value(i), wound)
        }));
    }
    Ok(rows)
}

/// None for a run in which treatment was not recorded.
pub(crate) fn treats(whole: &Tables) -> Result<Option<Rows<Treat>>, TableError> {
    let Some(table) = optional(whole, "ace.treat")? else {
        return Ok(None);
    };
    let mut rows = Vec::new();
    for batch in table.batches() {
        let t = batch.numbers::<Int64Type>("t")?;
        let man = batch.numbers::<UInt32Type>("unit")?;
        let medic = batch.numbers::<UInt32Type>("medic")?;
        let (what, item) = (batch.texts("what")?, batch.texts("item")?);
        let (part, done) = (batch.texts("part")?, batch.flags("done")?);
        rows.extend((0..batch.rows()).map(|i| {
            let treat = Treat {
                medic: number(medic, i),
                what: what.value(i).to_owned(),
                item: text(item, i),
                part: text(part, i),
                is_done: done.value(i),
            };
            (t.value(i), man.value(i), treat)
        }));
    }
    Ok(Some(rows))
}

/// None for a run in which they were not recorded.
pub(crate) fn bodies(whole: &Tables) -> Result<Option<Rows<Body>>, TableError> {
    let Some(table) = optional(whole, "ace.body")? else {
        return Ok(None);
    };
    let mut rows = Vec::new();
    for batch in table.batches() {
        let t = batch.numbers::<Int64Type>("t")?;
        let man = batch.numbers::<UInt32Type>("unit")?;
        let bleeding = batch.numbers::<Float32Type>("bleeding")?;
        let arrest = batch.flags("arrest")?;
        let bits = |column| batch.numbers::<UInt32Type>(column);
        let (tourniquets, fractures) = (bits("tourniquets")?, bits("fractures")?);
        let (splints, open) = (bits("splints")?, bits("open")?);
        rows.extend((0..batch.rows()).map(|i| {
            let body = Body {
                bleeding: bleeding.value(i),
                is_arrested: arrest.value(i),
                tourniquets: tourniquets.value(i),
                fractures: fractures.value(i),
                splints: splints.value(i),
                open: open.value(i),
            };
            (t.value(i), man.value(i), body)
        }));
    }
    Ok(Some(rows))
}

/// No rows for a run in which they were not recorded.
pub(crate) fn vitals(whole: &Tables) -> Result<Rows<Vitals>, TableError> {
    let Some(table) = optional(whole, "ace.vitals")? else {
        return Ok(Vec::new());
    };
    let mut rows = Vec::new();
    for batch in table.batches() {
        let t = batch.numbers::<Int64Type>("t")?;
        let man = batch.numbers::<UInt32Type>("unit")?;
        let number = |column| batch.numbers::<Float32Type>(column);
        let (blood, pulse) = (number("blood")?, number("pulse")?);
        let (low, high) = (number("low")?, number("high")?);
        let oxygen = number("spo2")?;
        rows.extend((0..batch.rows()).map(|i| {
            let vitals = Vitals {
                blood: blood.value(i),
                pulse: pulse.value(i),
                pressure: [low.value(i), high.value(i)],
                oxygen: oxygen.is_valid(i).then(|| oxygen.value(i)),
            };
            (t.value(i), man.value(i), vitals)
        }));
    }
    Ok(rows)
}

/// The death of each man. A respawned one has a new number, so each dies once: when the core says so,
/// and of what ACE says.
pub(crate) fn deaths(whole: &Tables) -> Result<BTreeMap<u32, Death>, TableError> {
    let mut said = Vec::new();
    for batch in whole.table("ace.death")?.batches() {
        let t = batch.numbers::<Int64Type>("t")?;
        let man = batch.numbers::<UInt32Type>("unit")?;
        let by = batch.numbers::<UInt32Type>("instigator")?;
        let cause = batch.texts("cause")?;
        said.extend((0..batch.rows()).map(|i| {
            let death = Death {
                t: t.value(i),
                cause: text(cause, i),
                by: number(by, i),
            };
            (man.value(i), death)
        }));
    }
    said.sort_by_key(|(_, death)| death.t);
    let mut deaths = BTreeMap::new();
    for (man, death) in said {
        deaths.entry(man).or_insert(death);
    }
    let mut killed: BTreeMap<u32, (i64, Option<u32>)> = BTreeMap::new();
    for batch in whole.table("core.kill")?.batches() {
        let t = batch.numbers::<Int64Type>("t")?;
        let man = batch.numbers::<UInt32Type>("u")?;
        let by = batch.numbers::<UInt32Type>("by")?;
        for i in 0..batch.rows() {
            let row = (t.value(i), number(by, i));
            let first = killed.entry(man.value(i)).or_insert(row);
            if row.0 < first.0 {
                *first = row;
            }
        }
    }
    for (man, (t, by)) in killed {
        let death = deaths.entry(man).or_insert(Death { t, cause: None, by });
        death.t = t;
        death.by = death.by.or(by);
    }
    Ok(deaths)
}
