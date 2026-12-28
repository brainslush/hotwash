//! The heights of a piece.

use hotwash_store::Heights;

use super::{Grid, Piece, CELLS};

/// The heights of a map in decimetres, half the memory of the metres in the pack.
pub(crate) struct Ground {
    pub(super) grid: Grid,
    samples: Vec<i16>,
}

impl Ground {
    pub(super) fn new(heights: &Heights) -> Self {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a cast stops at the largest number, 3.2 km"
        )]
        let decimetres = |metres: &f32| (metres * 10.0).round() as i16;
        Self {
            grid: Grid {
                cols: heights.cols(),
                rows: heights.rows(),
                spacing_m: heights.spacing_m(),
            },
            samples: heights.samples().iter().map(decimetres).collect(),
        }
    }

    pub(crate) fn bytes(&self) -> usize {
        self.samples.len() * size_of::<i16>()
    }

    /// The samples from -1 to 257 each way, so that a piece meets its neighbour and can be
    /// shaded up to its border. Each is the difference to the one before in its row.
    pub(super) fn piece(&self, piece: Piece) -> Vec<u8> {
        let along = |n: u32, len: u32| {
            (0..CELLS + 3).map(move |i| {
                let at = (u64::from(n * CELLS + i) << piece.level).saturating_sub(1 << piece.level);
                usize::try_from(at.min(u64::from(len - 1))).unwrap_or(usize::MAX)
            })
        };
        let cols = usize::try_from(self.grid.cols).unwrap_or(usize::MAX);
        let mut out = Vec::new();
        for row in along(piece.y, self.grid.rows) {
            let mut before = 0_i16;
            for col in along(piece.x, self.grid.cols) {
                let height = self.samples[row * cols + col];
                out.extend(height.wrapping_sub(before).to_le_bytes());
                before = height;
            }
        }
        out
    }
}
