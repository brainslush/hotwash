//! One of everything a plugin can draw. Places are metres on the map `round`.

use std::sync::Arc;

use hotwash_plugin_api::view_core::SampleGap;
use hotwash_plugin_api::{
    Area, AreaShape, Change, Entries, Fill, Label, Layer, LayerError, Line, MarkerColour, Now,
    Plugin, Point, Read, Scene, Share, Side, State, Stress, Stroke, Symbol, SymbolKind, SymbolName,
    SymbolShape, TableError, Tables, ThingId, Tone,
};

pub struct Sheet;

const SIDES: [Side; 5] = [
    Side::West,
    Side::East,
    Side::Independent,
    Side::Civilian,
    Side::Unknown,
];
const KINDS: [SymbolKind; 4] = [
    SymbolKind::Man,
    SymbolKind::Dead,
    SymbolKind::Vehicle,
    SymbolKind::Group,
];
const STATES: [State; 3] = [State::Other, State::Unconscious, State::Dead];
const TONES: [Tone; 17] = [
    Tone::Plain,
    Tone::Muted,
    Tone::Good,
    Tone::Warning,
    Tone::Bad,
    Tone::Shot,
    Tone::Marker(MarkerColour::Black),
    Tone::Marker(MarkerColour::Grey),
    Tone::Marker(MarkerColour::Red),
    Tone::Marker(MarkerColour::Brown),
    Tone::Marker(MarkerColour::Orange),
    Tone::Marker(MarkerColour::Yellow),
    Tone::Marker(MarkerColour::Khaki),
    Tone::Marker(MarkerColour::Green),
    Tone::Marker(MarkerColour::Blue),
    Tone::Marker(MarkerColour::Pink),
    Tone::Marker(MarkerColour::White),
];
const STRENGTHS: [f32; 3] = [1.0, 0.6, 0.3];

const TURNS: SymbolName = SymbolName::new("sheet.turns");
const UPRIGHT: SymbolName = SymbolName::new("sheet.upright");
const SIGN: SymbolName = SymbolName::new("sheet.sign");
/// The first man of the row with changes.
const CHANGED: u32 = 100;

impl Plugin for Sheet {
    fn name(&self) -> &'static str {
        "sheet"
    }

    fn reads(&self) -> &'static [Read] {
        &[]
    }

    fn symbols(&self) -> &'static [SymbolShape] {
        &[
            SymbolShape {
                name: TURNS,
                turns: true,
                strokes: &[
                    Stroke::Closed(&[[0.0, 1.0], [0.6, -0.4], [-0.6, -0.4]]),
                    Stroke::Open(&[[-0.8, -0.8], [0.8, -0.8]]),
                ],
            },
            SymbolShape {
                name: UPRIGHT,
                turns: false,
                strokes: &[Stroke::Closed(&[
                    [-0.9, 0.4],
                    [0.9, 0.4],
                    [0.9, -0.4],
                    [-0.9, -0.4],
                ])],
            },
            SymbolShape {
                name: SIGN,
                turns: false,
                strokes: &[Stroke::Closed(&[
                    [-0.8, 0.8],
                    [0.8, 0.8],
                    [0.8, -0.8],
                    [-0.8, -0.8],
                ])],
            },
        ]
    }

    fn scene(&self, _: &Tables, _: SampleGap) -> Result<Box<dyn Scene>, TableError> {
        Ok(Box::new(Self))
    }
}

impl Scene for Sheet {
    fn layers(&self, _: &Now<'_>) -> Result<Vec<Layer>, LayerError> {
        Ok(vec![
            Layer::Areas(Entries::new("areas", areas())?),
            Layer::Lines(Entries::new("lines", lines())?),
            Layer::Points(Entries::new("points", points())?),
            Layer::Symbols(Entries::new("symbols", symbols())?),
            Layer::Labels(Entries::new("labels", labels())?),
        ])
    }

    /// A symbol that turns, one that does not, one to three signs, strong, faint, and four signs.
    fn changes(&self, _: &Now<'_>) -> Vec<Change> {
        let change = |i: u32| Change {
            thing: ThingId::Man(CHANGED + i),
            symbol: match i {
                0 => Some((State::Other, TURNS)),
                1 => Some((State::Unconscious, UPRIGHT)),
                _ => None,
            },
            signs: [Tone::Bad, Tone::Warning, Tone::Good, Tone::Plain]
                .into_iter()
                .take(match i {
                    2..5 => i as usize - 1,
                    7 => 4,
                    _ => 0,
                })
                .map(|tone| (SIGN, tone))
                .collect(),
            stress: match i {
                5 => Stress::Strong,
                6 => Stress::Dim,
                _ => Stress::Normal,
            },
        };
        (0..8).map(change).collect()
    }
}

fn at(number: usize) -> f32 {
    f32::from(u16::try_from(number).unwrap_or(u16::MAX))
}

/// Every kind of every side from west to east, a row for each state; then the men that are changed.
fn symbols() -> Vec<Symbol> {
    let mut all = Vec::new();
    for (row, state) in STATES.into_iter().enumerate() {
        for (s, side) in SIDES.into_iter().enumerate() {
            for (k, kind) in KINDS.into_iter().enumerate() {
                let number = u32::try_from(all.len()).unwrap_or(u32::MAX);
                let thing = match kind {
                    SymbolKind::Vehicle => ThingId::Vehicle(number),
                    SymbolKind::Group => ThingId::Group(number),
                    _ => ThingId::Man(number),
                };
                all.push(Symbol {
                    place: [520.0 + at(s * 4 + k) * 71.0, 1750.0 - at(row) * 70.0, 0.0],
                    heading: at(s) * 40.0,
                    tone: Tone::Side(side),
                    kind,
                    state,
                    strength: Share::FULL,
                    thing: Some(thing),
                    men: Arc::default(),
                    is_picked: false,
                });
            }
        }
    }
    all.extend((0..8).map(|i| Symbol {
        place: [620.0 + at(i) * 150.0, 840.0, 0.0],
        heading: 45.0,
        tone: Tone::Side(Side::West),
        kind: SymbolKind::Man,
        state: State::Other,
        strength: Share::FULL,
        thing: u32::try_from(i).ok().map(|i| ThingId::Man(CHANGED + i)),
        men: Arc::default(),
        is_picked: false,
    }));
    all
}

/// Every tone that is no side's, then the scale in five steps.
fn points() -> Vec<Point> {
    let scale = (0..5).map(|i| Tone::Scale(Share::new(at(i) / 4.0)));
    let tones = TONES.into_iter().chain(scale).enumerate();
    let point = |(i, tone)| Point {
        place: [540.0 + at(i) * 62.0, 1500.0, 0.0],
        tone,
        radius_m: 18.0,
        strength: Share::FULL,
        thing: None,
    };
    tones.map(point).collect()
}

/// Solid, dashed and with an arrow, each in three strengths.
fn lines() -> Vec<Line> {
    let mut all = Vec::new();
    for (column, (dashed, arrow)) in [(false, false), (true, false), (true, true)]
        .into_iter()
        .enumerate()
    {
        for (row, strength) in STRENGTHS.into_iter().enumerate() {
            let (x, y) = (540.0 + at(column) * 440.0, 1400.0 - at(row) * 45.0);
            all.push(Line {
                points: vec![[x, y, 0.0], [x + 200.0, y + 20.0, 0.0], [x + 360.0, y, 0.0]],
                tone: Tone::Shot,
                dashed,
                arrow,
                width_px: 1.5 + at(row),
                strength: Share::new(strength),
                thing: None,
            });
        }
    }
    all
}

/// A circle and an outline with a hole, each with its inside, its edge and both.
fn areas() -> Vec<Area> {
    let square = |x: f32, y: f32, half: f32| {
        vec![
            [x - half, y - half],
            [x + half, y - half],
            [x + half, y + half],
            [x - half, y + half],
        ]
    };
    let mut all = Vec::new();
    for (column, fill) in [Fill::Inside, Fill::Edge, Fill::Both]
        .into_iter()
        .enumerate()
    {
        let x = 620.0 + at(column) * 200.0;
        let (middle, y) = ([x, 1160.0, 0.0], 1160.0);
        let ring = AreaShape::Rings(vec![square(x + 640.0, y, 80.0), square(x + 640.0, y, 30.0)]);
        let circle = AreaShape::Circle {
            middle,
            radius_m: 80.0,
        };
        for (shape, tone) in [(circle, Tone::Side(Side::West)), (ring, Tone::Bad)] {
            all.push(Area {
                shape,
                tone,
                fill,
                strength: Share::FULL,
                thing: None,
            });
        }
    }
    all
}

fn labels() -> Vec<Label> {
    let texts = ["Müller", "Иванов", "<b>x</b>"].into_iter().enumerate();
    let label = |(i, text): (usize, &str)| Label {
        place: [620.0 + at(i) * 300.0, 980.0, 0.0],
        text: text.to_owned(),
        tone: Tone::Side(SIDES[i]),
        strength: Share::FULL,
        thing: None,
    };
    texts.map(label).collect()
}
