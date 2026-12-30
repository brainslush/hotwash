//! Works out `core.together` on the server: which men stand together at each mark. It is done once
//! for a whole run, from its beginning on, because who was together stays so for longer.

use std::collections::BTreeMap;
use std::sync::Arc;

use hotwash_plugin_api::arrow_array::{ArrayRef, Int64Array, RecordBatch, UInt32Array};
use hotwash_plugin_api::{DeriveError, RunRead, Side, Tables};

use crate::roster::Roster;
use crate::{way, MARK_MS, STEPS, TOGETHER};

/// Men are one marker when all of them are this near to each other, in pixels.
const JOIN_PX: f32 = 16.0;
/// And stay one until two of them are further apart than this.
const PART_PX: f32 = 48.0;

/// A living man on foot at a mark.
struct Man {
    id: u32,
    side: Side,
    at: [f32; 2],
}

/// Men who are together, as places in the list of all, the lowest first.
type Marker = Vec<usize>;

/// For each zoom step the marker every man was in.
type Before = [BTreeMap<u32, u32>; STEPS.len()];

#[derive(Default)]
struct Columns {
    t: Vec<i64>,
    id: Vec<u32>,
    steps: [Vec<u32>; STEPS.len()],
}

/// The table: a row for every living man on foot at each mark, with the marker he is in at each zoom
/// step. A step begins with the markers of the finer one, so zooming in only splits them.
pub(crate) fn together(run: &dyn RunRead) -> Result<RecordBatch, DeriveError> {
    let roster = roster(run)?;
    let mut marks: BTreeMap<i64, Vec<Man>> = BTreeMap::new();
    for row in way::rows(run)? {
        if !row.is_vehicle && !row.rides {
            marks.entry(row.t).or_default().push(Man {
                id: row.id,
                side: roster.side_at(row.id, row.t),
                at: [row.place.x, row.place.y],
            });
        }
    }
    let mut columns = Columns::default();
    let mut before = Before::default();
    let mut last = None;
    for (t, mut men) in marks {
        if last != Some(t - MARK_MS) {
            before = Before::default();
        }
        last = Some(t);
        men.sort_by_key(|man| man.id);
        columns.t.extend(men.iter().map(|_| t));
        columns.id.extend(men.iter().map(|man| man.id));
        let mut markers: Vec<Marker> = (0..men.len()).map(|man| vec![man]).collect();
        for (i, (_, metres_per_pixel)) in STEPS.iter().enumerate() {
            markers = join(&men, markers, &before[i], *metres_per_pixel);
            let named = markers.iter().flat_map(|marker| {
                let name = marker.first().map_or(0, |first| men[*first].id);
                marker.iter().map(move |man| (*man, name))
            });
            let named: BTreeMap<usize, u32> = named.collect();
            columns.steps[i].extend(named.values());
            before[i] = named
                .iter()
                .map(|(man, name)| (men[*man].id, *name))
                .collect();
        }
    }
    table(columns).map_err(|e| DeriveError::failed(TOGETHER, e))
}

/// What is between the men of two markers.
#[derive(Clone, Copy, Default)]
struct Between {
    /// The two men farthest from each other.
    apart_px: f32,
    /// The pairs with a man of each marker.
    pairs: usize,
    /// Those of them who were together at the mark before.
    stay: usize,
}

impl Between {
    fn and(self, other: Self) -> Self {
        Self {
            apart_px: self.apart_px.max(other.apart_px),
            pairs: self.pairs + other.pairs,
            stay: self.stay + other.stay,
        }
    }

    /// How far they are apart, as a part of how far they may be: the lowest joins first, infinity
    /// never. Half of the pairs decide that these were together. So a stranger who passes by takes
    /// nobody out of his marker, and one man who changes does not join two squads.
    fn rank(&self) -> f32 {
        let is_old = self.stay * 2 >= self.pairs;
        let most_px = if is_old { PART_PX } else { JOIN_PX };
        if self.apart_px <= most_px {
            self.apart_px / most_px
        } else {
            f32::INFINITY
        }
    }
}

/// Joins the two nearest markers again and again, as long as no two men in one are too far apart.
/// Neighbour by neighbour, a column would be one marker.
fn join(
    men: &[Man],
    mut markers: Vec<Marker>,
    before: &BTreeMap<u32, u32>,
    metres_per_pixel: f32,
) -> Vec<Marker> {
    // Looked up once: there are many pairs of men.
    let was: Vec<Option<&u32>> = men.iter().map(|man| before.get(&man.id)).collect();
    let of_men = |a: usize, b: usize| {
        let stay = was[a].is_some() && was[a] == was[b];
        let (a, b) = (&men[a], &men[b]);
        let apart_m = if a.side == b.side {
            (a.at[0] - b.at[0]).hypot(a.at[1] - b.at[1])
        } else {
            f32::INFINITY
        };
        Between {
            apart_px: apart_m / metres_per_pixel,
            pairs: 1,
            stay: usize::from(stay),
        }
    };
    let mut between = vec![vec![Between::default(); markers.len()]; markers.len()];
    for a in 0..markers.len() {
        for b in a + 1..markers.len() {
            let pairs = markers[a]
                .iter()
                .flat_map(|a| markers[b].iter().map(move |b| (*a, *b)));
            let all = pairs.fold(Between::default(), |all, (a, b)| all.and(of_men(a, b)));
            between[a][b] = all;
            between[b][a] = all;
        }
    }
    let ranks = |of: &Vec<Between>| of.iter().map(Between::rank).collect::<Vec<_>>();
    let mut far: Vec<Vec<f32>> = between.iter().map(ranks).collect();
    // The nearest of those after each one, and how far it is.
    let nearest = |far: &[Vec<f32>], markers: &[Marker], i: usize| {
        let after = (i + 1..markers.len()).filter(|k| !markers[*k].is_empty());
        after
            .map(|k| (far[i][k], k))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    };
    let mut near: Vec<_> = (0..markers.len())
        .map(|i| nearest(&far, &markers, i))
        .collect();
    loop {
        let pairs = near.iter().enumerate();
        let pairs = pairs.filter_map(|(i, near)| near.map(|(far, k)| (far, i, k)));
        let Some((_, a, b)) = pairs
            .filter(|p| p.0.is_finite())
            .min_by(|a, b| a.0.total_cmp(&b.0))
        else {
            break;
        };
        let joined = std::mem::take(&mut markers[b]);
        markers[a].extend(joined);
        for k in 0..markers.len() {
            let all = between[a][k].and(between[b][k]);
            between[a][k] = all;
            between[k][a] = all;
            far[a][k] = all.rank();
            far[k][a] = far[a][k];
        }
        for i in 0..markers.len() {
            let is_old = near[i].is_some_and(|(_, k)| k == a || k == b);
            // Joined markers can also be nearer than each was: when most of their men were with these.
            let is_nearer = i < a && near[i].is_some_and(|(was, _)| far[i][a] < was);
            if i == a || i == b || is_old || is_nearer {
                near[i] = nearest(&far, &markers, i).filter(|_| !markers[i].is_empty());
            }
        }
    }
    markers.retain(|marker| !marker.is_empty());
    for marker in &mut markers {
        marker.sort_unstable();
    }
    markers
}

/// Who is on which side when.
fn roster(run: &dyn RunRead) -> Result<Roster, DeriveError> {
    let mut tables = Tables::default();
    for (table, columns) in [
        (
            "core.unit",
            &["u", "g", "side", "role", "name", "player"][..],
        ),
        ("core.vehicle", &["veh", "class", "side"]),
        ("core.group", &["g", "callsign", "side"]),
        ("core.member", &["t", "unit", "group", "op"]),
        ("core.player", &["t", "unit", "name", "op"]),
        ("core.kill", &["t", "u"]),
    ] {
        tables.insert(table.into(), run.columns(table, columns)?);
    }
    Ok(Roster::of(&tables)?)
}

fn table(columns: Columns) -> Result<RecordBatch, impl std::error::Error + Send + Sync + 'static> {
    let own: [(&str, ArrayRef); 2] = [
        ("t", Arc::new(Int64Array::from(columns.t))),
        ("id", Arc::new(UInt32Array::from(columns.id))),
    ];
    let steps = STEPS.iter().zip(columns.steps);
    let steps = steps.map(|((name, _), marker)| -> (&str, ArrayRef) {
        (name, Arc::new(UInt32Array::from(marker)))
    });
    RecordBatch::try_from_iter(own.into_iter().chain(steps))
}
