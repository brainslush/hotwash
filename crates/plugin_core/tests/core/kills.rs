use hotwash_plugin_api::view_core::MissionTime;
use hotwash_plugin_api::{Mark, Plugin, Side, ThingId, Tone};
use hotwash_plugin_core::{Core, Kills};

use crate::common::Run;

fn t(ms: i64) -> MissionTime {
    MissionTime::try_from(ms).unwrap()
}

/// Vehicle 7, recorded as east, was last driven by man 1; nobody was ever in 8.
fn run(kills: Vec<(i64, u32, u32, u32)>) -> Run {
    Run {
        vehicles: vec![(7, "east"), (8, "civ")],
        vehicle_samples: vec![
            (0, 7, [0.0, 0.0], r#"[[1,"driver"]]"#),
            (0, 8, [0.0, 0.0], "[]"),
        ],
        kills,
        ..Run::two_groups()
    }
}

#[test]
fn every_kill_is_a_mark_in_the_victims_side() {
    let run = run(vec![
        (10_000, 5, 1, 1),
        (20_000, 7, 5, 5),
        (30_000, 8, 5, 5),
        (40_000, 5, 1, 1),
        // Nobody the run knows.
        (50_000, 99, 1, 1),
        (60_000, 0, 1, 1),
    ]);
    let marks = Core.marks(&run.tables()).unwrap();
    let mark = |ms, side| Mark {
        t: t(ms),
        tone: Tone::Side(side),
    };
    let want = [
        mark(10_000, Side::East),
        mark(20_000, Side::West),
        mark(30_000, Side::Civilian),
    ];
    assert_eq!(marks, want);
}

#[test]
fn who_killed_whom() {
    for (kill, want) in [
        ((9_000, 5, 1, 1), "Anna › Egon"),
        // Shot from a vehicle by a man, and by nobody known.
        ((9_000, 5, 7, 1), "Anna › Egon"),
        ((9_000, 5, 7, 0), "Truck › Egon"),
        ((9_000, 7, 5, 5), "Egon › Truck"),
        ((9_000, 5, 0, 0), "Egon died"),
        ((9_000, 5, 5, 5), "Egon died"),
        ((9_000, 5, 99, 99), "Egon died"),
        ((9_000, 7, 0, 0), "Truck was destroyed"),
    ] {
        let kills = Kills::of(&run(vec![kill]).tables()).unwrap();
        assert_eq!(kills.all()[0].text, want, "{kill:?}");
    }
}

#[test]
fn the_last_kills_come_newest_first() {
    let mut many = Run::default();
    for (number, at) in (1..=25).zip((3_000..).step_by(1000)) {
        many.men.push((number, 1, "west", "Someone", false));
        many.kills.push((at, number, 0, 0));
    }
    let kills = Kills::of(&many.tables()).unwrap();
    let last = kills.last_before(t(27_000), 20);
    let men: Vec<ThingId> = last.iter().map(|kill| kill.victim).collect();
    // The kill of man 25 is at 27 s, so it is not before it.
    assert_eq!(men, (5..=24).rev().map(ThingId::Man).collect::<Vec<_>>());
    assert_eq!(last[0].five_seconds_before(), t(21_000));
    assert_eq!(kills.all()[0].five_seconds_before(), t(0));
}
