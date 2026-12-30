use hotwash_plugin_api::{Line, Side, ThingId, Tone};

use crate::common::{lines, Run};

const CLOSE: f32 = 1.0;
const FAR: f32 = 1.1;
const WEST: Tone = Tone::Side(Side::West);
const EAST: Tone = Tone::Side(Side::East);

/// Man 1 of the west walks 1 m/s to the east from (0, 0), man 5 of the east 1 m/s from (0, 100).
fn walking() -> Run {
    let mut run = Run::two_groups();
    run.men.retain(|man| man.0 == 1 || man.0 == 5);
    run.samples.clear();
    for (second, x) in (0..=90).zip(0_u8..) {
        for (man, y) in [(1, 0.0), (5, 100.0)] {
            run.samples.push((second * 1000, man, [f32::from(x), y], 0));
        }
    }
    run
}

fn trails(
    run: &Run,
    ms: i64,
    zoom: f32,
    picked: Option<u32>,
    chosen: &[(&str, &str)],
) -> Vec<Line> {
    let picked: Vec<ThingId> = picked.map(ThingId::Man).into_iter().collect();
    let layers = run.ask_picked(ms, zoom, &picked, chosen, |scene, now| scene.layers(now));
    let layers = layers.unwrap();
    let of = |id| lines(&layers, id);
    [of("trails"), of("trail-ends"), of("paths"), of("path-ends")].concat()
}

/// The whole metres from which to which the lines of a side go.
fn ends(lines: &[Line], tone: Tone) -> Option<(f32, f32)> {
    let mine = lines.iter().filter(|line| line.tone == tone);
    let east = mine.flat_map(|line| line.points.iter().map(|point| point[0].round()));
    let ends = east.map(|x| (x, x));
    ends.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

#[test]
fn close_up_everybody_has_a_trail() {
    let all = trails(&walking(), 60_000, CLOSE, None, &[]);
    assert_eq!(ends(&all, WEST), Some((30.0, 60.0)));
    assert_eq!(ends(&all, EAST), Some((30.0, 60.0)));
    let strength_at = |x: f32| {
        let has =
            |line: &&Line| line.points[0][0] <= x && x <= line.points[line.points.len() - 1][0];
        all.iter().find(has).unwrap().strength.get()
    };
    assert!(strength_at(32.0) < strength_at(47.0) && strength_at(47.0) < strength_at(58.0));
}

#[test]
fn from_far_only_the_picked_one_has_a_trail() {
    let of = |picked| {
        let all = trails(&walking(), 60_000, FAR, picked, &[]);
        (ends(&all, WEST).is_some(), ends(&all, EAST).is_some())
    };
    assert_eq!(of(None), (false, false));
    assert_eq!(of(Some(1)), (true, false));
}

#[test]
fn a_trail_begins_with_the_run() {
    let all = trails(&walking(), 5000, CLOSE, None, &[]);
    assert_eq!(ends(&all, WEST), Some((0.0, 5.0)));
    assert_eq!(trails(&walking(), 0, CLOSE, None, &[]), []);
}

#[test]
fn the_trail_of_a_dead_man_ends_where_he_fell() {
    let run = Run {
        kills: vec![(50_000, 1, 5, 5)],
        ..walking()
    };
    for (ms, zoom, picked, want) in [
        (60_000, CLOSE, None, Some((30.0, 50.0))),
        (81_000, CLOSE, None, None),
        (60_000, FAR, Some(1), Some((0.0, 50.0))),
        (351_000, FAR, Some(1), None),
    ] {
        let all = trails(&run, ms, zoom, picked, &[]);
        assert_eq!(ends(&all, WEST), want, "{ms} at {zoom}");
    }
}

/// Man 1 drives vehicle 7, which is 200 m to the east of where he would walk.
fn driving() -> Run {
    let mut run = walking();
    run.vehicles = vec![(7, "west")];
    for sample in run.samples.iter_mut().filter(|sample| sample.1 == 1) {
        sample.3 = 7;
        let place = [sample.2[0] + 200.0, 0.0];
        run.vehicle_samples
            .push((sample.0, 7, place, r#"[[1,"driver"]]"#));
    }
    run
}

#[test]
fn a_man_in_a_vehicle_has_its_trail() {
    let run = driving();
    for (zoom, picked, from) in [(CLOSE, None, 230.0), (FAR, Some(1), 200.0)] {
        let all = trails(&run, 60_000, zoom, picked, &[]);
        assert_eq!(ends(&all, WEST), Some((from, 260.0)), "at {zoom}");
    }
    assert_eq!(trails(&run, 60_000, FAR, None, &[]), []);
}

#[test]
fn trails_follow_filter_and_switch() {
    let run = walking();
    let east = [("side", "east")];
    let all = trails(&run, 60_000, CLOSE, None, &east);
    assert!(ends(&all, WEST).is_none() && ends(&all, EAST).is_some());
    assert_eq!(trails(&run, 60_000, FAR, Some(1), &east), []);
    assert_eq!(trails(&run, 60_000, CLOSE, None, &[("trails", "off")]), []);
}

#[test]
fn who_dies_in_a_vehicle_that_goes_on_keeps_its_trail_until_then() {
    let mut run = Run {
        kills: vec![(50_000, 1, 5, 5)],
        ..driving()
    };
    // Where he is drawn when he is dead.
    for sample in run.samples.iter_mut().filter(|sample| sample.1 == 1) {
        sample.2[0] += 200.0;
    }
    let all = trails(&run, 60_000, FAR, Some(1), &[]);
    assert_eq!(ends(&all, WEST), Some((200.0, 250.0)));
}

/// The page draws only again what has changed.
#[test]
fn between_two_marks_only_the_end_of_a_trail_changes() {
    let old = |ms| lines(&walking().layers(ms, &[]), "trails");
    assert_eq!(old(60_100), old(69_900));
    assert_ne!(old(69_900), old(70_100));
}
