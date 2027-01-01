//! Who drove each vehicle last.

use std::collections::BTreeMap;

use hotwash_plugin_api::arrow_array::types::{Int64Type, UInt32Type};
use hotwash_plugin_api::{TableError, Tables};

use crate::roster::{at, Since};
use crate::DRIVER;

/// The last drivers of all vehicles that were ever used.
#[derive(Debug)]
pub(crate) struct Drivers(BTreeMap<u32, Since<u32>>);

impl Drivers {
    pub(crate) fn of(tables: &Tables) -> Result<Self, TableError> {
        let mut all: BTreeMap<u32, Since<u32>> = BTreeMap::new();
        for batch in tables.table(DRIVER)?.batches() {
            let t = batch.numbers::<Int64Type>("t")?;
            let vehicle = batch.numbers::<UInt32Type>("veh")?;
            let man = batch.numbers::<UInt32Type>("man")?;
            for i in 0..batch.rows() {
                let of = all.entry(vehicle.value(i)).or_default();
                of.push((t.value(i), man.value(i)));
            }
        }
        for of in all.values_mut() {
            of.sort_by_key(|(t, _)| *t);
        }
        Ok(Self(all))
    }

    /// Who drove a vehicle last, at a time.
    pub(crate) fn last(&self, vehicle: u32, t: i64) -> Option<u32> {
        at(self.0.get(&vehicle)?, t).copied()
    }
}
