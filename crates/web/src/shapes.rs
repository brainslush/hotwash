//! The shapes of the map, as `docs/api.md`, "Shapes", describes them.

use std::collections::HashSet;
use std::io::Cursor;

use arrow_array::cast::AsArray;
use arrow_array::types::{Float32Type, UInt32Type};
use arrow_array::RecordBatch;
use arrow_ipc::reader::StreamReader;

/// A reply that is no shapes.
#[derive(Debug, thiserror::Error)]
pub enum ShapesError {
    /// No Arrow stream, or a broken one.
    #[error(transparent)]
    Stream(#[from] arrow_schema::ArrowError),
    /// A column is not there or of another type.
    #[error("the shapes have no column {0:?} as it should be")]
    Column(&'static str),
    /// Points or rings that make no shape.
    #[error("the shapes have points or rings that do not fit")]
    Points,
}

/// What a shape is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "the kinds name themselves")]
pub enum ShapeKind {
    Forest,
    Water,
    Road,
    Building,
    Wall,
    Rock,
    Place,
}

impl ShapeKind {
    fn of(word: &str) -> Option<Self> {
        Some(match word {
            "forest" => Self::Forest,
            "water" => Self::Water,
            "road" => Self::Road,
            "building" => Self::Building,
            "wall" => Self::Wall,
            "rock" => Self::Rock,
            "place" => Self::Place,
            // A newer server may know more.
            _ => return None,
        })
    }
}

/// One shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    /// What it is.
    pub kind: ShapeKind,
    /// Whether every piece it touches has it.
    pub whole: bool,
    /// A road's class or a place's word in the game.
    pub class: String,
    /// Metres, 0 when it has none.
    pub width_m: f32,
    /// A place's name.
    pub name: String,
    /// East and north in metres.
    pub points: Vec<[f32; 2]>,
    /// Of an area, the first point of each ring; empty for a line or a place.
    pub rings: Vec<u32>,
}

/// The shapes of a piece.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shapes(Vec<Shape>);

impl Shapes {
    /// Reads the server's reply. Kinds this program does not know are left out.
    ///
    /// # Errors
    /// [`ShapesError`] when it is not what `docs/api.md` describes.
    pub fn parse(bytes: &[u8]) -> Result<Self, ShapesError> {
        let mut shapes = Vec::new();
        for rows in StreamReader::try_new(Cursor::new(bytes), None)? {
            read(&rows?, &mut shapes)?;
        }
        Ok(Self(shapes))
    }

    /// The shapes.
    #[must_use]
    pub fn all(&self) -> &[Shape] {
        &self.0
    }

    /// About how much memory they take in bytes.
    #[must_use]
    pub fn bytes(&self) -> usize {
        let one = |s: &Shape| size_of::<Shape>() + s.points.len() * 8 + s.rings.len() * 4;
        self.0.iter().map(one).sum()
    }

    /// Everything in some pieces, a shape that is in more than one of them once. With `rocks`,
    /// the exact outlines, those are taken instead of the large rocks in the pieces.
    #[must_use]
    pub fn join<'a>(
        pieces: impl IntoIterator<Item = &'a Shapes>,
        rocks: Option<Vec<&'a Shapes>>,
    ) -> Self {
        let exact = rocks.is_some();
        let pieces = pieces.into_iter().flat_map(Self::all);
        let pieces = pieces.filter(|shape| !(exact && shape.kind == ShapeKind::Rock));
        let rocks = rocks.into_iter().flatten().flat_map(Self::all);
        let mut seen = HashSet::new();
        let first = |shape: &&'a Shape| {
            let points = shape.points.iter().map(|p| p.map(f32::to_bits));
            !shape.whole || seen.insert((shape.kind, &shape.name, points.collect::<Vec<_>>()))
        };
        Self(pieces.chain(rocks).filter(first).cloned().collect())
    }
}

fn read(rows: &RecordBatch, shapes: &mut Vec<Shape>) -> Result<(), ShapesError> {
    let column = |name: &'static str| {
        let column = rows.column_by_name(name);
        column.ok_or(ShapesError::Column(name))
    };
    let text = |name| {
        let column = column(name)?.as_string_opt::<i32>();
        column.ok_or(ShapesError::Column(name))
    };
    let list = |name| {
        let column = column(name)?.as_list_opt::<i32>();
        column.ok_or(ShapesError::Column(name))
    };
    let (kinds, classes, names) = (text("kind")?, text("class")?, text("name")?);
    let whole = column("whole")?.as_boolean_opt();
    let whole = whole.ok_or(ShapesError::Column("whole"))?;
    let widths = column("width")?.as_primitive_opt::<Float32Type>();
    let widths = widths.ok_or(ShapesError::Column("width"))?;
    let (points, rings) = (list("points")?, list("rings")?);

    for row in 0..rows.num_rows() {
        let Some(kind) = ShapeKind::of(kinds.value(row)) else {
            continue;
        };
        let numbers = points.value(row);
        let numbers = numbers.as_primitive_opt::<Float32Type>();
        let numbers = numbers.ok_or(ShapesError::Column("points"))?;
        let (places, rest) = numbers.values().as_chunks::<2>();
        let starts = rings.value(row);
        let starts = starts.as_primitive_opt::<UInt32Type>();
        let starts = starts.ok_or(ShapesError::Column("rings"))?.values();
        // Each ring has three points or more.
        let end = u32::try_from(places.len()).map_err(|_| ShapesError::Points)?;
        let mut ends = starts.iter().skip(1).copied().chain([end]);
        let fits = starts.first().is_none_or(|first| *first == 0)
            && starts
                .iter()
                .all(|from| ends.next().is_some_and(|to| to >= from.saturating_add(3)));
        let finite = places.iter().flatten().all(|v| v.is_finite());
        if !rest.is_empty() || places.is_empty() || !fits || !finite {
            return Err(ShapesError::Points);
        }
        shapes.push(Shape {
            kind,
            whole: whole.value(row),
            class: classes.value(row).to_owned(),
            width_m: widths.value(row),
            name: names.value(row).to_owned(),
            points: places.to_vec(),
            rings: starts.to_vec(),
        });
    }
    Ok(())
}
