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
        let facts = run.ask(9_000, 1.0, &[], |scene, now| scene.about(now, thing));
        let facts = facts.iter().map(|f| format!("{}: {}", f.label, f.text));
        assert_eq!(facts.collect::<Vec<_>>(), want, "{thing:?}");
    }
}
