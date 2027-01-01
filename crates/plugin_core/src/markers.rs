//! The markers of the map, each from its creation to its deletion.

use std::cell::RefCell;
use std::collections::BTreeMap;

use hotwash_plugin_api::arrow_array::cast::AsArray;
use hotwash_plugin_api::arrow_array::types::{Float32Type, Int64Type};
use hotwash_plugin_api::arrow_array::Array;
use hotwash_plugin_api::{
    Area, AreaShape, Areas, Batch, Fill, Label, Labels, LayerError, Line, Lines, MarkerColour,
    Point, Points, Share, Side, TableError, Tables, Tone,
};

use crate::roster::{at, Since};

/// The radius of an icon in pixels.
const ICON_PX: f32 = 5.0;
/// Corners of an ellipse.
const CORNERS: u8 = 48;
/// How strongly an area shows that is not see-through in the game.
const AREA: f32 = 0.6;
/// The same for a hatched one, since hatching is drawn as an even fill.
const HATCHED: f32 = 0.3;

/// What a marker looks like.
#[derive(Debug)]
struct Marker {
    tone: Tone,
    shape: Shape,
    /// How strongly it shows, for an area with its fill.
    strength: Share,
}

#[derive(Debug)]
enum Shape {
    Icon { place: [f32; 3], text: String },
    Area(Vec<[f32; 2]>, Fill),
    Line(Vec<[f32; 3]>),
}

/// All markers by name; none while one is deleted or cannot be drawn.
#[derive(Debug)]
pub(crate) struct Markers {
    all: BTreeMap<String, Since<Option<Marker>>>,
    /// When any of them changes, in order.
    changes: Vec<i64>,
    kept: RefCell<Option<Kept>>,
}

/// The layers as they were last made: a mission has hundreds of markers, and most never change.
#[derive(Debug)]
struct Kept {
    /// How many changes there were.
    after: usize,
    metres_per_pixel: f32,
    drawn: Drawn,
}

/// What the markers look like at a time.
#[derive(Debug, Clone)]
pub(crate) struct Drawn {
    pub(crate) areas: Areas,
    pub(crate) lines: Lines,
    pub(crate) icons: Points,
    pub(crate) texts: Labels,
}

impl Drawn {
    /// Nothing, for while they are switched off.
    pub(crate) fn none() -> Result<Self, LayerError> {
        Ok(Self {
            areas: areas(Vec::new())?,
            lines: lines(Vec::new())?,
            icons: icons(Vec::new())?,
            texts: texts(Vec::new())?,
        })
    }
}

fn areas(all: Vec<Area>) -> Result<Areas, LayerError> {
    Areas::new("areas", all)
}

fn lines(all: Vec<Line>) -> Result<Lines, LayerError> {
    Lines::new("marker-lines", all)
}

fn icons(all: Vec<Point>) -> Result<Points, LayerError> {
    Points::new("icons", all)
}

fn texts(all: Vec<Label>) -> Result<Labels, LayerError> {
    Labels::new("marker-texts", all)
}

/// The numbers of a marker's row.
struct Row<'a> {
    kind: &'a str,
    text: &'a str,
    size: [f32; 2],
    direction: f32,
    place: [f32; 2],
    line: Vec<f32>,
    fill: Fill,
}

impl Row<'_> {
    /// None for a marker that shows nothing in the game or has numbers that are none.
    fn shape(self, shape: &str) -> Option<Shape> {
        let [x, y] = self.place;
        let numbers = [x, y, self.size[0], self.size[1], self.direction];
        if !numbers.iter().chain(&self.line).all(|n| n.is_finite()) {
            return None;
        }
        match shape {
            "ICON" => {
                let is_shown = !self.kind.is_empty() && !self.kind.eq_ignore_ascii_case("Empty");
                is_shown.then(|| Shape::Icon {
                    place: [x, y, 0.0],
                    text: self.text.to_owned(),
                })
            }
            "RECTANGLE" => self.area(&[[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]),
            "ELLIPSE" => {
                let corner = |i| f32::from(i) / f32::from(CORNERS) * std::f32::consts::TAU;
                let round = (0..CORNERS).map(|i| corner(i).sin_cos().into());
                self.area(&round.collect::<Vec<[f32; 2]>>())
            }
            "POLYLINE" => {
                let points = self
                    .line
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|p| [p[0], p[1], 0.0]);
                let points: Vec<[f32; 3]> = points.collect();
                (points.len() >= 2).then_some(Shape::Line(points))
            }
            _ => None,
        }
    }

    /// An outline given in half axes, turned clockwise.
    fn area(&self, outline: &[[f32; 2]]) -> Option<Shape> {
        let (sin, cos) = self.direction.to_radians().sin_cos();
        let corner = |[east, north]: &[f32; 2]| {
            let (east, north) = (east * self.size[0], north * self.size[1]);
            [
                self.place[0] + east * cos + north * sin,
                self.place[1] - east * sin + north * cos,
            ]
        };
        let has_size = self.size.iter().all(|half| *half > 0.0);
        let corners: Vec<[f32; 2]> = outline.iter().map(corner).collect();
        // Huge numbers have corners that are none.
        let can_be_drawn = corners.iter().flatten().all(|n| n.is_finite());
        (has_size && can_be_drawn).then_some(Shape::Area(corners, self.fill))
    }
}

/// What a `markerBrush` draws of an area, and how strongly. One that nobody recorded or knows shows
/// its inside and its edge.
fn fill(brush: Option<&str>) -> (Fill, f32) {
    match brush.unwrap_or_default().to_ascii_lowercase().as_str() {
        "solid" | "solidfull" => (Fill::Inside, AREA),
        "border" => (Fill::Edge, AREA),
        "horizontal" | "vertical" | "grid" | "fdiagonal" | "bdiagonal" | "diaggrid" | "cross" => {
            (Fill::Both, HATCHED)
        }
        _ => (Fill::Both, AREA),
    }
}

/// Whether the run says of every marker how transparent it is. If not, one that the mission hides
/// would show.
pub(crate) fn is_alpha_known(whole: &Tables) -> bool {
    let Ok(table) = whole.table("core.marker") else {
        return false;
    };
    let is_known = |batch: Batch<'_>| {
        let alpha = batch.numbers::<Float32Type>("alpha");
        alpha.is_ok_and(|alpha| alpha.null_count() == 0)
    };
    table.batches().all(is_known)
}

/// A colour of the game's `CfgMarkerColors`. `Default` is that of the icon, which nobody
/// recorded.
fn tone(colour: &str) -> Tone {
    let colour = colour.to_ascii_lowercase();
    match colour.strip_prefix("color").unwrap_or(&colour) {
        "black" => Tone::Marker(MarkerColour::Black),
        "grey" => Tone::Marker(MarkerColour::Grey),
        "red" => Tone::Marker(MarkerColour::Red),
        "brown" => Tone::Marker(MarkerColour::Brown),
        "orange" => Tone::Marker(MarkerColour::Orange),
        "yellow" => Tone::Marker(MarkerColour::Yellow),
        "khaki" => Tone::Marker(MarkerColour::Khaki),
        "green" => Tone::Marker(MarkerColour::Green),
        "blue" => Tone::Marker(MarkerColour::Blue),
        "pink" => Tone::Marker(MarkerColour::Pink),
        "white" => Tone::Marker(MarkerColour::White),
        "west" | "blufor" => Tone::Side(Side::West),
        "east" | "opfor" => Tone::Side(Side::East),
        "guer" | "independent" => Tone::Side(Side::Independent),
        "civ" | "civilian" => Tone::Side(Side::Civilian),
        "unknown" => Tone::Side(Side::Unknown),
        _ => Tone::Plain,
    }
}

impl Markers {
    pub(crate) fn of(whole: &Tables) -> Result<Self, TableError> {
        let mut all: BTreeMap<String, Since<Option<Marker>>> = BTreeMap::new();
        for batch in whole.table("core.marker")?.batches() {
            let t = batch.numbers::<Int64Type>("t")?;
            let (name, what) = (batch.texts("name")?, batch.texts("op")?);
            let (kind, shape) = (batch.texts("type")?, batch.texts("shape")?);
            let (colour, text) = (batch.texts("color")?, batch.texts("text")?);
            let number = |column| batch.numbers::<Float32Type>(column);
            let (size_x, size_y) = (number("size_x")?, number("size_y")?);
            let (x, y, direction) = (number("x")?, number("y")?, number("dir")?);
            let line = batch.lists("poly")?;
            // Neither is in runs recorded before they were added.
            let (alpha, brush) = (number("alpha").ok(), batch.texts("brush").ok());
            for i in 0..batch.rows() {
                let brush = brush.filter(|brush| brush.is_valid(i));
                let (fill, filled) = fill(brush.map(|brush| brush.value(i)));
                let alpha = alpha.filter(|alpha| alpha.is_valid(i));
                let alpha = alpha.map(|alpha| alpha.value(i));
                let alpha = alpha.filter(|alpha| !alpha.is_nan()).unwrap_or(1.0);
                let row = || Row {
                    fill,
                    kind: kind.value(i),
                    text: text.value(i),
                    size: [size_x.value(i), size_y.value(i)],
                    direction: direction.value(i),
                    place: [x.value(i), y.value(i)],
                    line: if line.is_null(i) {
                        Vec::new()
                    } else {
                        let points = line.value(i);
                        let points = points.as_primitive_opt::<Float32Type>();
                        points.map_or_else(Vec::new, |points| points.values().to_vec())
                    },
                };
                let marker = if what.value(i) == "delete" || alpha <= 0.0 {
                    None
                } else {
                    let tone = tone(colour.value(i));
                    let shape = row().shape(shape.value(i));
                    shape.map(|shape| Marker {
                        tone,
                        strength: Share::new(match shape {
                            Shape::Area(..) => filled * alpha,
                            _ => alpha,
                        }),
                        shape,
                    })
                };
                let of_name = all.entry(name.value(i).to_owned()).or_default();
                of_name.push((t.value(i), marker));
            }
        }
        for of_name in all.values_mut() {
            of_name.sort_by_key(|(t, _)| *t);
        }
        let mut changes: Vec<i64> = all.values().flatten().map(|(t, _)| *t).collect();
        changes.sort_unstable();
        Ok(Self {
            all,
            changes,
            kept: RefCell::default(),
        })
    }

    /// The same layers as for the picture before, unless a marker changed. Zooming changes only the
    /// icons, which stay as large.
    pub(crate) fn at(&self, t: i64, metres_per_pixel: f32) -> Result<Drawn, LayerError> {
        let after = self.changes.partition_point(|change| *change <= t);
        let mut kept = self.kept.borrow_mut();
        let old = kept.as_ref().filter(|old| old.after == after);
        let is_same_zoom =
            |old: &&Kept| old.metres_per_pixel.to_bits() == metres_per_pixel.to_bits();
        if let Some(old) = old.filter(is_same_zoom) {
            return Ok(old.drawn.clone());
        }
        let icons = self.icons(t, metres_per_pixel)?;
        let drawn = match old {
            Some(old) => Drawn {
                icons,
                ..old.drawn.clone()
            },
            None => self.make(t, icons)?,
        };
        *kept = Some(Kept {
            after,
            metres_per_pixel,
            drawn: drawn.clone(),
        });
        Ok(drawn)
    }

    fn there(&self, t: i64) -> impl Iterator<Item = &Marker> {
        self.all
            .values()
            .filter_map(move |all| at(all, t)?.as_ref())
    }

    fn icons(&self, t: i64, metres_per_pixel: f32) -> Result<Points, LayerError> {
        let radius_m = ICON_PX * metres_per_pixel;
        if !radius_m.is_finite() || radius_m <= 0.0 {
            return icons(Vec::new());
        }
        let icon = |marker: &Marker| match &marker.shape {
            Shape::Icon { place, .. } => Some(Point {
                place: *place,
                tone: marker.tone,
                radius_m,
                strength: marker.strength,
                thing: None,
            }),
            _ => None,
        };
        icons(self.there(t).filter_map(icon).collect())
    }

    /// All but the icons.
    fn make(&self, t: i64, icons: Points) -> Result<Drawn, LayerError> {
        let (mut all_areas, mut all_lines, mut all_texts) = (Vec::new(), Vec::new(), Vec::new());
        for marker in self.there(t) {
            let (tone, strength) = (marker.tone, marker.strength);
            match &marker.shape {
                Shape::Icon { place, text } if !text.is_empty() => all_texts.push(Label {
                    place: *place,
                    text: text.clone(),
                    tone,
                    strength,
                    thing: None,
                }),
                Shape::Icon { .. } => {}
                Shape::Area(outline, fill) => all_areas.push(Area {
                    shape: AreaShape::Rings(vec![outline.clone()]),
                    tone,
                    fill: *fill,
                    strength,
                    thing: None,
                }),
                Shape::Line(points) => all_lines.push(Line {
                    points: points.clone(),
                    tone,
                    dashed: false,
                    arrow: false,
                    width_px: 2.0,
                    strength,
                    thing: None,
                }),
            }
        }
        Ok(Drawn {
            areas: areas(all_areas)?,
            lines: lines(all_lines)?,
            icons,
            texts: texts(all_texts)?,
        })
    }
}
