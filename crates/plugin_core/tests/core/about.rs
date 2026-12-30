use hotwash_plugin_api::ThingId;

use crate::common::Run;

#[test]
fn what_a_thing_is() {
    let mut run = Run {
        vehicles: vec![(7, "east"), (8, "west")],
        vehicle_samples: vec![
            (0, 7, [0.0, 0.0], r#"[[1,"driver"],[2,"cargo"]]"#),
            (0, 8, [0.0, 0.0], "[]"),
        ],
        players: vec![(0, "Dora", 2, "take")],
        ..Run::two_groups()
    };
    run.kills = vec![(5_000, 3, 5, 5)];
    // Nobody ever saw where he was.
    run.men.push((9, 0, "civ", "Zoe", false));
    let west = "Side: West";
    for (thing, want) in [
        (
            ThingId::Man(1),
            &[
                "Name: Anna",
                "Group: Alpha",
                "Role: Rifleman",
                west,
                "Health: 75 %",
            ][..],
        ),
        (
            ThingId::Man(3),
            &[
                "Name: Carl",
                "Group: Alpha",
                "Role: Rifleman",
                west,
                "Health: dead",
            ],
        ),
        (
            ThingId::Man(9),
            &["Name: Zoe", "Role: Rifleman", "Side: Civilian"],
        ),
        (ThingId::Vehicle(7), &["Class: Truck", "Crew: Anna, Dora"]),
        (ThingId::Vehicle(8), &["Class: Truck", "Crew: empty"]),
        (
            ThingId::Group(1),
            &["Callsign: Alpha", west, "Men alive: 2"],
        ),
        (ThingId::Man(99), &[]),
        (ThingId::Vehicle(99), &[]),
        (ThingId::Group(99), &[]),
    ] {
        let facts = run.ask_picked(9_000, 1.0, &[thing], &[], |scene, now| scene.about(now));
        let facts = facts.iter().map(|f| format!("{}: {}", f.label, f.text));
        assert_eq!(facts.collect::<Vec<_>>(), want, "{thing:?}");
    }
}

#[test]
fn a_card_is_shorter_than_the_panel() {
    let mut run = Run {
        vehicles: vec![(7, "east")],
        vehicle_samples: vec![(0, 7, [0.0, 0.0], r#"[[1,"driver"]]"#)],
        ..Run::two_groups()
    };
    run.kills = vec![(5_000, 3, 5, 5)];
    for (thing, want) in [
        (
            ThingId::Man(1),
            &["Name: Anna", "Group: Alpha", "Health: 75 %"][..],
        ),
        (
            ThingId::Man(3),
            &["Name: Carl", "Group: Alpha", "Health: dead"],
        ),
        (ThingId::Vehicle(7), &["Class: Truck", "Crew: Anna"]),
        (ThingId::Man(99), &[]),
    ] {
        for picked in [&[][..], &[ThingId::Man(2)]] {
            let facts = run.ask_picked(9_000, 1.0, picked, &[], |scene, now| {
                scene.brief(now, thing)
            });
            let facts = facts.iter().map(|f| format!("{}: {}", f.label, f.text));
            assert_eq!(facts.collect::<Vec<_>>(), want, "{thing:?}");
        }
    }
}

#[test]
fn a_man_tells_his_last_hits() {
    let hits = [(9000, 1), (55_000, 1), (56_000, 1), (57_000, 1)];
    let hits = hits
        .into_iter()
        .chain([(58_000, 0), (59_000, 5), (60_000, 1)]);
    let run = Run {
        hits: hits.map(|(t, by)| (t, 3, by)).collect(),
        ..Run::two_groups()
    };
    let told = |ms| {
        let facts = run.ask_picked(ms, 1.0, &[ThingId::Man(3)], &[], |scene, now| {
            scene.about(now)
        });
        let hits = facts.into_iter().filter(|fact| fact.label == "Hit by");
        hits.map(|fact| fact.text).collect::<Vec<_>>()
    };
    let five = [
        "01:00 Anna",
        "00:59 Egon",
        "00:58 unknown",
        "00:57 Anna",
        "00:56 Anna",
    ];
    assert_eq!(told(60_000), five);
    // Not what is to come, and not what is a minute ago.
    assert_eq!(told(9000), ["00:09 Anna"]);
    assert_eq!(told(118_000), ["01:00 Anna", "00:59 Egon"]);
}
