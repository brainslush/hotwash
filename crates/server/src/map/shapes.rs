//! The shapes of a piece as rows.

use std::sync::Arc;

use arrow_array::builder::{
    BooleanBuilder, Float32Builder, ListBuilder, StringBuilder, UInt32Builder,
};
use arrow_array::{ArrayRef, RecordBatch};
use arrow_schema::ArrowError;
use hotwash_store::{
    Area, Building, Forest, Map, Place, PlaceKind, Road, RoadClass, Rock, RockArea, Shape,
    StoreError, Wall, Water,
};

use super::cut::{self, Square};
use super::{forest, Grid, Piece, CELLS};

/// The level with buildings and walls, the highest with tracks and paths, and that with rocks.
const BUILDINGS: u8 = 0;
const TRACKS: u8 = 1;
const ROCKS: u8 = 2;
/// How far beyond a piece forest is read, in samples: more than two of the forest's cells.
const FOREST_AROUND: f32 = 64.0;

/// Why there are no shapes.
#[derive(Debug, thiserror::Error)]
pub(crate) enum NoShapes {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Rows(#[from] ArrowError),
}

/// Rows as in `docs/api.md`, "Shapes".
#[derive(Default)]
struct Rows {
    kind: StringBuilder,
    whole: BooleanBuilder,
    class: StringBuilder,
    width: Float32Builder,
    name: StringBuilder,
    points: ListBuilder<Float32Builder>,
    rings: ListBuilder<UInt32Builder>,
}

/// What a row says beside its shape.
#[derive(Clone, Copy)]
struct About<'a> {
    kind: &'static str,
    class: &'a str,
    width_m: f32,
    name: &'a str,
}

impl About<'_> {
    fn kind(kind: &'static str) -> Self {
        Self {
            kind,
            class: "",
            width_m: 0.0,
            name: "",
        }
    }
}

impl Rows {
    fn add(&mut self, about: About, whole: bool, shape: &Shape) {
        self.kind.append_value(about.kind);
        self.whole.append_value(whole);
        self.class.append_value(about.class);
        self.width.append_value(about.width_m);
        self.name.append_value(about.name);
        let (lines, closed): (&[Vec<[f32; 2]>], bool) = match shape {
            Shape::Point(place) => {
                self.points.values().append_slice(place);
                (&[], false)
            }
            Shape::Line(line) => (std::slice::from_ref(line), false),
            Shape::Area(rings) => (rings, true),
        };
        let mut first = 0;
        for line in lines {
            self.points.values().append_slice(line.as_flattened());
            if closed {
                self.rings.values().append_value(first);
            }
            first += u32::try_from(line.len()).unwrap_or(u32::MAX);
        }
        self.points.append(true);
        self.rings.append(true);
    }

    fn finish(mut self) -> Result<RecordBatch, ArrowError> {
        let columns: [(&str, ArrayRef); 7] = [
            ("kind", Arc::new(self.kind.finish())),
            ("whole", Arc::new(self.whole.finish())),
            ("class", Arc::new(self.class.finish())),
            ("width", Arc::new(self.width.finish())),
            ("name", Arc::new(self.name.finish())),
            ("points", Arc::new(self.points.finish())),
            ("rings", Arc::new(self.rings.finish())),
        ];
        RecordBatch::try_from_iter(columns)
    }
}

/// A piece of a map that shapes are taken into.
struct Cutter {
    square: Square,
    /// How far a simplified shape may be off, 0 to leave it as it is.
    tolerance: f32,
    rows: Rows,
}

impl Cutter {
    /// Adds what of the shape is in the piece, simplified.
    fn add(&mut self, about: About, shape: &Shape) {
        match shape {
            Shape::Point(_) => self.rows.add(about, true, shape),
            Shape::Line(points) => {
                for mut part in cut::line(points, self.square) {
                    if self.tolerance > 0.0 {
                        part = cut::simple_line(&part, self.tolerance, self.square);
                    }
                    self.rows.add(about, false, &Shape::Line(part));
                }
            }
            Shape::Area(rings) => {
                let Some(mut rings) = cut::area(rings, self.square) else {
                    return;
                };
                if self.tolerance > 0.0 {
                    let mut simple = rings
                        .iter()
                        .map(|ring| cut::simple_ring(ring, self.tolerance, self.square));
                    // Without its outer ring there is no area.
                    let Some(Some(outer)) = simple.next() else {
                        return;
                    };
                    rings = std::iter::once(outer).chain(simple.flatten()).collect();
                }
                self.rows.add(about, false, &Shape::Area(rings));
            }
        }
    }
}

/// The length of a cell of the level in metres.
fn cell_m(grid: Grid, level: u8) -> f32 {
    grid.spacing_m * 2_f32.powi(i32::from(level))
}

fn square(grid: Grid, piece: Piece) -> Square {
    let side = f64::from(CELLS) * f64::from(cell_m(grid, piece.level));
    #[expect(clippy::cast_possible_truncation, reason = "places are 32 bits wide")]
    let at = |n: u32| (f64::from(n) * side) as f32;
    Square {
        west: at(piece.x),
        south: at(piece.y),
        east: at(piece.x + 1),
        north: at(piece.y + 1),
    }
}

fn area(square: Square, around_m: f32) -> Result<Area, StoreError> {
    Ok(Area::new(
        square.west - around_m,
        square.south - around_m,
        square.east + around_m,
        square.north + around_m,
    )?)
}

/// The shapes of a piece the map has.
pub(super) fn shapes(map: &Map, grid: Grid, piece: Piece) -> Result<RecordBatch, NoShapes> {
    let (square, level) = (square(grid, piece), piece.level);
    let sample_m = cell_m(grid, level);
    let here = area(square, 0.0)?;
    let mut piece = Cutter {
        square,
        tolerance: if level == 0 { 0.0 } else { sample_m / 2.0 },
        rows: Rows::default(),
    };

    let cells: Vec<Forest> = map.shapes(&area(square, FOREST_AROUND * sample_m)?)?;
    for outline in forest::outlines(&cells) {
        piece.add(About::kind("forest"), &Shape::Area(outline));
    }
    for water in map.shapes::<Water>(&here)? {
        piece.add(About::kind("water"), &water.shape);
    }
    for road in map.shapes::<Road>(&here)? {
        let class = match road.class {
            RoadClass::Main => "main",
            RoadClass::Track if level <= TRACKS => "track",
            RoadClass::Path if level <= TRACKS => "path",
            RoadClass::Track | RoadClass::Path => continue,
        };
        let about = About {
            class,
            width_m: road.width_m,
            ..About::kind("road")
        };
        piece.add(about, &road.shape);
    }
    let places: Vec<Place> = map.shapes(&here)?;
    for place in &places {
        let class = match place.kind {
            PlaceKind::Runway => "runway",
            PlaceKind::TaxiIn | PlaceKind::TaxiOff => "taxi",
            PlaceKind::Bridge => "bridge",
            PlaceKind::Location | PlaceKind::Icon => continue,
        };
        if !matches!(place.shape, Shape::Point(_)) {
            let about = About {
                class,
                ..About::kind("road")
            };
            piece.add(about, &place.shape);
        }
    }

    let mut rows = piece.rows;
    if level == BUILDINGS {
        for building in map.shapes::<Building>(&here)? {
            rows.add(About::kind("building"), true, &building.shape);
        }
        for wall in map.shapes::<Wall>(&here)? {
            let about = About {
                width_m: wall.width_m,
                ..About::kind("wall")
            };
            rows.add(about, true, &wall.shape);
        }
    }
    if level <= ROCKS {
        for rock in map.shapes::<RockArea>(&here)? {
            if longer_side(&rock.shape) >= sample_m {
                rows.add(About::kind("rock"), true, &rock.shape);
            }
        }
    }
    for place in &places {
        if place.kind == PlaceKind::Location && !place.name.is_empty() {
            let about = About {
                class: &place.detail,
                name: &place.name,
                ..About::kind("place")
            };
            rows.add(about, true, &place.shape);
        }
    }
    Ok(rows.finish()?)
}

/// The exact rock outlines in a piece.
pub(super) fn rocks(map: &Map, grid: Grid, piece: Piece) -> Result<RecordBatch, NoShapes> {
    let mut rows = Rows::default();
    for rock in map.shapes::<Rock>(&area(square(grid, piece), 0.0)?)? {
        rows.add(About::kind("rock"), true, &rock.shape);
    }
    Ok(rows.finish()?)
}

fn longer_side(shape: &Shape) -> f32 {
    let Shape::Area(rings) = shape else {
        return 0.0;
    };
    let side = |axis: usize| {
        let along = rings.iter().flatten().map(|p| p[axis]);
        let ends = along.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        ends.1 - ends.0
    };
    side(0).max(side(1))
}
