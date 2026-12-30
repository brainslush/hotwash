//! The address of the page: reading and writing it.
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]

use hotwash_plugin_api::view_core::MissionTime;
use hotwash_plugin_api::{Control, Opt, ThingId, Value};
use hotwash_web::{Address, Camera, Choices, Link, Look};
use proptest::prelude::*;

fn time(ms: i64) -> MissionTime {
    MissionTime::try_from(ms).unwrap()
}

fn value(value: &str) -> Value {
    Value {
        value: value.to_owned(),
        label: String::new(),
    }
}

fn choice(others: &[&str]) -> Opt {
    Opt {
        key: "side",
        label: "Side",
        control: Control::Choice {
            first: value("all"),
            others: others.iter().map(|text| value(text)).collect(),
        },
    }
}

fn switch() -> Opt {
    Opt {
        key: "shots",
        label: "Shots",
        control: Control::Switch { on: true },
    }
}

proptest! {
    #[test]
    fn a_link_reads_what_it_wrote(
        seconds in proptest::option::of(0..1_000_000_i64),
        camera in proptest::option::of((-50_000..50_000_i32, -50_000..50_000_i32, 1..=100_000_u32)),
        is_game: bool,
        pick in proptest::collection::vec((0..4_u8, any::<u32>()), 0..5),
        side in ".*",
    ) {
        let mut choices = Choices::default();
        choices.choose("core", &choice(&[&side]), &side);
        choices.choose("core", &switch(), "off");
        let link = Link {
            t: seconds.map(|s| time(s * 1000)),
            camera: camera.map(|(east, north, wide)| Camera {
                middle: [east.into(), north.into()],
                wide_m: wide.into(),
            }),
            look: if is_game { Look::Game } else { Look::Dark },
            pick: pick.into_iter().map(|(kind, n)| match kind {
                0 => ThingId::Man(n),
                1 => ThingId::Vehicle(n),
                2 => ThingId::Cluster(n),
                _ => ThingId::Group(n),
            }).collect(),
            choices,
        };
        prop_assert_eq!(Link::parse(&link.query()), link);
    }

    #[test]
    fn no_address_makes_it_panic(query in "[?&=.,:%a-z0-9]{0,40}", path in "\\PC*") {
        let _ = Link::parse(&query);
        let _ = Address::parse(&path);
    }
}

#[test]
fn the_link_is_as_documented() {
    let query =
        "?t=1:10:00&at=3266,3742&wide=420&look=game&pick=man.12&core.shots=off&core.side=west";
    let link = Link::parse(query);
    assert_eq!(link.t, Some(time(4_200_000)));
    let camera = Camera {
        middle: [3266.0, 3742.0],
        wide_m: 420.0,
    };
    assert_eq!(link.camera, Some(camera));
    assert_eq!(
        (link.look, &link.pick[..]),
        (Look::Game, &[ThingId::Man(12)][..])
    );
    assert_eq!(link.choices.value("core", &choice(&["west"])), "west");
    assert_eq!(link.choices.value("core", &switch()), "off");
    assert_eq!(link.query(), query);
    let dark = Link {
        look: Look::Dark,
        ..Link::default()
    };
    assert_eq!(dark.query(), "", "what is as usual is left out");
}

#[test]
fn a_time_may_have_no_hours() {
    for (text, ms) in [("5", 5000), ("2:05", 125_000), ("99:99:99", 362_439_000)] {
        assert_eq!(
            Link::parse(&format!("?t={text}")).t,
            Some(time(ms)),
            "{text}"
        );
    }
}

#[test]
fn several_things_of_a_kind_name_it_once() {
    let link = Link {
        pick: vec![ThingId::Group(1), ThingId::Group(2), ThingId::Man(7)],
        ..Link::default()
    };
    assert_eq!(link.query(), "?pick=group.1,2,man.7");
}

#[test]
fn what_cannot_be_read_is_left_out_alone() {
    let good = Link {
        t: Some(time(5000)),
        ..Link::default()
    };
    for bad in [
        "at=1&wide=5",
        "at=NaN,2&wide=5",
        "at=1,2&wide=0",
        "at=1,2&wide=inf",
        "at=1,2",
        "wide=300",
        "pick=man.x",
        "pick=tank.1",
        "pick=man.-1",
        "pick=group.1,x",
        "pick=1,2",
        "look=red",
        "core.side=%ZZ",
        "core.side=%ff",
        "&&=",
        "nothing",
    ] {
        assert_eq!(Link::parse(&format!("?{bad}&t=0:00:05")), good, "{bad}");
    }
    for bad in ["abc", "1:2:3:4", "", "-5", "1::2", "99999999999999999999"] {
        assert_eq!(Link::parse(&format!("?t={bad}")), Link::default(), "{bad}");
    }
}

#[test]
fn a_default_leaves_the_link() {
    let (side, shots) = (choice(&["west"]), switch());
    let mut choices = Choices::default();
    choices.choose("core", &side, "west");
    choices.choose("core", &shots, "off");
    let settings = choices.settings("core", &[side.clone(), shots.clone()]);
    assert_eq!(
        (settings.choice("side"), settings.on("shots")),
        ("west", false)
    );
    choices.choose("core", &side, "all");
    choices.choose("core", &shots, "on");
    assert_eq!(choices, Choices::default());
}

#[test]
fn a_choice_no_option_has_is_dropped() {
    let link =
        Link::parse("?core.side=mars&core.shots=perhaps&core.gone=1&ace.x=on&core.side=west");
    let options = [choice(&["west"]), switch()];
    let known = link.choices.known(&[("core", &options)]);
    let expected = Link {
        choices: known,
        ..Link::default()
    };
    assert_eq!(expected.query(), "?core.side=west");
    let foreign = Link::parse("?core.side=mars").choices;
    assert_eq!(foreign.known(&[("core", &options)]), Choices::default());
}

#[test]
fn addresses() {
    let run = |id: &str| Address::Run(id.to_owned());
    for (path, address) in [
        ("/", Address::List),
        ("", Address::List),
        ("/run/a%20b", run("a b")),
        ("/run/a/", run("a")),
        ("/run/x/tables", Address::Tables("x".to_owned())),
        ("/run/", Address::Unknown),
        ("/run/x/other", Address::Unknown),
        ("/run/%ff", Address::Unknown),
        ("/other", Address::Unknown),
    ] {
        assert_eq!(Address::parse(path), address, "{path}");
    }
}
