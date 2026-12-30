//! The markers of the map, each from its creation to its deletion.

use std::collections::BTreeMap;

use hotwash_plugin_api::arrow_array::cast::AsArray;
use hotwash_plugin_api::arrow_array::types::{Float32Type, Int64Type};
use hotwash_plugin_api::arrow_array::Array;
use hotwash_plugin_api::{
    Area, AreaShape, Fill, Label, Line, MarkerColour, Point, Share, Side, TableError, Tables, Tone,
};

use crate::roster::{at, Since};

/// The radius of an icon in pixels.
const ICON_PX: f32 = 5.0;
/// Corners of an ellipse.
const CORNERS: u8 = 48;
/// How strongly an area shows. The recording does not say how it is filled.
const AREA: f32 = 0.6;

/// What a marker looks like.
#[derive(Debug)]
struct Marker {
    tone: Tone,
    shape: Shape,
}

#[derive(Debug)]
enum Shape {
    Icon { place: [f32; 3], text: String },
    Area(Vec<[f32; 2]>),
    Line(Vec<[f32; 3]>),
}

/// All markers by name; none while one is deleted or cannot be drawn.
#[derive(Debug)]
pub(crate) struct Markers(BTreeMap<String, Since<Option<Marker>>>);

/// What the markers look like at a time.
#[derive(Debug, Default)]
pub(crate) struct Drawn {
    pub(crate) areas: Vec<Area>,
    pub(crate) lines: Vec<Line>,
    pub(crate) icons: Vec<Point>,
    pub(crate) texts: Vec<Label>,
}

/// The numbers of a marker's row.
struct Row<'a> {
    kind: &'a str,
    text: &'a str,
    size: [f32; 2],
    direction: f32,
    place: [f32; 2],
    line: Vec<f32>,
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
        (has_size && can_be_drawn).then_some(Shape::Area(corners))
    }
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
            for i in 0..batch.rows() {
                let row = || Row {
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
                let marker = if what.value(i) == "delete" {
                    None
                } else {
                    let tone = tone(colour.value(i));
                    let shape = row().shape(shape.value(i));
                    shape.map(|shape| Marker { tone, shape })
                };
                let of_name = all.entry(name.value(i).to_owned()).or_default();
                of_name.push((t.value(i), marker));
            }
        }
        for of_name in all.values_mut() {
            of_name.sort_by_key(|(t, _)| *t);
        }
        Ok(Self(all))
    }

    pub(crate) fn at(&self, t: i64, metres_per_pixel: f32) -> Drawn {
        let mut drawn = Drawn::default();
        let radius_m = ICON_PX * metres_per_pixel;
        let has_radius = radius_m.is_finite() && radius_m > 0.0;
        let there = self.0.values().filter_map(|all| at(all, t)?.as_ref());
        for Marker { tone, shape } in there {
            let tone = *tone;
            match shape {
                Shape::Icon { place, text } => {
                    if has_radius {
                        drawn.icons.push(Point {
                            place: *place,
                            tone,
                            radius_m,
                            strength: Share::FULL,
                            thing: None,
                        });
                    }
                    if !text.is_empty() {
                        drawn.texts.push(Label {
                            place: *place,
                            text: text.clone(),
                            tone,
                            strength: Share::FULL,
                            thing: None,
                        });
                    }
                }
                Shape::Area(outline) => drawn.areas.push(Area {
                    shape: AreaShape::Rings(vec![outline.clone()]),
                    tone,
                    fill: Fill::Both,
                    strength: Share::new(AREA),
                    thing: None,
                }),
                Shape::Line(points) => drawn.lines.push(Line {
                    points: points.clone(),
                    tone,
                    dashed: false,
                    arrow: false,
                    width_px: 2.0,
                    strength: Share::FULL,
                    thing: None,
                }),
            }
        }
        drawn
    }
}
