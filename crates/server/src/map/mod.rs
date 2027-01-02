//! Map packs cut into pieces.
//!
//! Level 0 has the grid of the heights itself, each level above it half as many samples a side. A
//! piece is 256 cells a side in the grid of its level, counted from the south-west corner.

mod cut;
mod forest;
mod heights;
mod shapes;

use std::sync::Arc;

use arrow_array::RecordBatch;
use hotwash_store::{Map, SharedPart, StoreError};
use serde::Serialize;

pub(crate) use heights::Ground;
pub(crate) use shapes::NoShapes;

/// Cells of a piece, each side.
const CELLS: u32 = 256;
/// Metres between samples for a map without heights.
const SPACING_M: f32 = 4.0;
/// The parts that are served.
pub(crate) const PARTS: [SharedPart; 9] = [
    SharedPart::Heights,
    SharedPart::Roads,
    SharedPart::Forest,
    SharedPart::Water,
    SharedPart::Buildings,
    SharedPart::Walls,
    SharedPart::Rocks,
    SharedPart::RockAreas,
    SharedPart::Places,
];

/// The place of a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Piece {
    pub(crate) level: u8,
    pub(crate) x: u32,
    pub(crate) y: u32,
}

/// The grid that pieces are cut by.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Grid {
    cols: u32,
    rows: u32,
    spacing_m: f32,
}

impl Grid {
    /// How many levels there are: in the highest the map is one piece.
    pub(crate) fn levels(self) -> u8 {
        let side = self.cols.max(self.rows);
        (1..=24)
            .find(|levels| side <= CELLS << (levels - 1))
            .unwrap_or(24)
    }

    /// Whether the piece begins inside the map.
    pub(crate) fn has(self, piece: Piece) -> bool {
        let begins = |n: u32| u64::from(n) * u64::from(CELLS << piece.level);
        piece.level < self.levels()
            && begins(piece.x) < u64::from(self.cols)
            && begins(piece.y) < u64::from(self.rows)
    }
}

/// A map, with what of it is kept in memory.
pub(crate) struct Opened {
    pub(crate) map: Map,
    /// None for a map without heights.
    ground: Option<Arc<Ground>>,
    pub(crate) grid: Grid,
}

impl Opened {
    pub(crate) fn new(map: Map, ground: Option<Arc<Ground>>) -> Self {
        let grid = ground.as_ref().map_or_else(
            || {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a terrain's side is over 0, and a cast stops at the largest number"
                )]
                let side = (map.terrain().size_m() / SPACING_M).ceil() as u32;
                Grid {
                    cols: side,
                    rows: side,
                    spacing_m: SPACING_M,
                }
            },
            |ground| ground.grid,
        );
        Self { map, ground, grid }
    }

    /// The heights of a piece, if the map has it and heights.
    pub(crate) fn heights(&self, piece: Piece) -> Option<Vec<u8>> {
        let ground = self.ground.as_ref().filter(|_| self.grid.has(piece))?;
        Some(ground.piece(piece))
    }

    /// The shapes of a piece.
    pub(crate) fn shapes(&self, piece: Piece) -> Result<RecordBatch, NoShapes> {
        shapes::shapes(&self.map, self.grid, piece)
    }

    /// The exact rock outlines of a piece of level 0.
    pub(crate) fn rocks(&self, piece: Piece) -> Result<RecordBatch, NoShapes> {
        shapes::rocks(&self.map, self.grid, piece)
    }
}

/// Reads the heights of a map.
pub(crate) fn ground(map: &Map) -> Result<Option<Arc<Ground>>, StoreError> {
    let heights = map.heights()?;
    Ok(heights.map(|heights| Arc::new(Ground::new(&heights))))
}

#[derive(Serialize)]
pub(crate) struct Versions {
    pub(crate) versions: Vec<String>,
}

#[derive(Serialize)]
pub(crate) struct MapDetails {
    terrain: String,
    version: String,
    name: String,
    size_m: f32,
    spacing_m: f32,
    levels: u8,
    parts: Vec<String>,
    rev: String,
}

impl MapDetails {
    pub(crate) fn new(opened: &Opened, rev: String) -> Self {
        let terrain = opened.map.terrain();
        let parts = PARTS.into_iter().filter(|part| opened.map.has(*part));
        Self {
            terrain: terrain.name().to_string(),
            version: terrain.version().to_string(),
            name: terrain.display_name().to_owned(),
            size_m: terrain.size_m(),
            spacing_m: opened.grid.spacing_m,
            levels: opened.grid.levels(),
            parts: parts.map(|part| part.key().name().to_owned()).collect(),
            rev,
        }
    }
}
