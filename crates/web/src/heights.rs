//! The heights of a piece, as `docs/api.md`, "Heights", describes them.

/// Samples a side: 256 cells need 257, and one more on every side.
const SIDE: usize = 259;

/// A reply that is no piece of heights.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a piece of heights has {0} bytes, not {want}", want = SIDE * SIDE * 2)]
pub struct PieceError(usize);

/// The heights of a piece in decimetres.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceHeights(Vec<i16>);

impl PieceHeights {
    /// Reads the server's reply.
    ///
    /// # Errors
    /// [`PieceError`] when it has another length.
    pub fn parse(bytes: &[u8]) -> Result<Self, PieceError> {
        if bytes.len() != SIDE * SIDE * 2 {
            return Err(PieceError(bytes.len()));
        }
        let mut heights = Vec::with_capacity(SIDE * SIDE);
        for row in bytes.as_chunks::<{ SIDE * 2 }>().0 {
            let mut height = 0_i16;
            heights.extend(row.as_chunks().0.iter().map(|step| {
                height = height.wrapping_add(i16::from_le_bytes(*step));
                height
            }));
        }
        Ok(Self(heights))
    }

    /// The height of a sample, counted from the one before the piece's first in both directions:
    /// the piece begins at 1, 1.
    pub(crate) fn at(&self, col: usize, row: usize) -> i16 {
        self.0[row * SIDE + col]
    }

    /// The memory it takes in bytes.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.0.len() * size_of::<i16>()
    }
}
