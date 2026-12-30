//! How markers go apart and together.
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]
#![expect(clippy::float_cmp, reason = "tests: whole metres")]

use std::collections::BTreeSet;

use hotwash_plugin_api::{
    Label, Labels, Layer, Line, Lines, Share, Side, State, Symbol, SymbolBook, SymbolKind, Symbols,
    ThingId, Tone,
};
use hotwash_web::{Glide, Going, Part, Picture};
use proptest::prelude::*;

fn symbol(men: &[u32], east: f32) -> Symbol {
    Symbol {
        place: [east, 0.0, 0.0],
        heading: 0.0,
        tone: Tone::Side(Side::West),
        kind: SymbolKind::Group,
        state: State::Other,
        strength: Share::FULL,
        thing: Some(ThingId::Cluster(men[0])),
        men: men.into(),
        is_picked: false,
    }
}

/// Markers with their men, each at so many metres to the east and with a label.
fn picture(markers: &[(&[u32], f32)]) -> Picture {
    let label = |(men, east): &(&[u32], f32)| Label {
        place: [*east, 0.0, 0.0],
        text: men.len().to_string(),
        tone: Tone::Plain,
        strength: Share::FULL,
        thing: Some(ThingId::Cluster(men[0])),
    };
    let symbols = Symbols::new(
        "groups",
        markers
            .iter()
            .map(|(men, east)| symbol(men, *east))
            .collect(),
    )
    .unwrap();
    let labels = Labels::new("labels", markers.iter().map(label).collect()).unwrap();
    let part = Part {
        plugin: "core",
        layers: Ok(vec![Layer::Symbols(symbols), Layer::Labels(labels)]),
        changes: Vec::new(),
    };
    Picture::join(vec![part], &SymbolBook::default(), &[])
}

/// The men and the place of each drawn marker.
fn drawn(picture: &Picture) -> Vec<(Vec<u32>, f32)> {
    let Layer::Symbols(all) = &picture.layers()[0].1[0] else {
        panic!("want symbols");
    };
    let one = |symbol: &Symbol| (symbol.men.to_vec(), symbol.place[0]);
    all.entries().iter().map(one).collect()
}

fn step(glide: &mut Glide, ms: f64, markers: &[(&[u32], f32)]) -> Vec<(Vec<u32>, f32)> {
    let mut picture = picture(markers);
    glide.step(ms, false, 1.0, &mut picture);
    drawn(&picture)
}

const ALL: &[(&[u32], f32)] = &[(&[1, 2, 3, 4], 0.0)];
const APART: &[(&[u32], f32)] = &[(&[1, 2], -40.0), (&[3, 4], 40.0)];

fn at(men: [u32; 2], east: f32) -> (Vec<u32>, f32) {
    (men.to_vec(), east)
}

#[test]
fn who_splits_comes_out_of_the_old_marker() {
    let mut glide = Glide::default();
    step(&mut glide, 0.0, ALL);
    assert_eq!(
        step(&mut glide, 100.0, APART),
        [at([1, 2], 0.0), at([3, 4], 0.0)]
    );
    let half = [at([1, 2], -20.0), at([3, 4], 20.0)];
    assert_eq!(step(&mut glide, 350.0, APART), half);
    assert!(glide.is_running());
    assert_eq!(
        step(&mut glide, 600.0, APART),
        [at([1, 2], -40.0), at([3, 4], 40.0)]
    );
    assert!(!glide.is_running());
}

#[test]
fn who_merges_goes_into_the_new_marker() {
    let mut glide = Glide::default();
    step(&mut glide, 0.0, APART);
    assert_eq!(
        step(&mut glide, 100.0, ALL),
        [at([1, 2], -40.0), at([3, 4], 40.0)]
    );
    assert_eq!(
        step(&mut glide, 350.0, ALL),
        [at([1, 2], -20.0), at([3, 4], 20.0)]
    );
    assert_eq!(step(&mut glide, 600.0, ALL), [(vec![1, 2, 3, 4], 0.0)]);
}

#[test]
fn a_change_during_a_slide_begins_where_the_marker_is_shown() {
    let mut glide = Glide::default();
    step(&mut glide, 0.0, ALL);
    step(&mut glide, 100.0, APART);
    step(&mut glide, 350.0, APART);
    let back = step(&mut glide, 350.0, ALL);
    assert_eq!(back, [at([1, 2], -20.0), at([3, 4], 20.0)]);
}

/// Else a teleported man flies over the map.
#[test]
fn nobody_slides_after_a_jump() {
    let mut glide = Glide::default();
    step(&mut glide, 0.0, ALL);
    let mut after = picture(APART);
    glide.step(100.0, true, 1.0, &mut after);
    assert_eq!(after, picture(APART));
    let far: &[(&[u32], f32)] = &[(&[1, 2], 0.0), (&[3], 100.0), (&[4], 5000.0)];
    let went = step(&mut glide, 200.0, far);
    assert_eq!(
        went.iter().map(|m| m.1).collect::<Vec<_>>(),
        [0.0, 40.0, 5000.0]
    );
}

#[test]
fn a_marker_that_only_moves_does_not_slide() {
    let mut glide = Glide::default();
    step(&mut glide, 0.0, ALL);
    // Man 4 fell, 5 came.
    let moved: &[(&[u32], f32)] = &[(&[1, 2, 3, 5], 9.0)];
    assert_eq!(step(&mut glide, 100.0, moved), [(vec![1, 2, 3, 5], 9.0)]);
    assert!(!glide.is_running());
}

/// Else all who walk stall and catch up whenever two others meet somewhere.
#[test]
fn who_is_not_part_of_a_change_does_not_slide() {
    let mut glide = Glide::default();
    let with = |of: &[(&'static [u32], f32)], east| [of, &[(&[9][..], east)]].concat();
    step(&mut glide, 0.0, &with(ALL, 1000.0));
    let begin = step(&mut glide, 100.0, &with(APART, 1100.0));
    assert_eq!(begin[2], (vec![9], 1100.0));
    let half = step(&mut glide, 350.0, &with(APART, 1150.0));
    assert_eq!(half[2], (vec![9], 1150.0));
    assert_eq!(half[0], at([1, 2], -20.0));
    // Nor does he stop those who slide when he meets somebody.
    let merged: &[(&[u32], f32)] = &[(&[1, 2], -40.0), (&[3, 4, 9], 40.0)];
    assert_eq!(step(&mut glide, 350.0, merged)[0], at([1, 2], -20.0));
    assert_eq!(step(&mut glide, 600.0, merged)[0], at([1, 2], -40.0));
}

#[test]
fn a_label_goes_with_its_marker() {
    let mut glide = Glide::default();
    step(&mut glide, 0.0, ALL);
    let mut apart = picture(APART);
    glide.step(100.0, false, 1.0, &mut apart);
    let Layer::Labels(labels) = &apart.layers()[0].1[1] else {
        panic!("want labels");
    };
    assert!(labels.entries().iter().all(|label| label.place == [0.0; 3]));
}

/// A picture with the lines of the markers, which are `north` so far; those of picked men if asked.
fn with_lines(markers: &[(&[u32], f32)], north: f32, is_picked: bool) -> Picture {
    let marker = |(men, east): &(&[u32], f32)| Symbol {
        is_picked,
        ..symbol(men, *east)
    };
    let line = Line {
        points: vec![[0.0; 3], [0.0, north, 0.0]],
        tone: Tone::Plain,
        dashed: false,
        arrow: false,
        width_px: 2.0,
        strength: Share::FULL,
        thing: None,
    };
    let symbols = Symbols::new("groups", markers.iter().map(marker).collect()).unwrap();
    let lines = Lines::new("paths", vec![line]).unwrap().fading();
    let part = Part {
        plugin: "core",
        layers: Ok(vec![Layer::Symbols(symbols), Layer::Lines(lines)]),
        changes: Vec::new(),
    };
    Picture::join(vec![part], &SymbolBook::default(), &[])
}

/// How strong the new lines are, and how strong each of the old ones, by how far they go north.
fn fade(glide: &mut Glide, ms: f64, is_jump: bool, mut picture: Picture) -> (f32, Vec<(f32, f32)>) {
    glide.step(ms, is_jump, 1.0, &mut picture);
    let new = picture.opacity(&picture.layers()[0].1[1]);
    let north = |going: &Going| (going.lines.entries()[0].points[1][1], going.strength);
    (new, picture.going().iter().map(north).collect())
}

#[test]
fn a_fading_layer_goes_over_with_the_markers() {
    let mut glide = Glide::default();
    let mut shown = |ms, picture: Picture, is_jump| fade(&mut glide, ms, is_jump, picture);
    assert_eq!(shown(0.0, with_lines(ALL, 1.0, true), false), (1.0, vec![]));
    let apart = || with_lines(APART, 2.0, true);
    assert_eq!(shown(100.0, apart(), false), (0.0, vec![(1.0, 1.0)]));
    assert_eq!(shown(350.0, apart(), false), (0.5, vec![(1.0, 0.5)]));
    assert_eq!(shown(600.0, apart(), false), (1.0, vec![]));
    assert_eq!(
        shown(700.0, with_lines(ALL, 1.0, true), true),
        (1.0, vec![]),
        "a jump"
    );
    // Markers of others.
    shown(800.0, with_lines(ALL, 1.0, false), false);
    assert_eq!(
        shown(900.0, with_lines(APART, 1.0, false), false),
        (1.0, vec![])
    );
}

/// Else rolling the wheel to and fro makes them flash.
#[test]
fn a_change_during_a_fade_begins_with_what_is_shown() {
    let mut glide = Glide::default();
    fade(&mut glide, 0.0, false, with_lines(ALL, 1.0, true));
    fade(&mut glide, 100.0, false, with_lines(APART, 2.0, true));
    fade(&mut glide, 350.0, false, with_lines(APART, 2.0, true));
    let back = fade(&mut glide, 350.0, false, with_lines(ALL, 1.0, true));
    assert_eq!(back, (0.0, vec![(1.0, 0.5), (2.0, 0.5)]));
}

proptest! {
    #[test]
    fn nobody_is_lost(groupings in prop::collection::vec(prop::collection::vec(0..4_usize, 8), 1..6)) {
        let mut glide = Glide::default();
        let mut now = 0.0;
        for of in groupings {
            let men = |marker| (1..=8_u32).zip(&of).filter(move |(_, m)| **m == marker).map(|(man, _)| man);
            let groups: Vec<Vec<u32>> = (0..4).map(|marker| men(marker).collect()).collect();
            let places = [0.0, 50.0, 120.0, 900.0];
            let markers: Vec<(&[u32], f32)> = groups.iter().map(Vec::as_slice).zip(places).collect();
            let markers: Vec<_> = markers.into_iter().filter(|(men, _)| !men.is_empty()).collect();
            for _ in 0..3 {
                let there: Vec<u32> = step(&mut glide, now, &markers).into_iter().flat_map(|m| m.0).collect();
                prop_assert_eq!(there.len(), 8);
                prop_assert_eq!(there.into_iter().collect::<BTreeSet<_>>().len(), 8);
                now += 170.0;
            }
        }
    }
}
