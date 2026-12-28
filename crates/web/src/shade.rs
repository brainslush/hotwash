//! The picture of the ground.

use crate::view::CELLS;
use crate::{Look, PieceHeights, PiecePlace};

/// How much a slope changes the light, and the least and most light.
const SLOPE: f32 = 0.55;
const LIGHT: (f32, f32) = (0.66, 1.34);

/// Paints a piece: 256 x 256 pixels of red, green, blue and alpha, north on top, one for each of
/// its samples but the last. What is not on the map is see-through. The light comes from the
/// north-west.
#[must_use]
pub fn paint(heights: &PieceHeights, place: &PiecePlace, look: Look) -> Vec<u8> {
    #[expect(clippy::cast_possible_truncation, reason = "a few metres")]
    let twice = 2.0 * place.sample_m() as f32;
    let metres = |col: usize, row: usize| f32::from(heights.at(col, row)) / 10.0;
    let [cols, rows] = place.samples;
    let mut picture = Vec::new();
    for row in (0..CELLS).rev() {
        for col in 0..CELLS {
            if col >= cols || row >= rows {
                picture.extend([0; 4]);
                continue;
            }
            let (x, y) = (col as usize + 1, row as usize + 1);
            let height = metres(x, y);
            let colour = if height < 0.0 {
                look.sea(-height)
            } else {
                let east = (metres(x + 1, y) - metres(x - 1, y)) / twice;
                let north = (metres(x, y + 1) - metres(x, y - 1)) / twice;
                let light = 1.0 + (east - north) * SLOPE;
                look.land(height, light.clamp(LIGHT.0, LIGHT.1))
            };
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a cast stops at 0 and 255"
            )]
            picture.extend(colour.map(|c| c as u8));
            picture.push(u8::MAX);
        }
    }
    picture
}
