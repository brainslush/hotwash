//! The paths of what is picked: for each marker that is shown, where exactly its men were in the last
//! minutes. Back from the marker, men who were not in the same marker are parts of their own, which
//! never join again. So a path ends where the marker is, and has a branch for each side they came
//! from.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use hotwash_plugin_api::arrow_array::types::{Float32Type, Int64Type, UInt32Type};
use hotwash_plugin_api::{
    LayerError, Line, Lines, Now, Share, Side, TableError, Tables, ThingId, Tone,
};

use crate::cluster::{step, Cluster, FAR};
use crate::options::Filter;
use crate::scene::{CoreScene, Living, Manned};
use crate::{MARK_MS, WAY, WAY_MS};

/// A line is this wide for one man, and for `MANY` or more.
const WIDTH_PX: [f32; 2] = [2.0, 6.0];
const MANY: u16 = 12;
/// A shorter line shows nothing.
const STILL_M: f32 = 0.5;
/// How strong the path of a marker is beside that of the picked men in it.
const BESIDE: f32 = 0.5;

/// Where somebody was at a mark.
#[derive(Debug)]
struct Row {
    id: u32,
    at: [f32; 2],
    /// The way from the mark before is unbroken.
    joined: bool,
}

/// Where everybody was at the marks of a window, by their time and then by who.
#[derive(Debug, Default)]
pub(crate) struct Marks(BTreeMap<i64, Vec<Row>>);

impl Marks {
    /// None while their table is not there.
    pub(crate) fn of(tables: &Tables) -> Result<Self, TableError> {
        let mut all = Self::default();
        let table = match tables.table(WAY) {
            Err(TableError::Missing { .. }) => return Ok(all),
            table => table?,
        };
        for batch in table.batches() {
            let t = batch.numbers::<Int64Type>("t")?;
            let id = batch.numbers::<UInt32Type>("id")?;
            let x = batch.numbers::<Float32Type>("x")?;
            let y = batch.numbers::<Float32Type>("y")?;
            let joined = batch.flags("joined")?;
            for i in 0..batch.rows() {
                all.0.entry(t.value(i)).or_default().push(Row {
                    id: id.value(i),
                    at: [x.value(i), y.value(i)],
                    joined: joined.value(i),
                });
            }
        }
        for rows in all.0.values_mut() {
            rows.sort_by_key(|row| row.id);
        }
        Ok(all)
    }

    fn row(&self, mark: i64, id: u32) -> Option<&Row> {
        let rows = self.0.get(&mark)?;
        rows.get(rows.binary_search_by_key(&id, |row| row.id).ok()?)
    }

    /// Some men at a mark, in the markers of a zoom step they were in, or each for himself. Who rode in
    /// the same vehicle was at the same place.
    fn parts(
        &self,
        men: &[u32],
        mark: i64,
        marker: impl Fn(i64, u32) -> Option<u32>,
    ) -> Vec<(Vec<u32>, [f32; 2])> {
        let mut parts: BTreeMap<_, Vec<(u32, [f32; 2])>> = BTreeMap::new();
        for man in men {
            if let Some(row) = self.row(mark, *man) {
                let marker = marker(mark, *man);
                let place = marker.is_none().then(|| row.at.map(f32::to_bits));
                parts
                    .entry((marker, place))
                    .or_default()
                    .push((*man, row.at));
            }
        }
        let part = |of: Vec<(u32, [f32; 2])>| {
            let count = u16::try_from(of.len()).map_or(f32::MAX, f32::from);
            let middle = |axis: usize| of.iter().map(|(_, at)| at[axis] / count).sum();
            let at = [middle(0), middle(1)];
            (of.into_iter().map(|(man, _)| man).collect(), at)
        };
        parts.into_values().map(part).collect()
    }
}

/// The paths up to the last mark as they were last worked out: many pictures come between two.
pub(crate) type Kept = RefCell<Option<KeptPaths>>;

#[derive(Debug)]
pub(crate) struct KeptPaths {
    mark: i64,
    /// None close up, where each man is for himself.
    step: Option<usize>,
    of: Vec<Whose>,
    paths: Lines,
    /// The parts of each at its last mark: how many men and where.
    last: Vec<Vec<(usize, [f32; 2])>>,
}

/// Who is on the map now, before the filter.
pub(crate) struct There<'a> {
    pub(crate) living: &'a [Living],
    pub(crate) vehicles: &'a [Manned],
    pub(crate) markers: &'a [Cluster],
}

/// Whose path, and what it depends on.
#[derive(Debug, PartialEq)]
struct Whose {
    /// Men, or a vehicle.
    ids: Vec<u32>,
    side: Side,
    share: Share,
    /// The mark at which it ends.
    last: i64,
    /// Where he lies who fell after it.
    body: Option<[f32; 2]>,
}

/// A marker with somebody picked, and where it is if its path goes on to there.
type Shown = (Whose, Option<[f32; 2]>);

/// Men who were together from some mark on.
struct Part {
    men: Vec<u32>,
    at: [f32; 2],
    /// Their way of one minute, back from the newest place.
    way: Vec<[f32; 2]>,
    /// How long ago that is, in minutes.
    ago: u8,
}

impl CoreScene {
    /// The paths of all markers with somebody picked: up to the last mark, and from there to now.
    pub(crate) fn paths(
        &self,
        now: &Now<'_>,
        filter: Filter,
        there: &There<'_>,
        is_close: bool,
    ) -> Result<[Lines; 2], LayerError> {
        let mark = now.t().ms() - now.t().ms() % MARK_MS;
        let is_far = now.metres_per_pixel() >= FAR;
        let step = is_far.then(|| step(now.metres_per_pixel()));
        // Close up the last steps are those of the trails.
        let last = if is_close {
            mark - crate::trails::LONG_MS
        } else {
            mark
        };
        let (of, places): (Vec<Whose>, Vec<_>) = if now.picked().is_empty() {
            (Vec::new(), Vec::new())
        } else {
            self.shown(now, filter, there, last).into_iter().unzip()
        };
        let mut kept = self.paths.borrow_mut();
        let is_same = |old: &KeptPaths| old.mark == mark && old.step == step && old.of == of;
        let kept = match kept.take().filter(is_same) {
            Some(old) => kept.insert(old),
            None => kept.insert(self.up_to_mark(mark, step, of)?),
        };
        let mut ends = Vec::new();
        for ((whose, parts), place) in kept.of.iter().zip(&kept.last).zip(places) {
            let Some(place) = place.filter(|_| !is_close) else {
                continue;
            };
            let end = |(men, at): &(usize, [f32; 2])| line(&[place, *at], *men, whose, 0);
            ends.extend(parts.iter().filter_map(end));
        }
        Ok([kept.paths.clone(), Lines::new("path-ends", ends)?.fading()])
    }

    /// The markers with somebody picked. If others are in one too, the picked have a path of their own
    /// beside that of the marker.
    fn shown(&self, now: &Now<'_>, filter: Filter, there: &There<'_>, last: i64) -> Vec<Shown> {
        let t = now.t();
        let mark = t.ms() - t.ms() % MARK_MS;
        let is_unbroken = |id: &u32| self.is_unbroken(*id, mark, t);
        let mut all: Vec<Shown> = Vec::new();
        let mut add = |ids: Vec<u32>, side: Side, place: [f32; 2]| {
            // None for a picked vehicle: its path is its own.
            let picked: Vec<u32> = ids
                .iter()
                .copied()
                .filter(|id| self.has_picked(now, &[*id]))
                .collect();
            let is_part = !picked.is_empty() && picked.len() < ids.len();
            let share = if is_part {
                Share::new(BESIDE)
            } else {
                Share::FULL
            };
            let own = is_part.then_some((picked, Share::FULL));
            for (ids, share) in std::iter::once((ids, share)).chain(own) {
                let ids: Vec<u32> = ids.into_iter().filter(is_unbroken).collect();
                let whose = Whose {
                    ids,
                    side,
                    share,
                    last,
                    body: None,
                };
                all.push((whose, Some(place)));
            }
        };
        let on_foot = there.living.iter().filter(|man| man.vehicle.is_none());
        let on_foot = on_foot.filter(|man| filter.passes(man.side, man.group));
        if now.metres_per_pixel() >= FAR {
            for marker in there
                .markers
                .iter()
                .filter(|marker| self.has_picked(now, &marker.men))
            {
                add(
                    marker.men.clone(),
                    marker.side,
                    [marker.place.x, marker.place.y],
                );
            }
        } else {
            for man in on_foot.filter(|man| self.has_picked(now, &[man.id])) {
                add(vec![man.id], man.side, [man.place.x, man.place.y]);
            }
        }
        for vehicle in there.vehicles {
            let place = [vehicle.place.x, vehicle.place.y];
            if !self.shows_vehicle(filter, vehicle, t.ms()) {
                continue;
            }
            if now.picked().contains(&ThingId::Vehicle(vehicle.id)) {
                add(vec![vehicle.id], vehicle.side, place);
            } else if self.has_picked(now, &vehicle.crew) {
                add(vehicle.crew.clone(), vehicle.side, place);
            }
        }
        all.extend(self.fell(now, filter, last).map(|whose| (whose, None)));
        all
    }

    /// Who of the picked fell so shortly ago that his path still shows.
    fn fell(&self, now: &Now<'_>, filter: Filter, last: i64) -> impl Iterator<Item = Whose> + '_ {
        let t = now.t().ms();
        let oldest = t - i64::from(WAY_MS);
        let picked: BTreeSet<ThingId> = now.picked().iter().copied().collect();
        let fallen = self.fallen.iter().filter(move |f| oldest < f.t && f.t <= t);
        fallen.filter_map(move |fallen| {
            let (side, group) = self.belonged(fallen);
            let group = group.filter(|_| !fallen.is_vehicle).map(ThingId::Group);
            let is_picked = picked.contains(&fallen.thing())
                || group.is_some_and(|group| picked.contains(&group));
            let passes = filter.passes(side, self.belonged(fallen).1);
            // At the moment itself he may have no place any more.
            let mark = (fallen.t - 1) - (fallen.t - 1).rem_euclid(MARK_MS);
            (is_picked && passes).then(|| Whose {
                ids: vec![fallen.id],
                side,
                share: Share::FULL,
                last: mark.min(last),
                body: (mark <= last).then_some([fallen.place[0], fallen.place[1]]),
            })
        })
    }

    fn up_to_mark(
        &self,
        mark: i64,
        step: Option<usize>,
        of: Vec<Whose>,
    ) -> Result<KeptPaths, LayerError> {
        let (mut lines, mut last) = (Vec::new(), Vec::new());
        for whose in &of {
            last.push(self.path(mark, step, whose, &mut lines));
        }
        let paths = Lines::new("paths", lines)?.fading();
        Ok(KeptPaths {
            mark,
            step,
            of,
            paths,
            last,
        })
    }

    /// Adds the lines of a path, and gives its parts at its last mark.
    fn path(
        &self,
        now: i64,
        step: Option<usize>,
        whose: &Whose,
        lines: &mut Vec<Line>,
    ) -> Vec<(usize, [f32; 2])> {
        let ago = |mark: i64| u8::try_from((now - mark) / 60_000).unwrap_or(u8::MAX);
        let marker = |mark: i64, man: u32| self.together.marker(mark, step?, man);
        let parts = self.marks.parts(&whose.ids, whose.last, marker);
        let last = parts.iter().map(|(men, at)| (men.len(), *at)).collect();
        let begin = |(men, at): (Vec<u32>, [f32; 2])| Part {
            men,
            at,
            way: whose.body.into_iter().chain([at]).collect(),
            ago: ago(whose.last),
        };
        let mut parts: Vec<Part> = parts.into_iter().map(begin).collect();
        let mut mark = whose.last;
        while mark > (now - i64::from(WAY_MS)).max(0) && !parts.is_empty() {
            let mut before = Vec::new();
            for mut part in parts {
                let came = |man: &u32| self.marks.row(mark, *man).is_some_and(|row| row.joined);
                let men: Vec<u32> = part.men.iter().copied().filter(came).collect();
                let mut from = self.marks.parts(&men, mark - MARK_MS, marker);
                if let [(men, at)] = &mut from[..] {
                    if men.len() == part.men.len() && ago(mark) == part.ago {
                        part.way.push(*at);
                        part.at = *at;
                        before.push(part);
                        continue;
                    }
                }
                lines.extend(line(&part.way, part.men.len(), whose, part.ago));
                before.extend(from.into_iter().map(|(men, at)| Part {
                    men,
                    at,
                    way: vec![part.at, at],
                    ago: ago(mark),
                }));
            }
            parts = before;
            mark -= MARK_MS;
        }
        lines.extend(
            parts
                .iter()
                .filter_map(|p| line(&p.way, p.men.len(), whose, p.ago)),
        );
        last
    }
}

/// A line along a way that is given back from its newest place. The more men, the thicker; the older,
/// the weaker. None if there is nothing to see.
fn line(way: &[[f32; 2]], men: usize, whose: &Whose, minutes_ago: u8) -> Option<Line> {
    let more = u16::try_from(men.checked_sub(1)?)
        .unwrap_or(MANY)
        .min(MANY - 1);
    let from = way.first()?;
    let moved = |at: &[f32; 2]| (from[0] - at[0]).hypot(from[1] - at[1]) > STILL_M;
    let [one, many] = WIDTH_PX;
    let strength = 1.0 - f32::from(minutes_ago) / 6.0;
    way.iter().any(moved).then(|| Line {
        points: way.iter().rev().map(|at| [at[0], at[1], 0.0]).collect(),
        tone: Tone::Side(whose.side),
        dashed: false,
        arrow: false,
        width_px: one + (many - one) * f32::from(more) / f32::from(MANY - 1),
        strength: Share::new(strength * whose.share.get()),
        thing: None,
    })
}
