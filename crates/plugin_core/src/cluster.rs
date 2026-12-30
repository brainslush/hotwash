//! Men who are near each other as one, from far. What a cluster looks like is up to `scene`.

use std::cell::RefCell;
use std::collections::BTreeMap;

use hotwash_plugin_api::arrow_array::types::{Int64Type, UInt32Type};
use hotwash_plugin_api::view_core::{MissionTime, Place};
use hotwash_plugin_api::{Now, Side, TableError, Tables, ThingId};

use crate::options::Filter;
use crate::samples::Samples;
use crate::scene::{CoreScene, Living};
use crate::{MARK_MS, STEPS, TOGETHER};

/// From this many metres in a pixel on, men who are near each other are one marker.
pub(crate) const FAR: f32 = 2.5;

/// The zoom step for so many metres in a pixel. Who is together is the same for a whole step, so
/// that markers do not change all the time while a person zooms.
pub(crate) fn step(metres_per_pixel: f32) -> usize {
    let finer = STEPS.iter().filter(|(_, most)| *most < metres_per_pixel);
    finer.count().min(STEPS.len() - 1)
}

/// In which marker each man is at a mark, for each zoom step.
type Row = (u32, [u32; STEPS.len()]);

/// Who stands together at the marks of a window, by their time and then by who.
#[derive(Debug, Default)]
pub(crate) struct Together {
    marks: BTreeMap<i64, Vec<Row>>,
    is_there: bool,
}

impl Together {
    /// None while their table is not there.
    pub(crate) fn of(tables: &Tables) -> Result<Self, TableError> {
        let table = match tables.table(TOGETHER) {
            Err(TableError::Missing { .. }) => return Ok(Self::default()),
            table => table?,
        };
        let mut marks: BTreeMap<i64, Vec<Row>> = BTreeMap::new();
        for batch in table.batches() {
            let t = batch.numbers::<Int64Type>("t")?;
            let id = batch.numbers::<UInt32Type>("id")?;
            let mut steps = Vec::new();
            for (column, _) in STEPS {
                steps.push(batch.numbers::<UInt32Type>(column)?);
            }
            for i in 0..batch.rows() {
                let mut row = (id.value(i), [0; STEPS.len()]);
                for (marker, step) in row.1.iter_mut().zip(&steps) {
                    *marker = step.value(i);
                }
                marks.entry(t.value(i)).or_default().push(row);
            }
        }
        for rows in marks.values_mut() {
            rows.sort_by_key(|(id, _)| *id);
        }
        Ok(Self {
            marks,
            is_there: true,
        })
    }

    /// The marker a man is in at a mark. None if he is not on foot then.
    pub(crate) fn marker(&self, mark: i64, step: usize, man: u32) -> Option<u32> {
        let rows = self.marks.get(&mark)?;
        let i = rows.binary_search_by_key(&man, |(id, _)| *id).ok()?;
        rows[i].1.get(step).copied()
    }
}

/// Men who are near each other at a moment.
#[derive(Debug)]
pub(crate) struct Cluster {
    /// What a click on it picks: the cluster, or the man if he is alone.
    pub(crate) thing: ThingId,
    pub(crate) side: Side,
    pub(crate) men: Vec<u32>,
    /// The middle of its men; the place of a man who is alone.
    pub(crate) place: Place,
}

/// Whether the way of each from a mark to the next is unbroken.
pub(crate) type Unbroken = RefCell<(i64, BTreeMap<u32, bool>)>;

impl CoreScene {
    /// The clusters of the men who pass the filter and are not in a vehicle. Who is together was
    /// decided at the last mark; who jumped or appeared since then is alone until the next one.
    pub(crate) fn clusters_at(
        &self,
        now: &Now<'_>,
        filter: Filter,
        living: &[Living],
    ) -> Vec<Cluster> {
        let on_foot = living.iter().filter(|man| man.vehicle.is_none());
        let men = on_foot.filter(|man| filter.passes(man.side, man.group));
        let step = step(now.metres_per_pixel());
        let mark = now.t().ms() - now.t().ms() % MARK_MS;
        let mut all: BTreeMap<(u32, bool), Vec<&Living>> = BTreeMap::new();
        for man in men {
            let marker = self.together.marker(mark, step, man.id);
            let marker = marker.filter(|_| self.is_unbroken(man.id, mark, now.t()));
            let key = marker.map_or((man.id, true), |marker| (marker, false));
            all.entry(key).or_default().push(man);
        }
        all.values().filter_map(|men| cluster(men)).collect()
    }

    /// What a click on the cluster of a man picks: the men in it. In a vehicle it is those aboard, and
    /// who is dead is alone. None if the run does not have him, or while it is not known who is together.
    pub(crate) fn men_with(&self, now: &Now<'_>, man: u32) -> Vec<ThingId> {
        let t = now.t();
        let mut fallen = self.fallen.iter().filter(|f| f.t <= t.ms());
        if fallen.any(|f| !f.is_vehicle && f.id == man) {
            return vec![ThingId::Man(man)];
        }
        let filter = Filter::of(now.settings());
        let living = self.men_at(t, &self.vehicles_at(t));
        let vehicle = living.iter().find(|m| m.id == man).and_then(|m| m.vehicle);
        let with: Vec<u32> = if vehicle.is_some() {
            let with = living.iter().filter(|m| m.vehicle == vehicle);
            let with = with.filter(|m| filter.passes(m.side, m.group));
            with.map(|m| m.id).collect()
        } else if !self.together.is_there {
            Vec::new()
        } else {
            let mut all = self.clusters_at(now, filter, &living).into_iter();
            all.find(|cluster| cluster.men.contains(&man))
                .map_or(Vec::new(), |cluster| cluster.men)
        };
        with.into_iter().map(ThingId::Man).collect()
    }

    /// Whether a man or vehicle did not jump between a mark and a moment before the next one.
    pub(crate) fn is_unbroken(&self, id: u32, mark: i64, t: MissionTime) -> bool {
        let track = self.men.get(&id).map(Samples::track);
        let track = track.or_else(|| Some(self.vehicles.get(&id)?.track()));
        let (Some(track), Ok(from)) = (track, MissionTime::try_from(mark)) else {
            return false;
        };
        let mut unbroken = self.unbroken.borrow_mut();
        if unbroken.0 != mark {
            *unbroken = (mark, BTreeMap::new());
        }
        let until_next = unbroken.1.entry(id).or_insert_with(|| {
            let next = MissionTime::try_from(mark + MARK_MS);
            next.is_ok_and(|next| track.way(from, next).len() == 1)
        });
        *until_next || track.way(from, t).len() == 1
    }

    /// The groups of some men and how many of them are in each, the largest first.
    pub(crate) fn groups_of(&self, men: &[u32], t: MissionTime) -> Vec<(u32, usize)> {
        let mut groups = BTreeMap::new();
        for group in men
            .iter()
            .filter_map(|man| self.roster.group_at(*man, t.ms()))
        {
            *groups.entry(group).or_insert(0) += 1;
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_by_key(|(group, men)| (std::cmp::Reverse(*men), *group));
        groups
    }
}

fn cluster(men: &[&Living]) -> Option<Cluster> {
    let first = men.first()?;
    let average = |of: fn(&Place) -> f32| {
        let count = u16::try_from(men.len()).map_or(f32::MAX, f32::from);
        men.iter().map(|man| of(&man.place) / count).sum()
    };
    let (thing, place) = if men.len() == 1 {
        (ThingId::Man(first.id), first.place)
    } else {
        let place = Place {
            x: average(|p| p.x),
            y: average(|p| p.y),
            z: average(|p| p.z),
            heading: 0.0,
        };
        (ThingId::Cluster(first.id), place)
    };
    Some(Cluster {
        thing,
        side: first.side,
        men: men.iter().map(|man| man.id).collect(),
        place,
    })
}
