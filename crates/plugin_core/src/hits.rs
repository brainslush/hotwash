//! Who is hit, and the line from the killer to whom he killed.

use std::collections::BTreeMap;

use hotwash_plugin_api::arrow_array::types::{Int64Type, UInt32Type};
use hotwash_plugin_api::view_core::{MissionTime, Place};
use hotwash_plugin_api::{Line, Now, Share, Side, TableError, Tables, ThingId, Tone};

use crate::kills::Row;
use crate::options::{shows, Filter};
use crate::scene::{tone_of, CoreScene};

/// How long back a man tells of his hits.
pub(crate) const TOLD_MS: u16 = 60_000;
/// The most hits he tells of.
const TOLD: usize = 5;
/// How long the ring around a man who is hit shows.
const RING_MS: u16 = 1000;
/// How far the ring is from the man: outside of his symbol and of the mark of a picked one.
const RING_PX: f32 = 20.0;
/// The corners of the ring.
const CORNERS: u8 = 24;
/// How long the line from the killer shows.
const KILL_MS: u16 = 5000;
/// A shorter line from the killer says nothing, for example after a crash.
const LEAST_PX: f32 = 8.0;

/// A man or vehicle was hit.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Hit {
    pub(crate) t: i64,
    victim: u32,
    /// The man who did it; 0 if not known.
    pub(crate) by: u32,
}

/// The hits of a window in the order of time.
#[derive(Debug)]
pub(crate) struct Hits(Vec<Hit>);

impl Hits {
    /// None while their table is not there.
    pub(crate) fn of(tables: &Tables) -> Result<Self, TableError> {
        let mut all = Vec::new();
        let table = match tables.table("core.hit") {
            Err(TableError::Missing { .. }) => return Ok(Self(all)),
            table => table?,
        };
        for batch in table.batches() {
            let t = batch.numbers::<Int64Type>("t")?;
            let victim = batch.numbers::<UInt32Type>("u")?;
            let by = batch.numbers::<UInt32Type>("by")?;
            all.extend((0..batch.rows()).map(|i| Hit {
                t: t.value(i),
                victim: victim.value(i),
                by: by.value(i),
            }));
        }
        all.sort_by_key(|hit| hit.t);
        Ok(Self(all))
    }

    /// The last hits of a man, the newest first.
    pub(crate) fn last_of(&self, man: u32, t: i64) -> impl Iterator<Item = &Hit> {
        let last = recent(&self.0, |hit| hit.t, t, TOLD_MS).iter().rev();
        last.filter(move |hit| hit.victim == man).take(TOLD)
    }
}

/// Those that are not in the future and less than `shown_ms` ago, of all in the order of time.
fn recent<T>(all: &[T], at: impl Fn(&T) -> i64, t: i64, shown_ms: u16) -> &[T] {
    let from = all.partition_point(|one| at(one) <= t - i64::from(shown_ms));
    let to = all.partition_point(|one| at(one) <= t);
    &all[from..to]
}

/// How strongly something shows that fades until it is `shown_ms` ago.
fn fading(at: i64, t: i64, shown_ms: u16) -> Share {
    let age = u16::try_from(t - at).unwrap_or(shown_ms);
    Share::new(1.0 - f32::from(age) / f32::from(shown_ms))
}

/// The corners of a circle, the first again at the end.
fn circle([x, y, z]: [f32; 3], radius_m: f32) -> Vec<[f32; 3]> {
    let corner = |i: u8| {
        let turned = f32::from(i % CORNERS) / f32::from(CORNERS) * std::f32::consts::TAU;
        let (sin, cos) = turned.sin_cos();
        [x + radius_m * cos, y + radius_m * sin, z]
    };
    (0..=CORNERS).map(corner).collect()
}

/// Where a man or vehicle was, and whether the filter lets it pass.
struct There {
    place: [f32; 3],
    side: Side,
    passes: bool,
}

impl CoreScene {
    /// A ring around each man and vehicle just hit. It is a line, because areas lie below the
    /// buildings of the map.
    pub(crate) fn hit_rings(&self, now: &Now<'_>, filter: Filter) -> Vec<Line> {
        let t = now.t();
        // Of several hits of one the newest counts.
        let hits = recent(&self.hits.0, |hit| hit.t, t.ms(), RING_MS).iter();
        let newest: BTreeMap<u32, i64> = hits.map(|hit| (hit.victim, hit.t)).collect();
        let ring = |(id, at): (u32, i64)| {
            if !self.roster.is_alive(id, t.ms()) || !shows(now, &[self.thing(id)]) {
                return None;
            }
            let there = self.there(id, t, filter).filter(|there| there.passes)?;
            Some(Line {
                points: circle(there.place, RING_PX * now.metres_per_pixel()),
                tone: Tone::Bad,
                dashed: false,
                arrow: false,
                width_px: 2.0,
                strength: fading(at, t.ms(), RING_MS),
                thing: None,
            })
        };
        newest.into_iter().filter_map(ring).collect()
    }

    /// A line from where the killer was to where his victim fell. It shows if one of them passes.
    pub(crate) fn kill_lines(&self, now: &Now<'_>, filter: Filter) -> Vec<Line> {
        let t = now.t().ms();
        let fallen = recent(&self.fallen, |fallen| fallen.t, t, KILL_MS);
        let line = |row: &Row| {
            let things = [row.victim, row.by, row.killer].map(|id| self.thing(id));
            if row.who() == row.victim || !shows(now, &things) {
                return None;
            }
            let victim = fallen.iter().find(|fallen| fallen.id == row.victim)?;
            let at = MissionTime::try_from(row.t).ok()?;
            let killer = self.there(row.by, at, filter);
            let killer = killer.or_else(|| self.there(row.killer, at, filter))?;
            let long = (killer.place[0] - victim.place[0]).hypot(killer.place[1] - victim.place[1]);
            if long < LEAST_PX * now.metres_per_pixel() {
                return None;
            }
            let (side, group) = self.belonged(victim);
            (killer.passes || filter.passes(side, group)).then(|| Line {
                points: vec![killer.place, victim.place],
                tone: tone_of(killer.side),
                dashed: false,
                arrow: true,
                width_px: 2.0,
                strength: fading(row.t, t, KILL_MS),
                thing: None,
            })
        };
        let kills = recent(&self.kills, |row| row.t, t, KILL_MS).iter();
        kills.filter_map(line).collect()
    }

    /// A number as a thing: men and vehicles share one count.
    fn thing(&self, id: u32) -> ThingId {
        match self.roster.vehicle(id) {
            Some(_) => ThingId::Vehicle(id),
            None => ThingId::Man(id),
        }
    }

    /// Where a man or vehicle was at a time; a man in a vehicle was where that was.
    fn there(&self, id: u32, t: MissionTime, filter: Filter) -> Option<There> {
        let flat = |place: Place| [place.x, place.y, 0.0];
        if let Some(samples) = self.vehicles.get(&id) {
            let vehicle = self.manned(id, samples, t)?;
            return Some(There {
                place: flat(vehicle.place),
                side: vehicle.side,
                passes: self.shows_vehicle(filter, &vehicle, t.ms()),
            });
        }
        let (place, newest) = self.men.get(&id)?.at(t)?;
        let vehicle = self.vehicles.get(&newest.vehicle);
        let vehicle = vehicle.and_then(|samples| samples.at(t));
        let side = self.roster.side_at(id, t.ms());
        Some(There {
            place: flat(vehicle.map_or(place, |(place, _)| place)),
            side,
            passes: filter.passes(side, self.roster.group_at(id, t.ms())),
        })
    }
}
