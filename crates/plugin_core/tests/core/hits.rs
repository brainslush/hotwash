use hotwash_plugin_api::{Layer, Line, Side, ThingId, Tone};

use crate::common::{lines, Run};

const CLOSE: f32 = 1.0;
const FAR: f32 = 1.1;
const WEST: Tone = Tone::Side(Side::West);

fn killed(kill: (i64, u32, u32, u32)) -> Run {
    Run {
        kills: vec![kill],
        ..Run::two_groups()
    }
}

fn layers(run: &Run, ms: i64, zoom: f32, picked: Option<u32>, side: &str) -> Vec<Layer> {
    let picked: Vec<ThingId> = picked.map(ThingId::Man).into_iter().collect();
    let chosen = [("side", side)];
    let layers = run.ask_picked(ms, zoom, &picked, &chosen, |scene, now| scene.layers(now));
    layers.unwrap()
}

fn rings(layers: &[Layer]) -> Vec<Line> {
    lines(layers, "hits")
}

/// The lines from killer to victim close up.
fn kill_lines(run: &Run, ms: i64) -> Vec<Line> {
    lines(&run.layers(ms, &[]), "kill-lines")
}

#[test]
fn a_hit_shows_a_ring_for_a_second() {
    let run = Run {
        hits: vec![(60_000, 5, 1), (60_100, 5, 1)],
        ..Run::two_groups()
    };
    for (ms, count) in [(59_999, 0), (60_000, 1), (61_099, 1), (61_100, 0)] {
        assert_eq!(rings(&run.layers(ms, &[])).len(), count, "at {ms}");
    }
    let ring = &rings(&run.layers(60_000, &[]))[0];
    let far = |point: &[f32; 3]| (point[0] - 50.0).hypot(point[1]);
    assert!(ring
        .points
        .iter()
        .all(|point| (far(point) - 20.0).abs() < 0.01));
    assert_eq!(ring.points.first(), ring.points.last());
}

#[test]
fn a_kill_shows_a_line_from_the_killer() {
    let run = killed((60_000, 5, 1, 1));
    for (ms, count) in [(59_999, 0), (60_000, 1), (64_999, 1), (65_000, 0)] {
        assert_eq!(kill_lines(&run, ms).len(), count, "at {ms}");
    }
    let line = &kill_lines(&run, 60_000)[0];
    assert_eq!(line.points, [[10.0, 0.0, 0.0], [50.0, 0.0, 0.0]]);
    assert!(line.arrow && line.tone == WEST);
}

#[test]
fn the_line_starts_where_the_killer_was() {
    let mut on_foot = killed((60_000, 5, 1, 1));
    for sample in &mut on_foot.samples {
        if sample.1 == 1 && sample.0 > 60_000 {
            sample.2 = [14.0, 0.0];
        }
    }
    let mut dies_too = killed((60_000, 5, 1, 1));
    dies_too.kills.push((61_000, 1, 0, 0));
    let mut driving = killed((60_000, 5, 7, 1));
    driving.vehicles = vec![(7, "west")];
    for t in (0..=200_000).step_by(10_000) {
        let crew = r#"[[1,"driver"]]"#;
        driving.vehicle_samples.push((t, 7, [100.0, 0.0], crew));
    }
    for sample in driving.samples.iter_mut().filter(|sample| sample.1 == 1) {
        sample.3 = 7;
    }
    let mut unknown_gunner = killed((60_000, 5, 7, 0));
    unknown_gunner.vehicles.clone_from(&driving.vehicles);
    unknown_gunner
        .vehicle_samples
        .clone_from(&driving.vehicle_samples);
    for (what, run, want) in [
        ("he walks on", on_foot, 10.0),
        ("he dies too", dies_too, 10.0),
        ("he drives", driving, 100.0),
        ("only his vehicle is known", unknown_gunner, 100.0),
    ] {
        let line = &kill_lines(&run, 62_000)[0];
        assert_eq!((line.points[0][0], line.tone), (want, WEST), "{what}");
    }
}

#[test]
fn no_line_without_a_killer() {
    // He drove against a wall: it would look like a shot from beside him.
    let mut crashed = killed((60_000, 5, 7, 0));
    crashed.vehicles = vec![(7, "east")];
    crashed.vehicle_samples = vec![(55_000, 7, [51.0, 0.0], r#"[[5,"driver"]]"#)];
    let mut nowhere = killed((60_000, 5, 9, 9));
    nowhere.men.push((9, 1, "west", "Zoe", false));
    for run in [
        killed((60_000, 5, 0, 0)),
        killed((60_000, 5, 5, 5)),
        crashed,
        nowhere,
    ] {
        assert_eq!(kill_lines(&run, 60_000), []);
    }
}

#[test]
fn from_far_only_what_concerns_the_picked_one() {
    let run = Run {
        hits: vec![(60_000, 3, 5)],
        ..killed((60_000, 5, 1, 1))
    };
    for (picked, want) in [
        (None, (0, 0)),
        (Some(1), (1, 0)),
        (Some(5), (1, 0)),
        (Some(3), (0, 1)),
        (Some(2), (0, 0)),
    ] {
        let all = layers(&run, 60_000, FAR, picked, "all");
        let is = (lines(&all, "kill-lines").len(), rings(&all).len());
        assert_eq!(is, want, "{picked:?}");
    }
}

#[test]
fn a_kill_line_shows_if_one_of_the_two_passes() {
    let mut run = Run {
        hits: vec![(60_000, 3, 5)],
        ..killed((60_000, 5, 1, 1))
    };
    run.groups.push((3, "guer", "Charlie"));
    run.men.push((8, 3, "guer", "Hugo", false));
    for (side, want) in [("west", (1, 1)), ("east", (1, 0)), ("guer", (0, 0))] {
        let all = layers(&run, 60_000, CLOSE, None, side);
        let is = (lines(&all, "kill-lines").len(), rings(&all).len());
        assert_eq!(is, want, "{side}");
    }
    let off = run.layers(60_000, &[("hits", "off")]);
    assert!(lines(&off, "kill-lines").is_empty() && rings(&off).is_empty());
}
