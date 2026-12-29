use hotwash_plugin_api::{Layer, Line, Tone};

use hotwash_plugin_api::view_core::SampleGap;
use hotwash_plugin_api::{Need, Plugin as _};
use hotwash_plugin_core::Core;

use crate::common::Run;

/// Man 1 shoots at 10 s, man 5 at 60 s.
fn run() -> Run {
    Run {
        shots: vec![
            (10_000, 1, [100.0, 100.0], 0.0, Some([150.0, 130.0])),
            (60_000, 5, [100.0, 100.0], 90.0, None),
        ],
        ..Run::two_groups()
    }
}

fn shots(run: &Run, ms: i64, chosen: &[(&str, &str)]) -> Vec<Line> {
    let layers = run.layers(ms, chosen);
    let lines = layers.iter().flat_map(|layer| match layer {
        Layer::Lines(all) if all.id() == "shots" => all.entries().to_vec(),
        _ => vec![],
    });
    lines.collect()
}

#[test]
fn a_shot_fades_over_two_seconds() {
    for (ms, want) in [
        (9_999, None),
        (10_000, Some(1.0)),
        (11_000, Some(0.5)),
        (11_999, Some(0.0005)),
        (12_000, None),
    ] {
        let all = shots(&run(), ms, &[]);
        let strength = all.first().map(|line| line.strength.get());
        match (strength, want) {
            (Some(is), Some(want)) => assert!((is - want).abs() < 1e-6, "{is} at {ms}"),
            (is, want) => assert_eq!(is, want, "at {ms}"),
        }
    }
    let line = &shots(&run(), 10_000, &[])[0];
    assert_eq!(line.points, [[100.0, 100.0, 0.0], [150.0, 130.0, 0.0]]);
    assert_eq!(line.tone, Tone::Shot);
}

#[test]
fn a_shot_without_an_impact_is_200_m_long() {
    let line = &shots(&run(), 60_000, &[])[0];
    let [x, y, _] = line.points[1];
    assert!(
        (x - 300.0).abs() < 0.01 && (y - 100.0).abs() < 0.01,
        "{x}, {y}"
    );
}

#[test]
fn a_shot_is_filtered_by_its_shooter() {
    let count = |ms, chosen: &[(&str, &str)]| shots(&run(), ms, chosen).len();
    assert_eq!(count(10_000, &[("side", "west")]), 1);
    assert_eq!(count(60_000, &[("side", "west")]), 0);
    assert_eq!(count(60_000, &[("group", "2")]), 1);
    assert_eq!(count(10_000, &[("shots", "off")]), 0);
}

#[test]
fn a_shot_with_a_place_that_is_no_number_costs_only_itself() {
    let mut run = run();
    run.shots.push((10_000, 1, [f32::NAN, 0.0], 0.0, None));
    assert_eq!(shots(&run, 10_000, &[]).len(), 1);
}

/// They are most of a minute's rows, so the page shows the men before them.
#[test]
fn the_men_show_without_the_shots() {
    let must = run().tables_it(|read| read.need == Need::Must);
    assert!(must.table("core.shot").is_err());
    assert!(Core.scene(&must, SampleGap::default()).is_ok());
}
