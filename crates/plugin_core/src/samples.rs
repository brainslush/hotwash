//! Where men and vehicles are between their samples, and what the newest sample says.

use std::collections::BTreeMap;

use hotwash_plugin_api::arrow_array::types::{Float32Type, Int64Type, UInt32Type};
use hotwash_plugin_api::view_core::{MissionTime, Place, Sample, SampleGap, Track};
use hotwash_plugin_api::{Batch, TableError, Tables};

/// The samples of one man or vehicle; `T` is what they say besides the place.
#[derive(Debug)]
pub(crate) struct Samples<T> {
    track: Track,
    newest: Vec<(i64, T)>,
}

impl<T> Samples<T> {
    /// The place, and what the newest sample before it says.
    pub(crate) fn at(&self, t: MissionTime) -> Option<(Place, &T)> {
        let place = self.track.at(t)?;
        let next = self.newest.partition_point(|(at, _)| *at <= t.ms());
        let (_, newest) = self.newest.get(next.checked_sub(1)?)?;
        Some((place, newest))
    }

    /// When the first and the last sample are, in ms.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn span(&self) -> (i64, i64) {
        let at = |sample: Option<&(i64, T)>| sample.map_or(0, |(t, _)| *t);
        (at(self.newest.first()), at(self.newest.last()))
    }

    /// The places alone.
    pub(crate) fn track(&self) -> &Track {
        &self.track
    }
}

/// What a man's sample says.
#[derive(Debug, Clone, Copy)]
pub(crate) struct OfMan {
    /// From 0 to 1.
    pub(crate) damage: f32,
    /// The vehicle he is in, or 0.
    pub(crate) vehicle: u32,
}

/// The samples of all by their numbers.
pub(crate) type All<T> = BTreeMap<u32, Samples<T>>;

/// The samples of all men.
pub(crate) fn men(tables: &Tables, gap: SampleGap) -> Result<All<OfMan>, TableError> {
    let mut rows = Rows::new();
    for batch in tables.table("core.s")?.batches() {
        let damage = batch.numbers::<Float32Type>("d")?;
        let vehicle = batch.numbers::<UInt32Type>("veh")?;
        let what = |i| OfMan {
            damage: damage.value(i),
            vehicle: vehicle.value(i),
        };
        add(&mut rows, batch, "u", what)?;
    }
    Ok(tracks(rows, gap))
}

/// The samples of all vehicles with their crews.
pub(crate) fn vehicles(tables: &Tables, gap: SampleGap) -> Result<All<Vec<u32>>, TableError> {
    let mut rows = Rows::new();
    for batch in tables.table("core.vs")?.batches() {
        let men = batch.texts("crew")?;
        add(&mut rows, batch, "veh", |i| crew(men.value(i)))?;
    }
    Ok(tracks(rows, gap))
}

/// The men of a `core.vs.crew`, the driver first. A text that is none counts as an empty vehicle.
pub(crate) fn crew(text: &str) -> Vec<u32> {
    seats(text).into_iter().map(|(man, _)| man).collect()
}

/// The men of a `core.vs.crew` and whether each drives, the driver first.
pub(crate) fn seats(text: &str) -> Vec<(u32, bool)> {
    let all: Vec<(u32, String)> = serde_json::from_str(text).unwrap_or_default();
    let mut all: Vec<_> = all
        .into_iter()
        .map(|(man, role)| (man, role == "driver"))
        .collect();
    all.sort_by_key(|(_, drives)| !drives);
    all
}

type Rows<T> = BTreeMap<u32, Vec<(Sample, T)>>;

fn add<T>(
    rows: &mut Rows<T>,
    batch: Batch<'_>,
    id: &str,
    what: impl Fn(usize) -> T,
) -> Result<(), TableError> {
    let t = batch.numbers::<Int64Type>("t")?;
    let id = batch.numbers::<UInt32Type>(id)?;
    let heading = batch.numbers::<UInt32Type>("h")?;
    let number = |column| batch.numbers::<Float32Type>(column);
    let (x, y, z) = (number("x")?, number("y")?, number("z")?);
    let (vx, vy) = (number("vx")?, number("vy")?);
    for i in 0..batch.rows() {
        let Ok(t) = MissionTime::try_from(t.value(i)) else {
            continue;
        };
        let sample = Sample {
            t,
            x: x.value(i),
            y: y.value(i),
            z: z.value(i),
            heading: degrees(heading.value(i)),
            vx: vx.value(i),
            vy: vy.value(i),
        };
        let numbers = [sample.x, sample.y, sample.z, sample.vx, sample.vy];
        if numbers.iter().all(|n| n.is_finite()) {
            rows.entry(id.value(i)).or_default().push((sample, what(i)));
        }
    }
    Ok(())
}

/// Whole degrees from 0 to 359.
pub(crate) fn degrees(heading: u32) -> f32 {
    u16::try_from(heading % 360).map_or(0.0, f32::from)
}

fn tracks<T>(rows: Rows<T>, gap: SampleGap) -> All<T> {
    let track = |(id, mut all): (u32, Vec<(Sample, T)>)| {
        all.sort_by_key(|(sample, _)| sample.t);
        let (samples, newest): (Vec<Sample>, Vec<(i64, T)>) = all
            .into_iter()
            .map(|(sample, what)| (sample, (sample.t.ms(), what)))
            .unzip();
        // Sorted and finite, so it is a track.
        let track = Track::new(samples, gap).ok()?;
        Some((id, Samples { track, newest }))
    };
    rows.into_iter().filter_map(track).collect()
}
