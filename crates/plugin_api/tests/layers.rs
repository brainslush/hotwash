//! What can be drawn, and what is refused.
#![cfg(not(target_arch = "wasm32"))]

use std::sync::Arc;

use hotwash_plugin_api::{
    Area, AreaShape, Areas, Fill, Label, Labels, LayerError, Line, Lines, Point, Points, Share,
    Side, State, Symbol, SymbolKind, Symbols, Tone,
};
use proptest::prelude::*;

const HERE: [f32; 3] = [10.0, 20.0, 0.0];

fn symbol(place: [f32; 3], heading: f32) -> Symbol {
    Symbol {
        place,
        heading,
        tone: Tone::Side(Side::West),
        kind: SymbolKind::Man,
        state: State::Other,
        strength: Share::FULL,
        thing: None,
        men: Arc::default(),
        is_picked: false,
    }
}

fn line(points: Vec<[f32; 3]>, width_px: f32) -> Line {
    Line {
        points,
        tone: Tone::Shot,
        dashed: false,
        arrow: false,
        width_px,
        strength: Share::FULL,
        thing: None,
    }
}

fn area(shape: AreaShape) -> Area {
    Area {
        shape,
        tone: Tone::Plain,
        fill: Fill::Both,
        strength: Share::FULL,
        thing: None,
    }
}

fn circle(middle: [f32; 3], radius_m: f32) -> Area {
    area(AreaShape::Circle { middle, radius_m })
}

fn point(place: [f32; 3], radius_m: f32) -> Point {
    Point {
        place,
        tone: Tone::Bad,
        radius_m,
        strength: Share::FULL,
        thing: None,
    }
}

fn label(place: [f32; 3]) -> Label {
    Label {
        place,
        text: "Alpha".into(),
        tone: Tone::Plain,
        strength: Share::FULL,
        thing: None,
    }
}

#[test]
fn a_layer_refuses_what_cannot_be_drawn() {
    const NAN: [f32; 3] = [f32::NAN, 0.0, 0.0];
    const FAR: [f32; 3] = [0.0, f32::INFINITY, 0.0];
    let corners = vec![[0.0, 0.0], [9.0, 0.0], [0.0, 9.0]];
    let rings = |rings| area(AreaShape::Rings(rings));
    let symbols = |s| Symbols::new("l", vec![symbol(HERE, 0.0), s]).map(|_| ());
    let lines = |l| Lines::new("l", vec![line(vec![HERE, HERE], 1.0), l]).map(|_| ());
    let areas = |a| Areas::new("l", vec![circle(HERE, 1.0), a]).map(|_| ());
    let points = |p| Points::new("l", vec![point(HERE, 1.0), p]).map(|_| ());
    let labels = |l| Labels::new("l", vec![label(HERE), l]).map(|_| ());

    let good = [
        symbols(symbol(HERE, 359.0)),
        lines(line(vec![HERE, HERE, HERE], 2.0)),
        areas(rings(vec![corners.clone(), corners.clone()])),
        points(point(HERE, 0.5)),
        labels(label(HERE)),
    ];
    assert_eq!(good, [Ok(()); 5]);

    let no_number = [
        symbols(symbol(NAN, 0.0)),
        symbols(symbol(HERE, f32::NAN)),
        lines(line(vec![HERE, FAR], 1.0)),
        lines(line(vec![HERE, HERE], f32::NAN)),
        areas(circle(NAN, 1.0)),
        areas(rings(vec![vec![[0.0, 0.0], [9.0, f32::NAN], [0.0, 9.0]]])),
        points(point(FAR, 1.0)),
        labels(label(NAN)),
    ];
    assert_eq!(no_number, [Err(LayerError::NotANumber { id: "l" }); 8]);

    let too_small = [
        lines(line(vec![HERE, HERE], 0.0)),
        lines(line(vec![HERE], 1.0)),
        areas(circle(HERE, 0.0)),
        areas(rings(vec![])),
        areas(rings(vec![corners, vec![[0.0, 0.0], [1.0, 1.0]]])),
        points(point(HERE, -1.0)),
    ];
    assert_eq!(too_small, [Err(LayerError::TooSmall { id: "l" }); 6]);
}

#[test]
fn sides_are_read_from_the_recorders_words() {
    let sides = ["west", "east", "guer", "civ", "logic"].map(Side::of);
    let (west, east) = (Side::West, Side::East);
    let others = [Side::Independent, Side::Civilian, Side::Unknown];
    assert_eq!(sides, [west, east, others[0], others[1], others[2]]);
}

proptest! {
    #[test]
    fn a_share_is_from_0_to_1(value in any::<f32>()) {
        let share = Share::new(value).get();
        prop_assert!((0.0..=1.0).contains(&share));
        if (0.0..=1.0).contains(&value) {
            prop_assert!((share - value).abs() < f32::EPSILON);
        }
    }
}
