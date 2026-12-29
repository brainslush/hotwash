use hotwash_plugin_api::{AreaShape, Layer, MarkerColour, Side, Tone};

use crate::common::{labels, Marker, Run};

const ON: &[(&str, &str)] = &[("markers", "on")];

const ICON: Marker = Marker {
    t: 0,
    name: "a",
    op: "create",
    kind: "mil_dot",
    colour: "ColorRed",
    text: "Übergabe",
    shape: "ICON",
    size: [1.0, 1.0],
    dir: 0.0,
    place: [10.0, 20.0],
    line: None,
};

fn run(markers: Vec<Marker>) -> Run {
    Run {
        markers,
        ..Run::default()
    }
}

/// The places and radii of the icons.
fn icons(layers: &[Layer]) -> Vec<([f32; 3], f32)> {
    let points = layers.iter().flat_map(|layer| match layer {
        Layer::Points(all) => all.entries(),
        _ => &[],
    });
    points.map(|point| (point.place, point.radius_m)).collect()
}

/// The outlines of the areas.
fn areas(layers: &[Layer]) -> Vec<Vec<[f32; 2]>> {
    let areas = layers.iter().flat_map(|layer| match layer {
        Layer::Areas(all) => all.entries(),
        _ => &[],
    });
    let ring = |shape: &AreaShape| match shape {
        AreaShape::Rings(rings) => rings[0].clone(),
        circle @ AreaShape::Circle { .. } => panic!("want an outline, got {circle:?}"),
    };
    areas.map(|area| ring(&area.shape)).collect()
}

/// How many marker lines there are.
fn lines(layers: &[Layer]) -> usize {
    let lines = layers.iter().map(|layer| match layer {
        Layer::Lines(all) if all.id() == "marker-lines" => all.entries().len(),
        _ => 0,
    });
    lines.sum()
}

#[test]
fn a_marker_lives_from_create_to_delete() {
    let row = |t, op, x| Marker {
        t,
        op,
        place: [x, 0.0],
        ..ICON
    };
    let run = run(vec![
        row(10, "create", 1.0),
        row(20, "update", 2.0),
        row(30, "delete", 2.0),
        row(40, "create", 4.0),
    ]);
    for (ms, x) in [
        (9, None),
        (10, Some(1.0)),
        (20, Some(2.0)),
        (30, None),
        (40, Some(4.0)),
    ] {
        let layers = run.layers(ms, ON);
        let places: Vec<f32> = icons(&layers).iter().map(|(place, _)| place[0]).collect();
        assert_eq!(places, x.into_iter().collect::<Vec<_>>(), "at {ms}");
        assert_eq!(labels(&layers).len(), places.len());
        assert_eq!(icons(&run.layers(ms, &[])), [], "off by default");
    }
}

#[test]
fn an_icon_is_as_large_at_every_zoom() {
    let run = run(vec![ICON]);
    let layers = run.ask(0, 3.0, ON, |scene, now| scene.layers(now).unwrap());
    assert_eq!(icons(&layers), [([10.0, 20.0, 0.0], 15.0)]);
}

#[test]
fn a_marker_that_cannot_be_drawn_is_left_out() {
    let polyline = |line| Marker {
        shape: "POLYLINE",
        line,
        ..ICON
    };
    let rectangle = Marker {
        shape: "RECTANGLE",
        ..ICON
    };
    for bad in [
        Marker {
            kind: "Empty",
            ..ICON
        },
        Marker {
            kind: "empty",
            ..ICON
        },
        Marker { kind: "", ..ICON },
        Marker {
            place: [f32::NAN, 0.0],
            ..ICON
        },
        Marker {
            size: [0.0, 5.0],
            ..rectangle
        },
        Marker {
            size: [f32::INFINITY, 5.0],
            ..rectangle
        },
        polyline(None),
        polyline(Some(&[])),
        polyline(Some(&[1.0, 2.0])),
        polyline(Some(&[1.0, 2.0, 3.0])),
        polyline(Some(&[1.0, 2.0, f32::NAN, 4.0])),
    ] {
        let good = Marker { name: "b", ..ICON };
        let layers = run(vec![bad, good]).layers(0, ON);
        let count = icons(&layers).len() + areas(&layers).len() + lines(&layers);
        assert_eq!((count, labels(&layers).len()), (1, 1), "{}", bad.shape);
    }
    // Its numbers are fine, its corners are not.
    let huge = Marker {
        name: "b",
        size: [3e38, 3e38],
        dir: 45.0,
        ..rectangle
    };
    let layers = run(vec![huge, ICON]).layers(0, ON);
    assert_eq!((areas(&layers).len(), icons(&layers).len()), (0, 1));
    // No zoom at which an icon has a size.
    for mpp in [0.0, f32::NAN, f32::INFINITY] {
        let layers = run(vec![ICON]).ask(0, mpp, ON, |scene, now| scene.layers(now).unwrap());
        assert_eq!(icons(&layers), [], "at {mpp}");
    }
    // The type of an area means nothing, an odd number at the end of a line neither.
    let area = Marker {
        kind: "Empty",
        ..rectangle
    };
    assert_eq!(areas(&run(vec![area]).layers(0, ON)).len(), 1);
    let odd = polyline(Some(&[1.0, 2.0, 3.0, 4.0, 5.0]));
    assert_eq!(lines(&run(vec![odd]).layers(0, ON)), 1);
    let silent = Marker { text: "", ..ICON };
    assert_eq!(
        labels(&run(vec![silent]).layers(0, ON)),
        Vec::<String>::new()
    );
}

#[test]
fn an_area_turns_clockwise() {
    let rectangle = Marker {
        shape: "RECTANGLE",
        size: [10.0, 20.0],
        dir: 90.0,
        place: [100.0, 100.0],
        ..ICON
    };
    let turned = &areas(&run(vec![rectangle]).layers(0, ON))[0];
    let first = turned[0].map(f32::round);
    assert_eq!(turned.len(), 4);
    // The south-west corner comes to the north-west.
    assert_eq!(first, [80.0, 110.0]);
    let ellipse = Marker {
        shape: "ELLIPSE",
        ..rectangle
    };
    let ring = &areas(&run(vec![ellipse]).layers(0, ON))[0];
    let most = |i: usize| ring.iter().map(|p| p[i]).fold(f32::MIN, f32::max).round();
    assert_eq!((ring.len(), most(0), most(1)), (48, 120.0, 110.0));
}

#[test]
fn marker_colours() {
    use MarkerColour as Colour;
    for (colour, want) in [
        ("ColorBlack", Tone::Marker(Colour::Black)),
        ("ColorGrey", Tone::Marker(Colour::Grey)),
        ("ColorRed", Tone::Marker(Colour::Red)),
        ("ColorBrown", Tone::Marker(Colour::Brown)),
        ("ColorOrange", Tone::Marker(Colour::Orange)),
        ("ColorYellow", Tone::Marker(Colour::Yellow)),
        ("ColorKhaki", Tone::Marker(Colour::Khaki)),
        ("ColorGreen", Tone::Marker(Colour::Green)),
        ("ColorBlue", Tone::Marker(Colour::Blue)),
        ("ColorPink", Tone::Marker(Colour::Pink)),
        ("ColorWhite", Tone::Marker(Colour::White)),
        ("ColorWEST", Tone::Side(Side::West)),
        ("colorblufor", Tone::Side(Side::West)),
        ("ColorEAST", Tone::Side(Side::East)),
        ("colorOPFOR", Tone::Side(Side::East)),
        ("ColorGUER", Tone::Side(Side::Independent)),
        ("colorIndependent", Tone::Side(Side::Independent)),
        ("ColorCIV", Tone::Side(Side::Civilian)),
        ("colorCivilian", Tone::Side(Side::Civilian)),
        ("ColorUNKNOWN", Tone::Side(Side::Unknown)),
        ("Default", Tone::Plain),
        ("MyColour", Tone::Plain),
    ] {
        let layers = run(vec![Marker { colour, ..ICON }]).layers(0, ON);
        let tones = layers.iter().flat_map(|layer| match layer {
            Layer::Points(all) => all.entries(),
            _ => &[],
        });
        let tones: Vec<Tone> = tones.map(|point| point.tone).collect();
        assert_eq!(tones, [want], "{colour}");
    }
}
