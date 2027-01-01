use hotwash_plugin_api::view_core::MissionTime;
use hotwash_plugin_api::{
    AreaShape, Control, Fill, Layer, MarkerColour, Now, Plugin, RunRead, Settings, Side, Tables,
    Tone,
};
use hotwash_plugin_core::Core;

use crate::common::{labels, Marker, Run};

const ON: &[(&str, &str)] = &[("markers", "on")];

/// One recorded before alpha and brush were.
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
    alpha: None,
    brush: None,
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
    }
}

/// How strongly the icon, its text, an area and a line show.
fn strengths(alpha: Option<f32>) -> Vec<f32> {
    let marker = |name, shape| Marker {
        name,
        shape,
        alpha,
        brush: Some("Solid"),
        line: Some(&[0.0, 0.0, 10.0, 0.0]),
        ..ICON
    };
    let all = vec![
        marker("a", "ICON"),
        marker("b", "ELLIPSE"),
        marker("c", "POLYLINE"),
    ];
    let layers = run(all).layers(0, ON);
    let of = layers.iter().flat_map(|layer| match layer {
        Layer::Areas(all) => all.entries().iter().map(|a| a.strength.get()).collect(),
        Layer::Points(all) => all.entries().iter().map(|p| p.strength.get()).collect(),
        Layer::Labels(all) => all.entries().iter().map(|l| l.strength.get()).collect(),
        Layer::Lines(all) => all.entries().iter().map(|l| l.strength.get()).collect(),
        _ => Vec::new(),
    });
    let mut of: Vec<f32> = of.collect();
    of.sort_by(f32::total_cmp);
    of
}

#[test]
fn a_marker_is_as_strong_as_in_the_game() {
    for (alpha, want) in [
        (Some(0.0), vec![]),
        (Some(-1.0), vec![]),
        (Some(0.5), vec![0.3, 0.5, 0.5, 0.5]),
        (Some(1.0), vec![0.6, 1.0, 1.0, 1.0]),
        (None, vec![0.6, 1.0, 1.0, 1.0]),
        (Some(f32::NAN), vec![0.6, 1.0, 1.0, 1.0]),
    ] {
        assert_eq!(strengths(alpha), want, "{alpha:?}");
    }
    let row = |t, alpha| Marker {
        t,
        op: "update",
        alpha: Some(alpha),
        ..ICON
    };
    let run = run(vec![row(0, 1.0), row(10, 0.0), row(20, 1.0)]);
    let shown = [0, 10, 20].map(|ms| icons(&run.layers(ms, ON)).len());
    assert_eq!(shown, [1, 0, 1]);
}

#[test]
fn an_area_is_filled_as_in_the_game() {
    for (brush, want) in [
        (Some("Solid"), (Fill::Inside, 0.6)),
        (Some("SolidFull"), (Fill::Inside, 0.6)),
        (Some("SolidBorder"), (Fill::Both, 0.6)),
        (Some("solidborder"), (Fill::Both, 0.6)),
        (Some("Border"), (Fill::Edge, 0.6)),
        (Some("Horizontal"), (Fill::Both, 0.3)),
        (Some("Vertical"), (Fill::Both, 0.3)),
        (Some("Grid"), (Fill::Both, 0.3)),
        (Some("FDiagonal"), (Fill::Both, 0.3)),
        (Some("BDiagonal"), (Fill::Both, 0.3)),
        (Some("DiagGrid"), (Fill::Both, 0.3)),
        (Some("Cross"), (Fill::Both, 0.3)),
        (Some("Made_Up"), (Fill::Both, 0.6)),
        (None, (Fill::Both, 0.6)),
    ] {
        let area = Marker {
            shape: "ELLIPSE",
            brush,
            ..ICON
        };
        let layers = run(vec![area]).layers(0, ON);
        let areas = layers.iter().find_map(|layer| match layer {
            Layer::Areas(all) => all.entries().first(),
            _ => None,
        });
        let area = areas.unwrap();
        assert_eq!((area.fill, area.strength.get()), want, "{brush:?}");
    }
}

/// Whether map markers show unless one chooses otherwise.
fn is_on(tables: &Tables) -> bool {
    let options = Core.options(tables);
    let option = options.iter().find(|option| option.key == "markers");
    matches!(option.unwrap().control, Control::Switch { on: true })
}

#[test]
fn markers_show_by_default_if_their_transparency_is_known() {
    let row = |alpha| Marker { alpha, ..ICON };
    for (rows, want) in [
        (vec![], true),
        (vec![row(Some(1.0)), row(Some(0.0))], true),
        (vec![row(Some(1.0)), row(None)], false),
    ] {
        assert_eq!(is_on(&run(rows.clone()).tables()), want, "{rows:?}");
    }
}

#[test]
fn a_run_recorded_before_has_its_markers() {
    let run = run(vec![ICON]);
    let mut tables = run.tables();
    let old = [
        "t", "name", "op", "type", "color", "text", "shape", "size_x", "size_y", "dir", "x", "y",
        "poly",
    ];
    let old = run.columns("core.marker", &old).unwrap();
    tables.insert("core.marker".into(), old);
    assert!(!is_on(&tables));
    let settings = Settings::new(&Core.options(&tables), ON.iter().copied());
    let scene = Core.scene(&tables, run.gap).unwrap();
    let t = MissionTime::try_from(0).unwrap();
    let layers = scene.layers(&Now::new(t, 1.0, &[], &settings)).unwrap();
    assert_eq!(layers, run.layers(0, ON));
}

/// Hundreds of them would cost every picture, and most never change.
#[test]
fn markers_are_made_anew_only_when_one_changes() {
    let area = |t, name| Marker {
        t,
        name,
        shape: "ELLIPSE",
        ..ICON
    };
    let run = run(vec![ICON, area(0, "b"), area(1000, "c")]);
    let tables = run.tables();
    let scene = Core.scene(&tables, run.gap).unwrap();
    let settings = Settings::new(&Core.options(&tables), ON.iter().copied());
    // Where the areas, icons and texts are in memory.
    let made = |ms, metres_per_pixel| {
        let t = MissionTime::try_from(ms).unwrap();
        let now = Now::new(t, metres_per_pixel, &[], &settings);
        let layers = scene.layers(&now).unwrap();
        let of = layers.iter().filter_map(|layer| match layer {
            Layer::Areas(all) => Some(all.entries().as_ptr().addr()),
            Layer::Points(all) if all.id() == "icons" => Some(all.entries().as_ptr().addr()),
            Layer::Labels(all) if all.id() == "marker-texts" => Some(all.entries().as_ptr().addr()),
            _ => None,
        });
        (layers.clone(), of.collect::<Vec<_>>())
    };
    let (first, at_first) = made(0, 1.0);
    let (_, later) = made(999, 1.0);
    assert_eq!(at_first, later);
    let (zoomed, at_zoomed) = made(999, 2.0);
    assert_eq!((at_zoomed[0], at_zoomed[2]), (later[0], later[2]));
    assert_eq!(icons(&zoomed), [([10.0, 20.0, 0.0], 10.0)]);
    let (changed, _) = made(1000, 2.0);
    assert_eq!((areas(&first).len(), areas(&changed).len()), (1, 2));
    // Back in time.
    assert_eq!(areas(&made(0, 2.0).0).len(), 1);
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
