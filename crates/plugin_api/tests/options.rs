//! A plugin's options and what a link says about them.
#![cfg(not(target_arch = "wasm32"))]

use hotwash_plugin_api::{Control, Opt, Settings, Value};
use proptest::prelude::*;

fn value(name: &str) -> Value {
    Value {
        value: name.into(),
        label: name.to_uppercase(),
    }
}

/// A switch that is on, and a choice between all and west.
fn options() -> [Opt; 2] {
    [
        Opt {
            key: "names",
            label: "Names",
            control: Control::Switch { on: true },
        },
        Opt {
            key: "side",
            label: "Side",
            control: Control::Choice {
                first: value("all"),
                others: vec![value("west")],
            },
        },
    ]
}

#[test]
fn a_value_the_option_does_not_have_counts_as_the_default() {
    let asked = [("names", "maybe"), ("side", "north"), ("gone", "on")];
    let settings = Settings::new(&options(), asked);
    assert!(settings.on("names"));
    assert_eq!(settings.choice("side"), "all");
    assert!(!settings.on("gone"));
}

#[test]
fn a_chosen_value_counts() {
    let settings = Settings::new(&options(), [("names", "off"), ("side", "west")]);
    assert!(!settings.on("names"));
    assert_eq!(settings.choice("side"), "west");
}

proptest! {
    #[test]
    fn any_link_text_gives_settings(
        asked in prop::collection::vec(("names|side|[a-z]{0,3}", "on|off|west|all|.{0,5}"), 0..6),
    ) {
        let asked = asked.iter().map(|(key, value)| (&**key, &**value));
        let settings = Settings::new(&options(), asked);
        prop_assert!(["all", "west"].contains(&settings.choice("side")));
    }
}
