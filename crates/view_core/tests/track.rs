//! The playback rules, one test each.
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]

use hotwash_view_core::{
    MissionTime, Place, Sample, SampleGap, TimeError, TimeWindow, Track, TrackError,
};
use proptest::prelude::*;

fn time(ms: i64) -> MissionTime {
    MissionTime::try_from(ms).unwrap()
}

/// A man going east at `vx`, facing north.
fn sample(ms: i64, x: f32, vx: f32) -> Sample {
    Sample {
        t: time(ms),
        x,
        y: 0.0,
        z: 0.0,
        heading: 0.0,
        vx,
        vy: 0.0,
    }
}

fn track(samples: Vec<Sample>) -> Track {
    Track::new(samples, SampleGap::default()).unwrap()
}

#[test]
fn a_time_is_never_negative() {
    assert_eq!(MissionTime::try_from(-1), Err(TimeError::Negative(-1)));
    assert_eq!(time(0).ms(), 0);
}

#[test]
fn a_window_runs_forward() {
    assert!(TimeWindow::new(time(5), time(5)).is_err());
    let window = TimeWindow::new(time(4000), time(6000)).unwrap();
    assert!(window.contains(time(4000)) && !window.contains(time(6000)));
    assert_eq!(window.with_lead(1000).from(), time(3000));
    assert_eq!(window.with_lead(10_000).from(), time(0));
}

#[test]
fn a_sample_gap_is_a_positive_time() {
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, 3601.0] {
        assert!(SampleGap::from_seconds(bad).is_err(), "{bad}");
    }
    assert_eq!(SampleGap::from_seconds(10.0).unwrap().reach_ms(), 11_000);
}

#[test]
fn a_place_lies_on_the_line_between_two_samples() {
    let track = track(vec![sample(0, 0.0, 20.0), sample(1000, 10.0, 0.0)]);
    assert_eq!(track.at(time(250)).unwrap().x, 2.5);
}

#[test]
fn a_heading_turns_the_short_way() {
    let mut from = sample(0, 0.0, 0.0);
    let mut to = sample(1000, 0.0, 0.0);
    for (a, b, half) in [(350.0, 10.0, 0.0), (10.0, 350.0, 0.0), (90.0, 180.0, 135.0)] {
        (from.heading, to.heading) = (a, b);
        let place = track(vec![from, to]).at(time(500)).unwrap();
        assert_eq!(place.heading, half, "{a} to {b}");
    }
}

#[test]
fn nobody_is_there_before_the_first_sample() {
    assert_eq!(track(vec![sample(100, 0.0, 0.0)]).at(time(99)), None);
    assert_eq!(track(vec![]).at(time(0)), None);
}

#[test]
fn after_the_last_sample_he_moves_on_for_the_gap() {
    let track = track(vec![sample(0, 0.0, 2.0)]);
    let x = |ms| track.at(time(ms)).map(|p: Place| p.x);
    assert_eq!(x(10_000), Some(20.0));
    assert!(x(11_000).is_some());
    assert_eq!(x(11_001), None);
}

#[test]
fn a_teleport_is_a_jump_not_a_glide() {
    // Expected at x 8 after 8 s; found 50 m from there, then more.
    for (found, at_half) in [(58.0, 29.0), (59.0, 4.0)] {
        let track = track(vec![sample(0, 0.0, 1.0), sample(8000, found, 0.0)]);
        assert_eq!(track.at(time(4000)).unwrap().x, at_half);
        assert_eq!(track.at(time(8000)).unwrap().x, found);
    }
    let mut north = sample(8000, 0.0, 0.0);
    north.y = 3000.0;
    let track = track(vec![sample(0, 0.0, 0.0), north]);
    assert_eq!(track.at(time(7999)).unwrap().y, 0.0);
}

#[test]
fn nobody_is_there_in_a_hole_longer_than_the_gap() {
    let track = track(vec![sample(0, 0.0, 0.0), sample(60_000, 0.0, 0.0)]);
    let there = |ms| track.at(time(ms)).is_some();
    assert!(there(11_000) && !there(11_001) && !there(59_999) && there(60_000));
}

const NOWHERE: [Vec<f32>; 0] = [];

/// East of each corner of each piece.
fn corners(track: &Track, from: i64, to: i64) -> Vec<Vec<f32>> {
    let way = track.way(time(from), time(to));
    let east = |piece: &Vec<Place>| piece.iter().map(|place| place.x).collect();
    way.iter().map(east).collect()
}

#[test]
fn the_way_goes_through_the_samples_between() {
    let track = track(vec![
        sample(0, 0.0, 1.0),
        sample(4000, 4.0, 1.0),
        sample(8000, 8.0, 1.0),
    ]);
    assert_eq!(corners(&track, 2000, 6000), [[2.0, 4.0, 6.0]]);
    assert_eq!(corners(&track, 6000, 2000), NOWHERE);
}

#[test]
fn the_way_breaks_at_a_jump() {
    let still = |(ms, x)| sample(ms, x, 0.0);
    let samples = [(0, 0.0), (4000, 0.0), (8000, 500.0), (12_000, 500.0)];
    let track = track(samples.map(still).to_vec());
    let way = corners(&track, 0, 12_000);
    assert_eq!(way, [vec![0.0, 0.0, 0.0], vec![500.0, 500.0]]);
}

#[test]
fn the_way_ends_where_nobody_is_known() {
    let track = track(vec![sample(0, 0.0, 1.0), sample(5000, 5.0, 1.0)]);
    assert_eq!(corners(&track, 0, 60_000), [[0.0, 5.0, 16.0]]);
    assert_eq!(corners(&track, 20_000, 60_000), NOWHERE);
}

#[test]
fn of_two_samples_at_one_time_the_later_counts() {
    let track = track(vec![sample(100, 1.0, 0.0), sample(100, 2.0, 0.0)]);
    assert_eq!(track.at(time(100)).unwrap().x, 2.0);
    assert_eq!(corners(&track, 0, 100), [[2.0]]);
}

#[test]
fn samples_out_of_order_or_not_finite_are_refused() {
    let gap = SampleGap::default();
    assert_eq!(
        Track::new(vec![sample(5, 0.0, 0.0), sample(4, 0.0, 0.0)], gap).unwrap_err(),
        TrackError::OutOfOrder { index: 1 }
    );
    assert_eq!(
        Track::new(vec![sample(5, f32::NAN, 0.0)], gap).unwrap_err(),
        TrackError::NotFinite { index: 0 }
    );
}

type Row = (i64, [f32; 6]);

fn any_track(rows: Vec<Row>) -> Option<Track> {
    let mut samples: Vec<Sample> = rows
        .into_iter()
        .map(|(t, [x, y, z, heading, vx, vy])| Sample {
            t: time(t),
            x,
            y,
            z,
            heading,
            vx,
            vy,
        })
        .collect();
    samples.sort_by_key(|s| s.t);
    Track::new(samples, SampleGap::default()).ok()
}

proptest! {
    #[test]
    fn the_way_begins_and_ends_where_he_is(
        rows in prop::collection::vec((0i64..40_000, any::<[f32; 6]>()), 1..20),
        from in 0i64..60_000,
        long in 0i64..30_000,
    ) {
        let Some(track) = any_track(rows) else { return Ok(()) };
        let (from, to) = (time(from), time(from + long));
        let way = track.way(from, to);
        prop_assert!(way.iter().all(|piece| !piece.is_empty()));
        if let Some(there) = track.at(from) {
            prop_assert_eq!(way[0][0], there);
        }
        if let Some(there) = track.at(to) {
            prop_assert_eq!(way.last().and_then(|piece| piece.last()), Some(&there));
        }
    }

    #[test]
    fn a_place_is_always_finite(
        rows in prop::collection::vec((0i64..100_000, any::<[f32; 6]>()), 0..20),
        at in 0i64..200_000,
    ) {
        if let Some(p) = any_track(rows).and_then(|t| t.at(time(at))) {
            prop_assert!([p.x, p.y, p.z, p.heading].iter().all(|v| v.is_finite()));
            prop_assert!((0.0..360.0).contains(&p.heading));
        }
    }
}
