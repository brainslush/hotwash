//! Lines and areas cut at a square and simplified.

type Place = [f32; 2];

/// A square of the map in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Square {
    pub(super) west: f32,
    pub(super) south: f32,
    pub(super) east: f32,
    pub(super) north: f32,
}

impl Square {
    /// Whether the place is on its border, as every point of a cut is.
    #[expect(clippy::float_cmp, reason = "a cut takes the border's own number")]
    fn has_on_border(self, [x, y]: Place) -> bool {
        x == self.west || x == self.east || y == self.south || y == self.north
    }
}

/// The parts of a line in the square: more than one if it leaves and comes back.
pub(super) fn line(points: &[Place], square: Square) -> Vec<Vec<Place>> {
    let mut parts: Vec<Vec<Place>> = Vec::new();
    let mut goes_on = false;
    for pair in points.windows(2) {
        let Some((from, to, leaves)) = step([pair[0], pair[1]], square) else {
            goes_on = false;
            continue;
        };
        match parts.last_mut() {
            Some(part) if goes_on => part.push(to),
            _ => parts.push(vec![from, to]),
        }
        goes_on = !leaves;
    }
    // A line that only touches the border gives the same place twice.
    parts.retain(|part| part.windows(2).any(|w| distance(w[0], w[1], w[1]) > 0.0));
    parts
}

/// The part of a step in the square, and whether it leaves it (Liang-Barsky).
fn step([a, b]: [Place; 2], square: Square) -> Option<(Place, Place, bool)> {
    let (mut from, mut to) = ((0.0, a), (1.0, b));
    let sides = [
        (0, -1.0, square.west),
        (0, 1.0, square.east),
        (1, -1.0, square.south),
        (1, 1.0, square.north),
    ];
    for (axis, outwards, border) in sides {
        let past = |p: Place| (p[axis] - border) * outwards;
        if past(a) > 0.0 && past(b) > 0.0 {
            return None;
        }
        if past(a) > 0.0 || past(b) > 0.0 {
            let share = past(a) / (past(a) - past(b));
            let crossing = (share, crossing(a, b, axis, border));
            if past(a) > 0.0 && share > from.0 {
                from = crossing;
            } else if past(b) > 0.0 && share < to.0 {
                to = crossing;
            }
        }
    }
    (from.0 <= to.0).then_some((from.1, to.1, to.0 < 1.0))
}

/// Where the step from `a` to `b` crosses a border; both pieces beside it get the same place.
fn crossing(a: Place, b: Place, axis: usize, border: f32) -> Place {
    // From the same end whichever way the step goes.
    let (a, b) = if a[axis] <= b[axis] { (a, b) } else { (b, a) };
    let share = (border - a[axis]) / (b[axis] - a[axis]);
    let other = 1 - axis;
    let mut place = [border; 2];
    place[other] = a[other] + (b[other] - a[other]) * share;
    place
}

/// The part of an area in the square, none if they do not meet (Sutherland-Hodgman). One that
/// leaves and comes back stays one ring that runs along the border.
pub(super) fn area(rings: &[Vec<Place>], square: Square) -> Option<Vec<Vec<Place>>> {
    let mut parts = rings.iter().map(|ring| cut_ring(ring, square));
    let outer = parts.next().filter(|ring| ring.len() >= 3)?;
    let holes = parts.filter(|ring| ring.len() >= 3);
    Some(std::iter::once(outer).chain(holes).collect())
}

fn cut_ring(ring: &[Place], square: Square) -> Vec<Place> {
    let sides = [
        (0, -1.0, square.west),
        (0, 1.0, square.east),
        (1, -1.0, square.south),
        (1, 1.0, square.north),
    ];
    let mut ring = ring.to_vec();
    for (axis, outwards, border) in sides {
        let inside = |p: Place| (p[axis] - border) * outwards <= 0.0;
        let mut cut: Vec<Place> = Vec::with_capacity(ring.len());
        for (i, to) in ring.iter().enumerate() {
            let from = ring[(i + ring.len() - 1) % ring.len()];
            if inside(from) != inside(*to) {
                cut.push(crossing(from, *to, axis, border));
            }
            if inside(*to) {
                cut.push(*to);
            }
        }
        cut.dedup();
        while cut.len() > 1 && cut.first() == cut.last() {
            cut.pop();
        }
        ring = cut;
    }
    ring
}

/// Leaves out points of a line that are no further than `tolerance` from what stays
/// (Douglas-Peucker). Its ends and points on the square's border stay, so that pieces meet.
pub(super) fn simple_line(points: &[Place], tolerance: f32, square: Square) -> Vec<Place> {
    let ends = [0, points.len() - 1];
    let border = (0..points.len()).filter(|i| square.has_on_border(points[*i]));
    let mut fixed: Vec<usize> = ends.into_iter().chain(border).collect();
    fixed.sort_unstable();
    fixed.dedup();
    between(points, &fixed, tolerance)
}

/// The same for a ring; none if nothing is left of it.
pub(super) fn simple_ring(ring: &[Place], tolerance: f32, square: Square) -> Option<Vec<Place>> {
    let start = ring.iter().position(|p| square.has_on_border(*p));
    let mut open = ring.to_vec();
    open.rotate_left(start.unwrap_or(0));
    open.push(open[0]);
    let far = |a: &usize, b: &usize| {
        let from_start = |i: usize| (open[i][0] - open[0][0]).hypot(open[i][1] - open[0][1]);
        from_start(*a).total_cmp(&from_start(*b))
    };
    let farthest = (0..open.len()).max_by(far)?;
    let border = (0..open.len()).filter(|i| square.has_on_border(open[*i]));
    let mut fixed: Vec<usize> = [0, farthest, open.len() - 1]
        .into_iter()
        .chain(border)
        .collect();
    fixed.sort_unstable();
    fixed.dedup();
    let mut simple = between(&open, &fixed, tolerance);
    simple.pop();
    (simple.len() >= 3).then_some(simple)
}

/// The points between the fixed ones that matter, and the fixed ones.
fn between(points: &[Place], fixed: &[usize], tolerance: f32) -> Vec<Place> {
    let mut stays = vec![false; points.len()];
    for i in fixed {
        stays[*i] = true;
    }
    let mut open: Vec<(usize, usize)> = fixed.windows(2).map(|w| (w[0], w[1])).collect();
    while let Some((from, to)) = open.pop() {
        let off = |i: usize| distance(points[i], points[from], points[to]);
        let most = (from + 1..to).max_by(|a, b| off(*a).total_cmp(&off(*b)));
        if let Some(most) = most.filter(|i| off(*i) > tolerance) {
            stays[most] = true;
            open.extend([(from, most), (most, to)]);
        }
    }
    let kept = points.iter().zip(stays).filter(|(_, stays)| *stays);
    kept.map(|(p, _)| *p).collect()
}

/// How far `p` is from the line between two places.
fn distance(p: Place, a: Place, b: Place) -> f32 {
    let (along, to) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let length = along[0] * along[0] + along[1] * along[1];
    let share = if length > 0.0 {
        ((to[0] * along[0] + to[1] * along[1]) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (to[0] - along[0] * share).hypot(to[1] - along[1] * share)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: Square = Square {
        west: 0.0,
        south: 0.0,
        east: 10.0,
        north: 10.0,
    };

    fn size(rings: &[Vec<Place>]) -> f32 {
        let size = |ring: &Vec<Place>| {
            let next = ring.iter().cycle().skip(1);
            let twice: f32 = ring
                .iter()
                .zip(next)
                .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
                .sum();
            twice.abs() / 2.0
        };
        2.0 * rings.first().map_or(0.0, size) - rings.iter().map(size).sum::<f32>()
    }

    #[test]
    fn a_line_or_area_is_cut_at_the_border() {
        for (points, parts) in [
            (
                vec![[1.0, 1.0], [5.0, 9.0]],
                vec![vec![[1.0, 1.0], [5.0, 9.0]]],
            ),
            (vec![[11.0, 1.0], [15.0, 9.0]], vec![]),
            // Past a corner, with both ends beyond different sides.
            (vec![[-6.0, 5.0], [5.0, 16.0]], vec![]),
            (
                vec![[5.0, 5.0], [15.0, 5.0]],
                vec![vec![[5.0, 5.0], [10.0, 5.0]]],
            ),
            (
                vec![[-5.0, 0.0], [15.0, 10.0]],
                vec![vec![[0.0, 2.5], [10.0, 7.5]]],
            ),
            (
                vec![[5.0, 2.0], [15.0, 2.0], [15.0, 8.0], [5.0, 8.0], [5.0, 9.0]],
                vec![
                    vec![[5.0, 2.0], [10.0, 2.0]],
                    vec![[10.0, 8.0], [5.0, 8.0], [5.0, 9.0]],
                ],
            ),
            (
                vec![[10.0, 2.0], [10.0, 12.0]],
                vec![vec![[10.0, 2.0], [10.0, 10.0]]],
            ),
            // Touches the border in one point only.
            (vec![[10.0, 5.0], [15.0, 5.0]], vec![]),
        ] {
            assert_eq!(line(&points, SQUARE), parts, "{points:?}");
        }

        let round = |r: f32| {
            vec![
                [5.0 - r, 5.0 - r],
                [5.0 + r, 5.0 - r],
                [5.0 + r, 5.0 + r],
                [5.0 - r, 5.0 + r],
            ]
        };
        let beside = vec![[20.0, 0.0], [30.0, 0.0], [30.0, 10.0]];
        assert_eq!(area(&[beside], SQUARE), None);
        assert!((size(&area(&[round(100.0)], SQUARE).unwrap_or_default()) - 100.0).abs() < 0.01);
        // A `U` with a hole, across four squares.
        let shape = [
            vec![
                [1.0, 1.0],
                [19.0, 2.0],
                [18.0, 17.0],
                [12.0, 17.0],
                [11.0, 6.0],
                [9.0, 6.0],
                [8.0, 18.0],
                [2.0, 17.0],
            ],
            vec![[7.0, 2.0], [7.0, 4.0], [13.0, 4.0], [13.0, 2.5]],
        ];
        let mut sum = 0.0;
        for (west, south) in [(0.0, 0.0), (10.0, 0.0), (0.0, 10.0), (10.0, 10.0)] {
            let square = Square {
                west,
                south,
                east: west + 10.0,
                north: south + 10.0,
            };
            sum += size(&area(&shape, square).unwrap_or_default());
        }
        assert!((sum / size(&shape) - 1.0).abs() < 0.001, "{sum}");
    }

    #[test]
    fn simplifying_keeps_what_matters_and_the_border() {
        let points = [
            [1.0, 1.0],
            [3.0, 1.1],
            [5.0, 1.0],
            [5.0, 6.0],
            [10.0, 6.0],
            [10.0, 6.1],
            [10.0, 7.0],
        ];
        let simple = simple_line(&points, 0.5, SQUARE);
        let want = [
            [1.0, 1.0],
            [5.0, 1.0],
            [5.0, 6.0],
            [10.0, 6.0],
            [10.0, 6.1],
            [10.0, 7.0],
        ];
        assert_eq!(simple, want);

        let ring = [[2.0, 2.0], [5.0, 2.1], [8.0, 2.0], [8.0, 8.0], [2.0, 8.0]];
        let simple = simple_ring(&ring, 0.5, SQUARE).unwrap_or_default();
        assert_eq!(simple, [[2.0, 2.0], [8.0, 2.0], [8.0, 8.0], [2.0, 8.0]]);
        assert_eq!(
            simple_ring(&[[2.0, 2.0], [2.2, 2.0], [2.1, 2.2]], 0.5, SQUARE),
            None
        );
    }
}
