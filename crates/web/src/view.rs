//! What of a map a view needs. The pieces are those of `docs/api.md`, "Maps".

/// Cells of a piece, each side.
pub(crate) const CELLS: u32 = 256;
/// How much wider than a pixel a sample may get before the next finer level is taken.
const WIDER: f64 = 1.125;
/// More levels than any map has.
const MAX_LEVELS: u8 = 24;

/// Where one looks: the place in the middle and how much of the map is seen. A phone and a large
/// screen with the same camera show about the same.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// East and north in metres.
    pub middle: [f64; 2],
    /// Metres across the shorter side of the screen.
    pub wide_m: f64,
}

/// The size of the map on the screen in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    /// From left to right.
    pub width: f64,
    /// From top to bottom.
    pub height: f64,
}

impl Camera {
    /// How many metres a pixel shows.
    #[must_use]
    pub fn metres_per_pixel(&self, on: Screen) -> f64 {
        self.wide_m / on.width.min(on.height).max(1.0)
    }
}

/// Whether a view shows the exact outlines of rocks instead of the large rocks only.
#[must_use]
pub fn exact_rocks(metres_per_pixel: f64) -> bool {
    metres_per_pixel < 1.0
}

/// A piece of the map, counted from the south-west corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PieceId {
    /// 0 is the finest, each further one has half as many samples a side.
    pub level: u8,
    /// From the west.
    pub x: u32,
    /// From the south.
    pub y: u32,
}

/// Where a piece lies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PiecePlace {
    /// Its west border in metres.
    pub west: f64,
    /// Its south border in metres.
    pub south: f64,
    /// Its side in metres.
    pub side_m: f64,
    /// How many of its 257 samples from west to east and from south to north lie on the map.
    pub samples: [u32; 2],
}

impl PiecePlace {
    /// Metres between two samples.
    #[must_use]
    pub fn sample_m(&self) -> f64 {
        self.side_m / f64::from(CELLS)
    }
}

/// A map cannot have this size, spacing or number of levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("no map has this size, spacing or number of levels")]
pub struct GridError;

/// How a map is cut into pieces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    /// Samples a side in level 0.
    samples: u32,
    spacing_m: f64,
    levels: u8,
}

impl Grid {
    /// Takes the numbers of the map's details.
    ///
    /// # Errors
    /// [`GridError`] for numbers that no map has.
    pub fn new(size_m: f64, spacing_m: f64, levels: u8) -> Result<Self, GridError> {
        let samples = (size_m / spacing_m).round();
        let all = spacing_m > 0.0 && (1.0..=f64::from(CELLS << 16)).contains(&samples);
        if !all || !(1..=MAX_LEVELS).contains(&levels) {
            return Err(GridError);
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "checked above"
        )]
        let samples = samples as u32;
        Ok(Self {
            samples,
            spacing_m,
            levels,
        })
    }

    /// The side of the map in metres.
    #[must_use]
    pub fn size_m(&self) -> f64 {
        f64::from(self.samples) * self.spacing_m
    }

    /// The level whose samples are about a pixel wide, or the coarsest.
    #[must_use]
    pub fn level(&self, metres_per_pixel: f64) -> u8 {
        let fine = |level: &u8| self.sample_m(*level) * WIDER >= metres_per_pixel;
        (0..self.levels).find(fine).unwrap_or(self.levels - 1)
    }

    /// The pieces that cover the view in the level that fits it, the middle first.
    #[must_use]
    pub fn in_view(&self, camera: Camera, on: Screen) -> Vec<PieceId> {
        let metres_per_pixel = camera.metres_per_pixel(on);
        self.around(camera, on, self.level(metres_per_pixel))
    }

    /// The pieces of one level that cover the view, the middle first.
    #[must_use]
    pub fn around(&self, camera: Camera, on: Screen, level: u8) -> Vec<PieceId> {
        let metres_per_pixel = camera.metres_per_pixel(on);
        let side = self.sample_m(level) * f64::from(CELLS);
        let last = (self.samples - 1) / (CELLS << level);
        let along = |middle: f64, pixels: f64| {
            let half = pixels * metres_per_pixel / 2.0;
            let (from, to) = ((middle - half) / side, (middle + half) / side);
            // Also none if one is not a number.
            let seen = from.is_finite() && to >= 0.0 && from < f64::from(last + 1);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a cast stops at 0 and at the largest number"
            )]
            let (from, to) = (from as u32, (to as u32).min(last));
            if seen {
                from..to + 1
            } else {
                0..0
            }
        };
        let (columns, rows) = (
            along(camera.middle[0], on.width),
            along(camera.middle[1], on.height),
        );
        let mut pieces: Vec<PieceId> = rows
            .flat_map(|y| columns.clone().map(move |x| PieceId { level, x, y }))
            .collect();
        let from_middle = |piece: &PieceId| {
            let place = self.place(*piece);
            let [x, y] = camera.middle;
            let half = place.side_m / 2.0;
            (place.west + half - x).hypot(place.south + half - y)
        };
        pieces.sort_by(|a, b| from_middle(a).total_cmp(&from_middle(b)));
        pieces
    }

    /// The piece that is the whole map.
    #[must_use]
    pub fn whole(&self) -> PieceId {
        PieceId {
            level: self.levels - 1,
            x: 0,
            y: 0,
        }
    }

    /// Where a piece lies.
    #[must_use]
    pub fn place(&self, piece: PieceId) -> PiecePlace {
        let side_m = self.sample_m(piece.level) * f64::from(CELLS);
        let samples = |n: u32| {
            let before = (u64::from(n) * u64::from(CELLS)) << piece.level;
            let left = u64::from(self.samples).saturating_sub(before);
            let here = left.div_ceil(1 << piece.level).min(u64::from(CELLS) + 1);
            u32::try_from(here).unwrap_or(CELLS + 1)
        };
        PiecePlace {
            west: f64::from(piece.x) * side_m,
            south: f64::from(piece.y) * side_m,
            side_m,
            samples: [samples(piece.x), samples(piece.y)],
        }
    }

    fn sample_m(&self, level: u8) -> f64 {
        self.spacing_m * f64::from(1_u32 << level)
    }
}
