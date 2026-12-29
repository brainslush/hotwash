use hotwash_plugin_api::{Plugin, Side, State, ThingId, Tone};
use hotwash_plugin_core::Core;

use crate::common::{drawn, labels, Drawn, Run};

const WEST: Tone = Tone::Side(Side::West);
const EAST: Tone = Tone::Side(Side::East);
const DRIVER: &str = r#"[[1,"driver"]]"#;

fn things(all: &[Drawn]) -> Vec<ThingId> {
    all.iter().map(|d| d.0).collect()
}

fn tone(all: &[Drawn], thing: ThingId) -> Tone {
    all.iter().find(|d| d.0 == thing).unwrap().2
}

/// Man 1 drives vehicle 7 from 50 s on; it is at (100, 0) and recorded as east.
fn driving() -> Run {
    let mut run = Run::two_groups();
    run.vehicles = vec![(7, "east")];
    for t in (0..=200_000).step_by(10_000) {
        let crew = if t < 50_000 { "[]" } else { DRIVER };
        run.vehicle_samples.push((t, 7, [100.0, 0.0], crew));
    }
    for sample in &mut run.samples {
        if sample.1 == 1 && sample.0 >= 50_000 {
            sample.3 = 7;
        }
    }
    run
}

#[test]
fn a_man_stops_at_his_kill() {
    let mut run = Run::two_groups();
    // Someone wrote samples of him after it.
    run.kills = vec![(90_000, 5, 1, 1), (90_500, 5, 1, 1)];
    let of_5 = |ms, chosen: &[(&str, &str)]| {
        let mut all = run.drawn(ms, chosen);
        all.retain(|d| d.0 == ThingId::Man(5));
        all
    };
    let there = |state| (ThingId::Man(5), [50.0, 0.0], EAST, state);
    assert_eq!(of_5(89_999, &[]), [there(State::Other)]);
    for ms in [90_000, 120_000, 900_000] {
        assert_eq!(of_5(ms, &[]), [there(State::Dead)]);
        assert_eq!(of_5(ms, &[("fallen", "off")]), []);
    }
}

#[test]
fn a_man_has_the_side_of_his_group_at_that_time() {
    let mut run = Run::two_groups();
    run.members = vec![
        (0, 1, 1, "join"),
        (60_000, 1, 2, "join"),
        // He leaves the group he is already out of, and one leaves as he dies.
        (60_000, 1, 1, "leave"),
        (90_000, 5, 2, "leave"),
        (100_000, 2, 1, "leader"),
    ];
    run.kills = vec![(90_000, 5, 1, 1)];
    for (ms, man, want) in [
        (59_999, 1, WEST),
        (60_000, 1, EAST),
        (89_999, 5, EAST),
        (90_000, 5, EAST),
        (110_000, 2, WEST),
    ] {
        assert_eq!(
            tone(&run.drawn(ms, &[]), ThingId::Man(man)),
            want,
            "{man} at {ms}"
        );
    }
}

#[test]
fn a_man_inside_is_not_drawn_on_his_own() {
    let man = |run: &Run, ms| things(&run.drawn(ms, &[])).contains(&ThingId::Man(1));
    let mut run = driving();
    assert!(man(&run, 49_999));
    assert!(!man(&run, 50_000));
    run.kills = vec![(100_000, 7, 0, 0)];
    assert!(man(&run, 100_000), "the vehicle is a wreck");
    run.vehicle_samples.clear();
    assert!(man(&run, 50_000), "nobody knows where the vehicle is");
}

#[test]
fn a_vehicle_has_the_side_and_number_of_its_living_men() {
    let seven = ThingId::Vehicle(7);
    let mut run = driving();
    let off = [("names", "off")];
    assert_eq!(tone(&run.drawn(40_000, &off), seven), EAST);
    assert_eq!(run.labels(40_000, &off), Vec::<String>::new());
    assert_eq!(tone(&run.drawn(50_000, &off), seven), WEST);
    assert_eq!(run.labels(50_000, &off), ["1"]);
    // Dead in his seat.
    run.kills = vec![(100_000, 1, 0, 0)];
    assert_eq!(tone(&run.drawn(100_000, &off), seven), EAST);
    assert_eq!(run.labels(100_000, &off), Vec::<String>::new());
    // Its wreck belongs to those who lost it.
    run.kills = vec![(150_000, 7, 0, 0)];
    let wreck = (seven, [100.0, 0.0], WEST, State::Dead);
    assert!(run.drawn(160_000, &off).contains(&wreck));
    for sample in &mut run.vehicle_samples {
        sample.3 = "[[1,";
    }
    assert_eq!(tone(&run.drawn(50_000, &off), seven), EAST);
}

#[test]
fn from_far_a_group_is_one_marker() {
    let mut run = driving();
    run.kills = vec![(10_000, 2, 5, 5)];
    let far = |metres_per_pixel| {
        run.ask(60_000, metres_per_pixel, &[], |scene, now| {
            scene.layers(now).unwrap()
        })
    };
    let near = things(&drawn(&far(2.4)));
    assert!(near.contains(&ThingId::Man(3)) && !near.contains(&ThingId::Group(1)));
    let layers = far(2.5);
    let all = drawn(&layers);
    assert!(!things(&all).contains(&ThingId::Man(3)));
    // Man 1 in the vehicle at 100 and man 3 at 30; man 2 is dead.
    assert!(all.contains(&(ThingId::Group(1), [65.0, 0.0], WEST, State::Other)));
    assert_eq!(labels(&layers), ["1", "Alpha 2", "Bravo 1"]);
}

#[test]
fn a_filter_applies_to_men_vehicles_groups_and_fallen() {
    let mut run = driving();
    run.kills = vec![(10_000, 2, 5, 5), (55_000, 5, 1, 1)];
    let near = |chosen: &[(&str, &str)]| things(&run.drawn(60_000, chosen));
    let (men, seven) = (ThingId::Man, ThingId::Vehicle(7));
    assert_eq!(near(&[("side", "west")]), [men(2), seven, men(3)]);
    assert_eq!(near(&[("group", "2")]), [men(5)]);
    assert_eq!(near(&[("side", "west"), ("group", "2")]), []);
    // Empty and recorded as east.
    let empty = things(&run.drawn(40_000, &[("side", "east")]));
    assert_eq!(empty, [seven, men(5)]);
    let no_group = things(&run.drawn(40_000, &[("group", "2")]));
    assert_eq!(no_group, [men(5)]);
    let far = run.ask(40_000, 5.0, &[("group", "2")], |scene, now| {
        scene.layers(now)
    });
    assert_eq!(things(&drawn(&far.unwrap())), [ThingId::Group(2)]);
}

#[test]
fn sides_and_groups_can_be_chosen() {
    let mut run = Run::two_groups();
    // A group nobody was ever in.
    run.groups.push((3, "west", "Aaa"));
    let options = Core.options(&run.tables());
    let values = |key: &str| {
        let option = options.iter().find(|o| o.key == key).unwrap();
        let hotwash_plugin_api::Control::Choice { first, others } = &option.control else {
            panic!("{key} is no choice");
        };
        let all = [first].into_iter().chain(others);
        let all = all.map(|v| format!("{}={}", v.value, v.label));
        all.collect::<Vec<_>>()
    };
    assert_eq!(values("side"), ["all=All", "west=West", "east=East"]);
    assert_eq!(
        values("group"),
        ["all=All", "1=Alpha (West)", "2=Bravo (East)"]
    );
}

#[test]
fn a_players_name_is_there_while_he_plays() {
    let mut run = Run::two_groups();
    run.players = vec![
        (30_000, "Dora", 5, "take"),
        // In one look Emil takes over from Dora; his row comes first.
        (60_000, "Emil", 5, "take"),
        (60_000, "Dora", 5, "leave"),
        (90_000, "Emil", 5, "leave"),
    ];
    for (ms, want) in [
        (29_999, vec!["Anna"]),
        (30_000, vec!["Anna", "Dora"]),
        (60_000, vec!["Anna", "Emil"]),
        (90_000, vec!["Anna"]),
    ] {
        assert_eq!(run.labels(ms, &[]), want, "at {ms}");
    }
    assert_eq!(
        run.labels(30_000, &[("names", "off")]),
        Vec::<String>::new()
    );
}

#[test]
fn a_run_without_rows_is_an_empty_picture() {
    let nothing = Run::default();
    assert_eq!(nothing.drawn(0, &[]), []);
    let mut late = Run::two_groups();
    late.samples.retain(|s| s.0 >= 20_000);
    assert_eq!(late.drawn(19_999, &[]), []);
    assert_eq!(late.drawn(3_600_000, &[]), []);
}
