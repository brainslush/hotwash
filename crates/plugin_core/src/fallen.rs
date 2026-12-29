//! The dead and the wrecks, as the server worked them out.

use hotwash_plugin_api::arrow_array::types::{Float32Type, Int64Type, UInt32Type};
use hotwash_plugin_api::{TableError, Tables, ThingId};

use crate::FALLEN;

/// A man who was killed or a vehicle that was destroyed. He or it stays there until the end.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fallen {
    pub(crate) t: i64,
    pub(crate) id: u32,
    pub(crate) is_vehicle: bool,
    /// The man himself, or the first man of a vehicle's last crew, or 0.
    pub(crate) man: u32,
    pub(crate) place: [f32; 3],
    pub(crate) heading: f32,
}

impl Fallen {
    pub(crate) fn thing(&self) -> ThingId {
        if self.is_vehicle {
            ThingId::Vehicle(self.id)
        } else {
            ThingId::Man(self.id)
        }
    }
}

/// All of them, in the order of time.
pub(crate) fn all(whole: &Tables) -> Result<Vec<Fallen>, TableError> {
    let mut all = Vec::new();
    for batch in whole.table(FALLEN)?.batches() {
        let t = batch.numbers::<Int64Type>("t")?;
        let id = batch.numbers::<UInt32Type>("id")?;
        let vehicle = batch.flags("vehicle")?;
        let man = batch.numbers::<UInt32Type>("man")?;
        let x = batch.numbers::<Float32Type>("x")?;
        let y = batch.numbers::<Float32Type>("y")?;
        let heading = batch.numbers::<Float32Type>("h")?;
        all.extend((0..batch.rows()).map(|i| Fallen {
            t: t.value(i),
            id: id.value(i),
            is_vehicle: vehicle.value(i),
            man: man.value(i),
            place: [x.value(i), y.value(i), 0.0],
            heading: heading.value(i),
        }));
    }
    Ok(all)
}
