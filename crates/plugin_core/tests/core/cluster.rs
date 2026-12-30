use hotwash_plugin_api::view_core::{MissionTime, SampleGap};
use hotwash_plugin_api::{Layer, Now, Plugin, Settings, Side, State, SymbolKind, ThingId, Tone};
use hotwash_plugin_core::Core;

use crate::common::{drawn, labels, Run};

const WEST: &str = "west";

/// Men with these numbers, groups and places in m, who stand there from 0 to 200 s. Groups 1 and 2
/// are Alpha and Bravo of the west, 3 is Charlie of the east.
fn standing(men: &[(u32, u32, [f32; 2])]) -> Run {
    let side = |group| if group == 3 { "east" } else { WEST };
    let mut run = Run {
        groups: vec![
            (1, WEST, "Alpha"),
            (2, WEST, "Bravo"),
            (3, "east", "Charlie"),
        ],
        ..Run::default()
    };
    for (man, group, place) in men {
        run.men.push((*man, *group, side(*group), "Bo", false));
        for t in (0..=200_000).step_by(10_000) {
            run.samples.push((t, *man, *place, 0));
        }
    }
    run
}

fn layers(run: &Run, ms: i64, zoom: f32, picked: &[ThingId]) -> Vec<Layer> {
    run.ask_picked(ms, zoom, picked, &[], |scene, now| {
        scene.layers(now).unwrap()
    })
}

/// The things from far, each with where it is to the east.
fn seen(run: &Run, ms: i64, zoom: f32, picked: &[ThingId]) -> Vec<(ThingId, f32)> {
    let all = drawn(&layers(run, ms, zoom, picked));
    let alive = all.into_iter().filter(|d| d.3 != State::Dead);
    alive.map(|d| (d.0, d.1[0])).collect()
}

const CLUSTER: fn(u32) -> ThingId = ThingId::Cluster;

#[test]
fn from_far_near_men_of_a_side_are_one_marker() {
    let run = standing(&[
        (1, 1, [0.0, 0.0]),
        (2, 1, [20.0, 0.0]),
        (3, 2, [40.0, 0.0]),
        (4, 3, [10.0, 0.0]),
        (5, 3, [20.0, 0.0]),
        (6, 2, [900.0, 0.0]),
    ]);
    let near = seen(&run, 60_000, 2.4, &[]);
    assert_eq!(near.len(), 6);
    let far = layers(&run, 60_000, 2.5, &[]);
    let east = Tone::Side(Side::East);
    let west = Tone::Side(Side::West);
    let other = State::Other;
    assert_eq!(
        drawn(&far),
        [
            (ThingId::Man(6), [900.0, 0.0], west, other),
            (CLUSTER(1), [20.0, 0.0], west, other),
            (CLUSTER(4), [15.0, 0.0], east, other),
        ]
    );
    assert_eq!(labels(&far), ["Alpha +1, 3", "Charlie, 2"]);
    let names = far.iter().flat_map(|layer| match layer {
        Layer::Labels(all) => all.entries(),
        _ => &[],
    });
    let whose: Vec<_> = names.filter_map(|label| label.thing).collect();
    assert_eq!(whose, [CLUSTER(1), CLUSTER(4)]);
    let kinds = far.iter().flat_map(|layer| match layer {
        Layer::Symbols(all) => all.entries(),
        _ => &[],
    });
    let kinds: Vec<_> = kinds.map(|symbol| symbol.kind).collect();
    assert_eq!(
        kinds,
        [SymbolKind::Man, SymbolKind::Group, SymbolKind::Group]
    );
}

#[test]
fn a_man_in_a_vehicle_is_in_no_cluster() {
    let mut run = standing(&[(1, 1, [0.0, 0.0]), (2, 1, [5.0, 0.0]), (3, 1, [9.0, 0.0])]);
    run.vehicles = vec![(7, WEST)];
    let crew = r#"[[1,"driver"]]"#;
    run.vehicle_samples = (0..=20).map(|i| (i * 10_000, 7, [0.0; 2], crew)).collect();
    for sample in run.samples.iter_mut().filter(|sample| sample.1 == 1) {
        sample.3 = 7;
    }
    let seen = seen(&run, 60_000, 3.0, &[]);
    assert_eq!(seen, [(ThingId::Vehicle(7), 0.0), (CLUSTER(2), 7.0)]);
}

/// Else the markers would change all the time while a person zooms.
#[test]
fn who_is_together_changes_only_at_a_zoom_step() {
    let men: Vec<_> = (1..=50_u8)
        .map(|n| (n.into(), 1, [f32::from(n) * 20.0, 0.0]))
        .collect();
    let run = standing(&men);
    let count = |zoom| seen(&run, 60_000, zoom, &[]).len();
    assert_eq!(count(2.6), count(4.0));
    assert!(count(4.1) < count(4.0));
    assert_eq!(count(128.0), count(500.0), "the last step goes on");
}

/// Squads mix: beside others, one of six men says nothing of where his squad is.
#[test]
fn a_marker_is_named_mixed_when_its_squads_are_elsewhere() {
    let squad = |first: u32, group, near: u32| {
        (0..6).map(move |i| (first + i, group, [if i < near { 0.0 } else { 900.0 }, 0.0]))
    };
    let named = |near: u32, groups: std::ops::RangeInclusive<u32>| {
        let men: Vec<_> = groups.flat_map(|g| squad(g * 10, g, near)).collect();
        labels(&layers(&standing(&men), 60_000, 3.0, &[]))[0].clone()
    };
    assert_eq!(named(1, 1..=2), "Mixed, 2");
    assert_eq!(named(2, 1..=1), "Alpha, 2", "nobody else is there");
    assert_eq!(named(3, 1..=1), "Alpha, 3");
    assert_eq!(named(6, 1..=2), "Alpha +1, 12");
}

#[test]
fn a_filter_takes_men_out_of_markers_and_regroups_nobody() {
    let run = standing(&[
        (1, 1, [0.0, 0.0]),
        (2, 1, [60.0, 0.0]),
        (3, 2, [100.0, 0.0]),
    ]);
    let things = |chosen| {
        let layers = run.ask(60_000, 3.0, chosen, |scene, now| scene.layers(now));
        drawn(&layers.unwrap())
            .into_iter()
            .map(|d| d.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(things(&[]), [ThingId::Man(1), CLUSTER(2)]);
    assert_eq!(
        things(&[("group", "1")]),
        [ThingId::Man(1), ThingId::Man(2)]
    );
}

/// It comes later than the men, and a server may not make it.
#[test]
fn without_the_table_men_are_single() {
    let run = standing(&[(1, 1, [0.0, 0.0]), (2, 1, [10.0, 0.0])]);
    let tables = run.tables_it(|read| read.table != "core.together");
    let scene = Core.scene(&tables, SampleGap::default()).unwrap();
    let settings = Settings::new(&Core.options(&tables), []);
    let t = MissionTime::try_from(60_000).unwrap();
    let now = Now::new(t, 3.0, &[], &settings);
    assert_eq!(drawn(&scene.layers(&now).unwrap()).len(), 2);
    // A link may name one before that. Later it is known who is in it.
    assert_eq!(scene.picks(&now, CLUSTER(1)), []);
}

/// Else a marker would flicker when a man walks along its edge.
#[test]
fn who_is_together_changes_only_at_a_mark() {
    let mut run = standing(&[(1, 1, [0.0, 0.0]), (2, 1, [100.0, 0.0])]);
    for sample in run.samples.iter_mut().filter(|s| s.1 == 2 && s.0 >= 70_000) {
        sample.2[0] = 60.0;
    }
    let count = |ms| seen(&run, ms, 3.0, &[]).len();
    assert_eq!([count(69_900), count(70_000)], [2, 1]);
    // The dead leave at once.
    run.kills = vec![(62_000, 2, 0, 0)];
    assert_eq!(seen(&run, 62_000, 3.0, &[]), [(ThingId::Man(1), 0.0)]);
}

/// Else the marker would stand between where they were and where they are.
#[test]
fn who_jumps_leaves_his_marker_at_once() {
    let mut run = standing(&[
        (1, 1, [0.0, 0.0]),
        (2, 1, [10.0, 0.0]),
        (3, 1, [20.0, 0.0]),
        (4, 1, [30.0, 0.0]),
    ]);
    let jumps = |sample: &&mut (i64, u32, [f32; 2], u32)| sample.1 > 2 && sample.0 > 100_000;
    for sample in run.samples.iter_mut().filter(jumps) {
        sample.2[0] += 5000.0;
    }
    let landed = [
        (102_000, 3, [5020.0, 0.0], 0),
        (102_000, 4, [5030.0, 0.0], 0),
    ];
    run.samples.extend(landed);
    let (man, left) = (ThingId::Man, (CLUSTER(1), 5.0));
    for ms in [103_000, 109_000] {
        let seen = seen(&run, ms, 3.0, &[]);
        assert_eq!(seen, [(man(3), 5020.0), (man(4), 5030.0), left], "{ms}");
    }
    assert_eq!(seen(&run, 110_000, 3.0, &[]), [left, (CLUSTER(3), 5025.0)]);
}

/// He has no place at the last mark.
#[test]
fn who_appears_after_a_mark_is_alone_until_the_next() {
    let mut run = standing(&[(1, 1, [0.0, 0.0])]);
    run.men.push((2, 1, WEST, "Bo", false));
    run.samples
        .extend((61..=80).map(|s| (s * 1000, 2, [30.0, 0.0], 0)));
    let count = |ms| seen(&run, ms, 3.0, &[]).len();
    assert_eq!([62_000, 69_000, 70_000].map(count), [2, 2, 1]);
}

#[test]
fn a_click_on_a_marker_picks_its_men() {
    let mut run = standing(&[
        (1, 1, [0.0, 0.0]),
        (2, 2, [10.0, 0.0]),
        (3, 2, [900.0, 0.0]),
        (4, 1, [1800.0, 0.0]),
        (5, 2, [1800.0, 0.0]),
        (6, 2, [2700.0, 0.0]),
    ]);
    run.vehicles = vec![(7, WEST)];
    let crew = r#"[[4,"driver"],[5,"cargo"]]"#;
    let sample = |i: i64| (i * 10_000, 7, [1800.0, 0.0], crew);
    run.vehicle_samples = (0..=20).map(sample).collect();
    for sample in run.samples.iter_mut().filter(|s| [4, 5].contains(&s.1)) {
        sample.3 = 7;
    }
    run.kills = vec![(50_000, 6, 0, 0)];
    let picks = |run: &Run, thing| run.ask(60_000, 3.0, &[], |scene, now| scene.picks(now, thing));
    let men = |men: &[u32]| men.iter().copied().map(ThingId::Man).collect::<Vec<_>>();
    assert_eq!(picks(&run, CLUSTER(1)), men(&[1, 2]));
    assert_eq!(picks(&run, CLUSTER(4)), men(&[4, 5]), "in a vehicle");
    assert_eq!(picks(&run, CLUSTER(6)), men(&[6]), "dead");
    assert_eq!(picks(&run, CLUSTER(99)), [], "unknown");
    assert_eq!(picks(&run, ThingId::Man(1)), men(&[1]));
}

#[test]
fn the_ring_is_on_every_marker_with_a_picked_man() {
    let mut run = standing(&[
        (1, 1, [0.0, 0.0]),
        (2, 2, [10.0, 0.0]),
        (3, 1, [900.0, 0.0]),
        (4, 2, [900.0, 0.0]),
        (5, 1, [1800.0, 0.0]),
        (6, 2, [2700.0, 0.0]),
    ]);
    run.vehicles = vec![(7, WEST)];
    let sample = |i: i64| (i * 10_000, 7, [1800.0, 0.0], r#"[[5,"driver"]]"#);
    run.vehicle_samples = (0..=20).map(sample).collect();
    for sample in run.samples.iter_mut().filter(|sample| sample.1 == 5) {
        sample.3 = 7;
    }
    let ringed = |zoom, picked| {
        let layers = layers(&run, 60_000, zoom, &[picked]);
        let all = layers.iter().flat_map(|layer| match layer {
            Layer::Symbols(all) => all.entries(),
            _ => &[],
        });
        let all = all.filter(|symbol| symbol.is_picked);
        all.filter_map(|symbol| symbol.thing).collect::<Vec<_>>()
    };
    let (man, vehicle) = (ThingId::Man, ThingId::Vehicle(7));
    let squad = ThingId::Group(1);
    assert_eq!(ringed(3.0, squad), [vehicle, CLUSTER(1), CLUSTER(3)]);
    assert_eq!(ringed(2.0, squad), [vehicle, man(1), man(3)]);
    assert_eq!(ringed(3.0, man(2)), [CLUSTER(1)]);
    assert_eq!(ringed(3.0, man(5)), [vehicle]);
}

/// So one sees a man leave before he has a marker of his own.
#[test]
fn who_is_away_from_his_marker_has_a_dot() {
    let mut run = standing(&[(1, 1, [0.0, 0.0]), (2, 1, [0.0, 0.0]), (3, 1, [0.0, 0.0])]);
    // From 10 to 100 s he is 120 m away; the marker is in their middle.
    let away = |sample: &&mut (i64, u32, [f32; 2], u32)| sample.1 == 3 && sample.0 >= 10_000;
    for sample in run.samples.iter_mut().filter(away) {
        sample.2[0] = 120.0;
    }
    let dots = |zoom| {
        let layers = layers(&run, 60_000, zoom, &[]);
        let dots = layers.into_iter().find_map(|layer| match layer {
            Layer::Points(all) if all.id() == "men-away" => Some(all),
            _ => None,
        });
        let dots = dots.unwrap();
        let dots = dots.entries().iter();
        let dots = dots.map(|dot| (dot.thing, dot.place[0], dot.tone));
        dots.collect::<Vec<_>>()
    };
    let one = |man, east| (Some(ThingId::Man(man)), east, Tone::Side(Side::West));
    assert_eq!(dots(4.0), [one(1, 0.0), one(2, 0.0), one(3, 120.0)]);
    // Under the marker at this zoom.
    assert_eq!(dots(8.0), [one(3, 120.0)]);
    assert_eq!(dots(2.0), [], "everybody has a symbol");
}

#[test]
fn several_picked_men_have_a_line_for_each_squad() {
    let mut run = standing(&[
        (1, 1, [0.0, 0.0]),
        (2, 1, [10.0, 0.0]),
        (3, 1, [900.0, 0.0]),
        (4, 1, [900.0, 0.0]),
        (5, 2, [20.0, 0.0]),
        (6, 77, [30.0, 0.0]),
    ]);
    run.kills = vec![(50_000, 4, 0, 0)];
    let told = |picked: &[ThingId]| {
        let facts = run.ask_picked(60_000, 3.0, picked, &[], |scene, now| scene.about(now));
        let text = facts.iter().map(|f| format!("{}: {}", f.label, f.text));
        text.collect::<Vec<_>>()
    };
    let bravo = "Bravo: 1 man, West";
    let men = [6, 5, 4, 2, 1, 99].map(ThingId::Man);
    let some = ["Alpha: 2 of 3 men, West", bravo, "No group: 1 man, West"];
    assert_eq!(told(&men), some);
    let groups = [ThingId::Group(1), ThingId::Group(2)];
    assert_eq!(told(&groups), ["Alpha: 3 men, West", bravo]);
}

#[test]
fn a_card_of_a_marker_tells_its_squads() {
    let run = standing(&[
        (1, 1, [0.0, 0.0]),
        (2, 1, [20.0, 0.0]),
        (3, 2, [40.0, 0.0]),
        (4, 1, [900.0, 0.0]),
    ]);
    let facts = run.ask_picked(60_000, 3.0, &[], &[], |scene, now| {
        scene.brief(now, CLUSTER(1))
    });
    let facts = facts.iter().map(|f| format!("{}: {}", f.label, f.text));
    let want = ["Alpha: 2 of 3 men, West", "Bravo: 1 man, West"];
    assert_eq!(facts.collect::<Vec<_>>(), want);
}
