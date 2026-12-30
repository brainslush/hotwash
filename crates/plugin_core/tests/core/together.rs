use std::collections::{BTreeMap, BTreeSet};

use hotwash_plugin_api::arrow_array::cast::AsArray;
use hotwash_plugin_api::arrow_array::types::{Int64Type, UInt32Type};
use hotwash_plugin_api::view_core::SampleGap;
use hotwash_plugin_api::Plugin;
use hotwash_plugin_core::Core;
use hotwash_synth::{meetings, Meeting};
use proptest::prelude::*;

use crate::common::Run;

const STEPS: [&str; 6] = ["m4", "m8", "m16", "m32", "m64", "m128"];

/// The markers of a zoom step at each second that has a mark, each as its men.
type Markers = BTreeMap<i64, Vec<Vec<u32>>>;

fn markers(run: &Run, step: &str) -> Markers {
    let made = Core.derive("core.together", run).unwrap();
    let numbers = |name| {
        made.column_by_name(name)
            .unwrap()
            .as_primitive::<UInt32Type>()
    };
    let t = made
        .column_by_name("t")
        .unwrap()
        .as_primitive::<Int64Type>();
    let (id, marker) = (numbers("id"), numbers(step));
    let mut all: BTreeMap<i64, BTreeMap<u32, Vec<u32>>> = BTreeMap::new();
    for i in 0..made.num_rows() {
        let markers = all.entry(t.value(i) / 1000).or_default();
        markers
            .entry(marker.value(i))
            .or_default()
            .push(id.value(i));
    }
    for (name, men) in all.values().flatten() {
        assert_eq!(
            men.iter().min(),
            Some(name),
            "a marker has the number of its lowest man"
        );
    }
    let men = |markers: BTreeMap<u32, Vec<u32>>| markers.into_values().collect();
    all.into_iter()
        .map(|(t, markers)| (t, men(markers)))
        .collect()
}

fn meeting(name: &str) -> Meeting {
    meetings()
        .into_iter()
        .find(|meeting| meeting.name == name)
        .unwrap()
}

/// The markers of a case at 4 m per pixel, its men counted from 0.
fn met(name: &str) -> Markers {
    let meeting = meeting(name);
    let first = meeting.men[0].id;
    let mut all = markers(&Run::meeting(&meeting), "m4");
    for men in all.values_mut().flatten() {
        for man in men {
            *man -= first;
        }
    }
    all
}

/// Squads of 6 that are a marker together.
fn squads(all: &[&[u32]]) -> Vec<Vec<u32>> {
    let men = |squads: &&[u32]| squads.iter().flat_map(|s| s * 6..(s + 1) * 6).collect();
    all.iter().map(men).collect()
}

#[test]
fn who_stands_together_is_one_marker() {
    let meet = met("meet and part");
    for (second, expected) in [
        (0, squads(&[&[0], &[1]])),
        (600, squads(&[&[0, 1]])),
        (1200, squads(&[&[0], &[1]])),
    ] {
        assert_eq!(meet[&second], expected, "meet and part at {second} s");
    }
    assert_eq!(
        met("column")[&600].len(),
        6,
        "not one marker of half a kilometre"
    );
    let flank = met("flank");
    assert_eq!(flank[&100].len(), 1);
    let round = vec![(0..9).collect(), (9..12).collect::<Vec<u32>>()];
    assert_eq!(flank[&600], round, "half a squad goes round");
}

/// The squads they belong to say nothing about it.
#[test]
fn men_of_several_squads_are_one_marker() {
    let mixed = met("mixed teams");
    let teams = |site: fn(u32) -> u32| -> BTreeSet<Vec<u32>> {
        let team = |t| (0..24).filter(|man| site(*man) == t).collect();
        (0..4).map(team).collect()
    };
    let at = |second| mixed[&second].iter().cloned().collect::<BTreeSet<_>>();
    assert_eq!(mixed[&0].len(), 1, "all start together");
    assert_eq!(at(700), teams(|man| man % 4));
    assert_eq!(at(1500), teams(|man| (man % 4 + man / 6) % 4));
    assert_eq!(mixed[&2400].len(), 1, "and come back");
    let helpers = met("two helpers");
    let own = squads(&[&[0], &[1], &[2]]);
    let away = vec![vec![0, 1, 2, 3], (4..12).collect(), (12..18).collect()];
    for (second, expected) in [(100, &own), (600, &away), (1050, &own)] {
        assert_eq!(&helpers[&second], expected, "helpers at {second} s");
    }
}

/// Else men jump from marker to marker without going anywhere.
#[test]
fn nobody_changes_markers_at_the_limit() {
    for (name, count) in [("side by side", 2), ("between two", 3)] {
        let all = met(name);
        let own: Vec<Vec<u32>> = (0..count).map(|s| (s * 6..(s + 1) * 6).collect()).collect();
        assert!(
            all.values().all(|markers| *markers == own),
            "{name}: {all:?}"
        );
    }
}

/// 16 pixels to come together, 48 to part.
#[test]
fn men_stay_together_until_they_are_clearly_apart() {
    let mut run = Run::two_groups();
    run.samples.clear();
    let apart: [f32; 7] = [70.0, 60.0, 100.0, 190.0, 200.0, 100.0, 60.0];
    for (t, east) in (0..).step_by(10_000).zip(apart) {
        run.samples
            .extend([(t, 1, [0.0, 0.0], 0), (t, 2, [east, 0.0], 0)]);
    }
    let count: Vec<usize> = markers(&run, "m4").values().map(Vec::len).take(7).collect();
    assert_eq!(count, [2, 1, 1, 1, 2, 2, 1]);
}

/// Men 1 and 2 stand far from each other, but near enough to stay one marker. Else man 3, who passes
/// by man 2, would take him along and leave him alone.
#[test]
fn who_passes_by_tears_nobody_out_of_a_marker() {
    for (step, east) in [("m4", 160.0), ("m8", 300.0)] {
        let mut run = Run::two_groups();
        run.samples.clear();
        for (t, i) in (0..=200_000).step_by(10_000).zip(0_u8..) {
            let north = 2000.0 - f32::from(i) * 200.0;
            let second = if i == 0 { 40.0 } else { east };
            run.samples.push((t, 1, [0.0, 0.0], 0));
            run.samples.push((t, 2, [second, 0.0], 0));
            run.samples.push((t, 3, [east + 20.0, north], 0));
        }
        for (t, all) in markers(&run, step) {
            let with = all.iter().find(|men| men.contains(&1)).unwrap();
            assert!(with.contains(&2), "{step} at {t} s: {all:?}");
        }
    }
}

/// Else those who stand still would be a marker and single men by turns.
#[test]
fn a_run_with_rare_samples_has_everybody_at_each_mark() {
    let mut run = Run::two_groups();
    run.gap = SampleGap::from_seconds(30.0).unwrap();
    run.samples.retain(|sample| sample.0 % 30_000 == 0);
    let all = markers(&run, "m4");
    let expected = vec![vec![1, 2, 3], vec![5]];
    for t in (0..=180).step_by(10) {
        assert_eq!(all.get(&t), Some(&expected), "at {t} s");
    }
}

#[test]
fn only_living_men_on_foot_of_one_side_are_together() {
    let mut run = Run::two_groups();
    run.kills = vec![(15_000, 2, 5, 5)];
    run.vehicles = vec![(7, "west")];
    for t in (0..=200_000).step_by(10_000) {
        let crew = if t >= 30_000 {
            r#"[[3,"driver"]]"#
        } else {
            "[]"
        };
        run.vehicle_samples.push((t, 7, [30.0, 0.0], crew));
    }
    for sample in run.samples.iter_mut().filter(|s| s.1 == 3 && s.0 >= 30_000) {
        sample.3 = 7;
    }
    let all = markers(&run, "m4");
    assert_eq!(all[&10], [vec![1, 2, 3], vec![5]]);
    assert_eq!(all[&20], [vec![1, 3], vec![5]], "a dead man");
    assert_eq!(all[&30], [vec![1], vec![5]], "a driver");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn zooming_in_only_splits_markers(
        places in prop::collection::vec(prop::collection::vec((0_f32..3000.0, 0_f32..300.0), 12), 1..5),
    ) {
        let mut run = Run {
            groups: vec![(1, "west", "Alpha")],
            men: (1..=12).map(|man| (man, 1, "west", "Bo", false)).collect(),
            ..Run::default()
        };
        for (t, places) in (0..).step_by(10_000).zip(&places) {
            let men = (1..).zip(places);
            run.samples.extend(men.map(|(man, (x, y))| (t, man, [*x, *y], 0)));
        }
        let steps = STEPS.map(|step| markers(&run, step));
        for (fine, coarse) in steps.iter().zip(&steps[1..]) {
            for (t, markers) in fine {
                prop_assert_eq!(markers.iter().map(Vec::len).sum::<usize>(), 12);
                for men in markers {
                    let mut whole = coarse[t].iter();
                    prop_assert!(whole.any(|all| men.iter().all(|man| all.contains(man))));
                }
            }
        }
    }
}
