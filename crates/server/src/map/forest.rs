//! The outline of the forest, by the rule in the pack's format (`docs/mappack.md` of
//! `arma-terrain`, `forest`): where the density between the corners of the cells is 1.

use std::collections::{BTreeMap, BTreeSet};

use hotwash_store::{Forest, Shape};

type Place = [f32; 2];
/// A corner of the grid, counted from the first cell.
type Corner = (i32, i32);

/// A side of a cell, from its west or south corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Side {
    corner: Corner,
    goes_north: bool,
}

/// The density at the corners of the forest's grid.
struct Densities {
    /// The place of corner 0, 0 and the side of a cell.
    from: Place,
    cell_m: f32,
    corners: BTreeMap<Corner, f32>,
}

impl Densities {
    fn new(cells: &[Forest]) -> Option<Self> {
        let ([west, south], cell_m) = cells.iter().find_map(|cell| place(&cell.shape))?;
        let mut corners = BTreeMap::new();
        for cell in cells {
            let Some(([x, y], _)) = place(&cell.shape) else {
                continue;
            };
            #[expect(clippy::cast_possible_truncation, reason = "a cast stops at the ends")]
            let at = |metres: f32| (metres / cell_m).round() as i32;
            let (i, j) = (at(x - west), at(y - south));
            let around = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)];
            for (corner, density) in around.into_iter().zip(cell.corners) {
                let highest: &mut f32 = corners.entry(corner).or_default();
                *highest = highest.max(density);
            }
        }
        Some(Self {
            from: [west, south],
            cell_m,
            corners,
        })
    }

    fn at(&self, corner: Corner) -> f32 {
        self.corners.get(&corner).copied().unwrap_or(0.0)
    }

    /// Where the density is 1 on a side whose ends are on both sides of it.
    fn crossing(&self, side: Side) -> Place {
        let (i, j) = side.corner;
        let next = if side.goes_north {
            (i, j + 1)
        } else {
            (i + 1, j)
        };
        let (one, other) = (self.at(side.corner), self.at(next));
        let along = (1.0 - one) / (other - one);
        #[expect(clippy::cast_precision_loss, reason = "a map has few cells")]
        let (mut x, mut y) = (i as f32, j as f32);
        if side.goes_north {
            y += along;
        } else {
            x += along;
        }
        [
            self.from[0] + x * self.cell_m,
            self.from[1] + y * self.cell_m,
        ]
    }

    /// The outline in a cell: from side to side, the forest on its left.
    fn steps(&self, (i, j): Corner) -> Vec<(Side, Side)> {
        // Round the cell against the clock; side k goes from corner k to the next.
        let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
        let side = |corner, goes_north| Side { corner, goes_north };
        let sides = [
            side((i, j), false),
            side((i + 1, j), true),
            side((i, j + 1), false),
            side((i, j), true),
        ];
        let densities = corners.map(|corner| self.at(corner));
        let dense = |k: usize| densities[k % 4] >= 1.0;
        let together = densities.iter().sum::<f32>() / 4.0 >= 1.0;
        let leaves = (0..4).filter(|k| dense(*k) && !dense(k + 1));
        leaves
            .filter_map(|k| {
                let mut enters = (k + 1..k + 4).filter(|k| !dense(*k) && dense(k + 1));
                // Two when opposite corners are dense: the near one goes round the corner
                // between them, the far one round corner k alone.
                let enter = if together {
                    enters.next()
                } else {
                    enters.next_back()
                };
                Some((sides[k], sides[enter? % 4]))
            })
            .collect()
    }
}

/// The south-west corner and the side of a cell.
fn place(shape: &Shape) -> Option<(Place, f32)> {
    let Shape::Area(rings) = shape else {
        return None;
    };
    let ring = rings.first()?;
    let least = |axis: usize| ring.iter().map(|p| p[axis]).fold(f32::MAX, f32::min);
    let west = least(0);
    let side = ring.iter().map(|p| p[0]).fold(west, f32::max) - west;
    (side > 0.0).then_some(([west, least(1)], side))
}

/// The forest as areas, each an outer ring and its holes.
pub(super) fn outlines(cells: &[Forest]) -> Vec<Vec<Vec<Place>>> {
    let Some(densities) = Densities::new(cells) else {
        return Vec::new();
    };
    let dense = densities.corners.iter().filter(|(_, d)| **d >= 1.0);
    let crossed: BTreeSet<Corner> = dense
        .flat_map(|((i, j), _)| [(*i, *j), (i - 1, *j), (*i, j - 1), (i - 1, j - 1)])
        .collect();
    let mut steps: BTreeMap<Side, Side> = crossed
        .into_iter()
        .flat_map(|cell| densities.steps(cell))
        .collect();

    let (mut outer, mut holes) = (Vec::new(), Vec::new());
    while let Some((start, mut next)) = steps.pop_first() {
        let mut ring = vec![densities.crossing(start)];
        while next != start {
            ring.push(densities.crossing(next));
            let Some(after) = steps.remove(&next) else {
                break;
            };
            next = after;
        }
        ring.dedup();
        let size = size(&ring);
        if ring.len() >= 3 && size > 0.0 {
            outer.push((size, vec![ring]));
        } else if ring.len() >= 3 && size < 0.0 {
            holes.push(ring);
        }
    }
    // The smallest first, so a hole goes to the innermost area round it.
    outer.sort_by(|a, b| a.0.total_cmp(&b.0));
    for hole in holes {
        let round = |(_, area): &&mut (f32, Vec<Vec<Place>>)| contains(&area[0], hole[0]);
        if let Some((_, area)) = outer.iter_mut().find(round) {
            area.push(hole);
        }
    }
    outer.into_iter().map(|(_, area)| area).collect()
}

/// The size of a ring, below 0 if it goes with the clock.
fn size(ring: &[Place]) -> f32 {
    let Some([x0, y0]) = ring.first() else {
        return 0.0;
    };
    // From the first point, since the places are large numbers.
    let near = ring.iter().map(|[x, y]| [x - x0, y - y0]);
    let next = near.clone().cycle().skip(1);
    near.zip(next)
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum::<f32>()
        / 2.0
}

fn contains(ring: &[Place], [x, y]: Place) -> bool {
    let next = ring.iter().cycle().skip(1);
    let crossed = ring.iter().zip(next).filter(|([ax, ay], [bx, by])| {
        (*ay > y) != (*by > y) && x < ax + (y - ay) / (by - ay) * (bx - ax)
    });
    crossed.count() % 2 == 1
}
