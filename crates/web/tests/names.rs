//! Which names are on the map, and on which side of their things.
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]

use hotwash_plugin_api::{
    Label, Labels, Layer, Share, Side, State, Symbol, SymbolBook, SymbolKind, Symbols, ThingId,
    Tone,
};
use hotwash_web::{Names, Part, Picture, PlaceName, Shape, ShapeKind, Spot};
use proptest::prelude::*;

use Spot::{Above, Below, Left, Right};

/// What a label belongs to.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Of {
    Nothing,
    Man(u32),
    Picked(u32),
    /// A marker with so many men.
    Marker(u32, u32),
}

impl Of {
    fn thing(self) -> Option<ThingId> {
        match self {
            Self::Nothing => None,
            Self::Man(id) | Self::Picked(id) => Some(ThingId::Man(id)),
            Self::Marker(id, _) => Some(ThingId::Cluster(id)),
        }
    }
}

fn symbol(of: Of, place: [f32; 2]) -> Symbol {
    let (kind, men) = match of {
        Of::Marker(first, men) => (SymbolKind::Group, (first..first + men).collect()),
        _ => (SymbolKind::Man, Vec::new()),
    };
    Symbol {
        place: [place[0], place[1], 0.0],
        heading: 0.0,
        tone: Tone::Side(Side::West),
        kind,
        state: State::Other,
        strength: Share::FULL,
        thing: of.thing(),
        men: men.into(),
        is_picked: matches!(of, Of::Picked(_)),
    }
}

/// Labels, each at its thing, and more symbols without a name.
fn picture(names: &[(Of, [f32; 2], &str)], nameless: &[[f32; 2]]) -> Picture {
    let label = |(of, place, text): &(Of, [f32; 2], &str)| Label {
        place: [place[0], place[1], 0.0],
        text: (*text).to_owned(),
        tone: Tone::Plain,
        strength: Share::FULL,
        thing: of.thing(),
    };
    let marked = names.iter().filter(|(of, ..)| *of != Of::Nothing);
    let marked = marked.map(|(of, place, _)| symbol(*of, *place));
    let others = (900..).zip(nameless);
    let others = others.map(|(id, place)| symbol(Of::Man(id), *place));
    let symbols = Symbols::new("men", marked.chain(others).collect()).unwrap();
    let labels = Labels::new("labels", names.iter().map(label).collect()).unwrap();
    let part = Part {
        plugin: "core",
        layers: Ok(vec![Layer::Symbols(symbols), Layer::Labels(labels)]),
        changes: Vec::new(),
    };
    Picture::join(vec![part], &SymbolBook::default(), &[])
}

fn place(class: &str, name: &str, at: [f32; 2]) -> Option<PlaceName> {
    PlaceName::of(&Shape {
        kind: ShapeKind::Place,
        whole: true,
        class: class.to_owned(),
        width_m: 0.0,
        name: name.to_owned(),
        points: vec![at],
        rings: Vec::new(),
    })
}

/// The spots at a metre in a pixel.
fn spots(names: &mut Names, mut picture: Picture) -> Vec<Option<Spot>> {
    names.step(1.0, &[], &mut picture);
    picture.spots().to_vec()
}

#[test]
fn two_markers_side_by_side_keep_both_names() {
    let both = [
        (Of::Marker(1, 14), [0.0, 0.0], "Red 10 +1, 14"),
        (Of::Marker(20, 6), [38.0, 0.0], "Red 11, 6"),
    ];
    let mut names = Names::default();
    let first = spots(&mut names, picture(&both, &[]));
    assert_eq!(first, [Some(Above), Some(Below)]);
    // The other one leaves: no name jumps for that.
    let alone = spots(&mut names, picture(&both[1..], &[]));
    assert_eq!(alone, [Some(Below)]);
}

#[test]
fn the_more_important_name_stays() {
    let (picked, big, small) = (Of::Picked(1), Of::Marker(10, 9), Of::Marker(30, 3));
    let (man, text) = (Of::Man(2), Of::Nothing);
    // All at one place, which has room for four.
    for (all, out) in [
        ([text, man, small, big, picked], 0),
        ([picked, big, small, man, text], 4),
        ([man, small, big, Of::Marker(50, 9), picked], 0),
        (
            [big, Of::Marker(50, 9), small, Of::Marker(70, 9), picked],
            2,
        ),
    ] {
        let entries: Vec<_> = all.iter().map(|of| (*of, [0.0; 2], "Name")).collect();
        let mut picture = picture(&entries, &[]);
        let town = place("NameCityCapital", "A long name of a town", [0.0; 2]).unwrap();
        Names::default().step(1.0, &[town], &mut picture);
        let hidden = |(at, spot): (usize, &Option<Spot>)| spot.is_none().then_some(at);
        let hidden: Vec<_> = picture
            .spots()
            .iter()
            .enumerate()
            .filter_map(hidden)
            .collect();
        assert_eq!(hidden, [out], "{all:?}");
        assert_eq!(picture.places(), [], "a place is less than any name");
    }
}

/// As at the start of a mission.
#[test]
fn of_many_at_one_place_the_same_names_stay() {
    let mut men: Vec<_> = (0..10).map(|id| (Of::Man(id), [0.0; 2], "Name")).collect();
    let mut names = Names::default();
    let mut shown = |men: &[(Of, [f32; 2], &str)]| {
        let spots = spots(&mut names, picture(men, &[]));
        let shown = men.iter().zip(spots).filter_map(|(man, spot)| {
            let Of::Man(id) = man.0 else { return None };
            Some((id, spot?))
        });
        let mut shown: Vec<_> = shown.collect();
        shown.sort_by_key(|(id, _)| *id);
        shown
    };
    let first = shown(&men);
    assert_eq!(first, [(0, Above), (1, Below), (2, Right), (3, Left)]);
    for _ in 0..10 {
        men.rotate_left(3);
        assert_eq!(shown(&men), first);
    }
}

#[test]
fn names_with_the_same_text_keep_their_spots() {
    let both = [
        (Of::Nothing, [0.0, 0.0], "LZ"),
        (Of::Nothing, [0.0, 10.0], "LZ"),
    ];
    let mut names = Names::default();
    let first = spots(&mut names, picture(&both, &[]));
    assert!(first.iter().all(Option::is_some));
    for _ in 0..4 {
        assert_eq!(spots(&mut names, picture(&both, &[])), first);
    }
}

/// A marker goes by its first man, who may die or walk off.
#[test]
fn a_marker_that_loses_its_first_man_keeps_the_spot_of_its_name() {
    let big = (Of::Marker(1, 14), [0.0, 0.0], "Red 10 +1, 14");
    let mut names = Names::default();
    let before = [big, (Of::Marker(20, 6), [38.0, 0.0], "Red 11, 6")];
    assert_eq!(spots(&mut names, picture(&before, &[]))[1], Some(Below));
    let after = [(Of::Marker(21, 5), [38.0, 0.0], "Red 11, 5")];
    assert_eq!(spots(&mut names, picture(&after, &[])), [Some(Below)]);
}

/// What a card tells about when the marker under the mouse is not what it was.
#[test]
fn a_marker_is_followed_by_most_of_its_men() {
    let marker = |first, men| (Of::Marker(first, men), [0.0; 2], "Red");
    let was: Vec<u32> = (1..=6).collect();
    let one = ThingId::Cluster(1);
    for (now, want) in [
        (vec![marker(1, 6)], Some(one)),
        (vec![marker(1, 2), marker(3, 4)], Some(ThingId::Cluster(3))),
        (vec![marker(2, 5)], Some(ThingId::Cluster(2))),
        (vec![marker(1, 3), marker(4, 3)], None),
        (vec![], None),
    ] {
        assert_eq!(picture(&now, &[]).follow(one, &was), want, "{now:?}");
    }
    let man = [(Of::Man(7), [0.0; 2], "Anna")];
    let seven = ThingId::Man(7);
    assert_eq!(picture(&man, &[]).follow(seven, &[]), Some(seven));
    assert_eq!(picture(&[], &[]).follow(seven, &[]), None);
}

#[test]
fn a_hidden_name_comes_back_with_room_to_spare() {
    // The name of a marker is 18 pixels above it, both names are 15 high.
    let town = [place("NameLocal", "Town", [0.0, 100.0]).unwrap()];
    let is_shown = |names: &mut Names, free: f32| {
        let north = 100.0 - 18.0 - 15.0 - free;
        let mut picture = picture(&[(Of::Marker(1, 2), [0.0, north], "Red, 2")], &[]);
        names.step(1.0, &town, &mut picture);
        !picture.places().is_empty()
    };
    let mut names = Names::default();
    assert!(is_shown(&mut names, 2.0), "nothing hid it before");
    assert!(!is_shown(&mut names, -2.0));
    assert!(!is_shown(&mut names, 2.0));
    assert!(is_shown(&mut names, 5.0));
    assert!(is_shown(&mut names, 2.0));
}

#[test]
fn a_name_rather_covers_no_symbol() {
    let sides = [[0.0, 18.0], [0.0, -18.0], [25.0, 0.0], [-25.0, 0.0]];
    for (men, want) in [
        (&sides[..1], Below),
        (&sides[..2], Right),
        (&sides[..3], Left),
        (&sides[..], Above),
    ] {
        let one = [(Of::Marker(1, 5), [0.0; 2], "Red, 5")];
        let spot = spots(&mut Names::default(), picture(&one, men));
        assert_eq!(spot, [Some(want)]);
    }
}

#[test]
fn places_are_named_by_zoom() {
    let kinds = [
        "NameCityCapital",
        "NameCity",
        "NameVillage",
        "NameMarine",
        "NameLocal",
        "Hill",
    ];
    let at = |i: u8| [f32::from(i) * 9000.0, 0.0];
    let places: Vec<_> = (0..)
        .zip(kinds)
        .filter_map(|(i, kind)| place(kind, kind, at(i)))
        .collect();
    for (metres_per_pixel, want) in [
        (4.0, 6),
        (5.0, 4),
        (9.0, 4),
        (10.0, 3),
        (19.0, 3),
        (36.0, 2),
    ] {
        let mut picture = Picture::default();
        Names::default().step(metres_per_pixel, &places, &mut picture);
        let shown: Vec<_> = picture.places().iter().map(PlaceName::name).collect();
        assert_eq!(shown, kinds[..want], "at {metres_per_pixel} m");
    }
    assert_eq!(place("Hill", " ", [0.0; 2]), None);
}

/// A name's box: left, top, right and bottom in pixels.
fn covers(text: &str, size: f32, at: [f32; 2], spot: Option<Spot>) -> [f32; 4] {
    let wide = |line: &str| {
        line.chars()
            .map(|c| if c < '\u{1100}' { 0.6 } else { 1.2 })
            .sum()
    };
    let width = size * text.split('\n').map(wide).fold(0.0, f32::max);
    let height = size * 1.25 * f32::from(u8::try_from(text.split('\n').count()).unwrap());
    let (x, y) = (at[0], -at[1]);
    let (left, middle) = match spot {
        None => (x - width / 2.0, y),
        Some(Above) => (x - width / 2.0, y - 18.0),
        Some(Below) => (x - width / 2.0, y + 18.0),
        Some(Right) => (x + 14.0, y),
        Some(Left) => (x - 14.0 - width, y),
    };
    [
        left,
        middle - height / 2.0,
        left + width,
        middle + height / 2.0,
    ]
}

fn text() -> impl Strategy<Value = String> {
    prop_oneof![
        4 => "[a-zA-Z0-9 ,+]{0,16}",
        1 => "[А-я漢字ー]{0,8}",
        1 => any::<String>(),
        1 => ".{60,90}",
        1 => "[a-z]{0,9}\n[a-z]{0,9}",
    ]
}

fn spot_on_map() -> impl Strategy<Value = [f32; 2]> {
    [0.0_f32..400.0, 0.0_f32..200.0]
}

proptest! {
    #[test]
    fn no_two_shown_names_overlap(
        steps in proptest::collection::vec(
            proptest::collection::vec((0_u32..60, spot_on_map(), text()), 0..40),
            1..4,
        ),
        towns in proptest::collection::vec((spot_on_map(), text()), 0..20),
    ) {
        let towns: Vec<_> = towns.iter().filter_map(|(at, name)| place("NameCity", name, *at)).collect();
        let mut names = Names::default();
        for step in &steps {
            let of = |id: u32| match id % 4 {
                0 => Of::Nothing,
                1 => Of::Marker(id, id),
                2 => Of::Picked(id),
                _ => Of::Man(id),
            };
            let entries: Vec<_> = step.iter().map(|(id, at, text)| (of(*id), *at, &**text)).collect();
            let mut picture = picture(&entries, &[]);
            names.step(1.0, &towns, &mut picture);
            prop_assert_eq!(picture.spots().len(), entries.len());
            let labels = entries.iter().zip(picture.spots());
            let labels = labels.filter(|(_, spot)| spot.is_some());
            let labels = labels.map(|((_, at, text), spot)| covers(text, 12.0, *at, *spot));
            let places = picture.places().iter();
            let places = places.map(|p| covers(p.name(), p.size_px(), p.place(), None));
            let all: Vec<_> = labels.chain(places).collect();
            for (i, a) in all.iter().enumerate() {
                for b in &all[..i] {
                    let is_apart = |axis: usize| {
                        a[axis] + 0.1 >= b[axis + 2] || b[axis] + 0.1 >= a[axis + 2]
                    };
                    prop_assert!(is_apart(0) || is_apart(1), "{a:?} and {b:?}");
                }
            }
        }
    }
}
