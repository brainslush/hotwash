//! Contour lines.

use crate::{PieceHeights, PiecePlace};

/// Every so many lines, one is stronger.
const STRONG: i32 = 5;

/// Metres between contour lines at a zoom.
#[must_use]
pub fn contour_step(metres_per_pixel: f64) -> u16 {
    const STEPS: [(f64, u16); 5] = [(0.6, 2), (2.0, 5), (4.5, 10), (9.0, 20), (20.0, 50)];
    let step = STEPS.iter().find(|(below, _)| metres_per_pixel < *below);
    step.map_or(100, |(_, step)| *step)
}

/// Contour lines as loose bits: east and north of one end, then of the other, in metres.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contours {
    /// The usual lines.
    pub thin: Vec<f32>,
    /// Every fifth line.
    pub strong: Vec<f32>,
    /// Where the height is 0.
    pub coast: Vec<f32>,
}

/// Works out the contour lines of a piece, none of them below the sea. Lines of neighbouring
/// pieces meet at the border.
#[must_use]
pub fn contours(heights: &PieceHeights, place: &PiecePlace, step_m: u16) -> Contours {
    let step = i32::from(step_m.max(1)) * 10;
    let sample_m = place.sample_m();
    let mut lines = Contours::default();
    let [cols, rows] = place.samples;
    for row in 1..rows {
        for col in 1..cols {
            // Against the clock from the south-west; the piece begins at 1, 1.
            let corners = [
                (col, row),
                (col + 1, row),
                (col + 1, row + 1),
                (col, row + 1),
            ];
            let height = |(c, r): (u32, u32)| i32::from(heights.at(c as usize, r as usize));
            let found = corners.map(height);
            let lowest = found.into_iter().fold(i32::MAX, i32::min);
            let highest = found.into_iter().fold(i32::MIN, i32::max);
            let mut line = (lowest.div_euclid(step) + 1).max(0) * step;
            while line <= highest {
                let to = if line == 0 {
                    &mut lines.coast
                } else if line % (step * STRONG) == 0 {
                    &mut lines.strong
                } else {
                    &mut lines.thin
                };
                for k in 0..4 {
                    let (a, b) = (found[k], found[(k + 1) % 4]);
                    if (a >= line) != (b >= line) {
                        let (from, next) = (corners[k], corners[(k + 1) % 4]);
                        let share = f64::from(line - a) / f64::from(b - a);
                        let along = |from: u32, to: u32| {
                            let (from, to) = (f64::from(from) - 1.0, f64::from(to) - 1.0);
                            (from + (to - from) * share) * sample_m
                        };
                        let end = [
                            place.west + along(from.0, next.0),
                            place.south + along(from.1, next.1),
                        ];
                        #[expect(clippy::cast_possible_truncation, reason = "drawn in 32 bits")]
                        to.extend(end.map(|v| v as f32));
                    }
                }
                line += step;
            }
        }
    }
    lines
}
