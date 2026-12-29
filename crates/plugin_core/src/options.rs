//! What a person can choose, and what passes.

use hotwash_plugin_api::{Control, Opt, Settings, Side, Tables, Value};

use crate::roster::Roster;

const ALL: &str = "all";
/// The sides in the order they are listed, with the recorder's words and names for people.
const SIDES: [(Side, &str, &str); 5] = [
    (Side::West, "west", "West"),
    (Side::East, "east", "East"),
    (Side::Independent, "guer", "Independent"),
    (Side::Civilian, "civ", "Civilian"),
    (Side::Unknown, "unknown", "Unknown"),
];

/// A side for people.
pub(crate) fn side_name(side: Side) -> &'static str {
    let named = SIDES.iter().find(|(known, ..)| *known == side);
    named.map_or("Unknown", |(.., name)| name)
}

/// The options of a run. One whose tables cannot be read has no sides and groups to choose from.
pub(crate) fn all(whole: &Tables) -> Vec<Opt> {
    let roster = Roster::of(whole).unwrap_or_default();
    let used = roster.used_groups();
    let place = |side: Side| SIDES.iter().position(|(known, ..)| *known == side);
    let mut groups: Vec<_> = used.iter().collect();
    groups.sort_by_key(|(id, group)| (place(group.side), &group.callsign, **id));
    let sides = SIDES
        .iter()
        .filter(|(side, ..)| used.values().any(|group| group.side == *side));
    let sides = sides.map(|(_, value, name)| ((*value).to_owned(), (*name).to_owned()));
    let groups = groups.into_iter().map(|(id, group)| {
        let label = format!("{} ({})", group.callsign, side_name(group.side));
        (id.to_string(), label)
    });
    vec![
        choice("side", "Side", sides),
        choice("group", "Group", groups),
        switch("names", "Names of players", true),
        switch("shots", "Shots", true),
        switch("fallen", "The fallen", true),
        // The recording does not say which ones a mission hides by making them see-through.
        switch("markers", "Map markers", false),
    ]
}

fn choice(
    key: &'static str,
    label: &'static str,
    values: impl Iterator<Item = (String, String)>,
) -> Opt {
    let value = |(value, label)| Value { value, label };
    Opt {
        key,
        label,
        control: Control::Choice {
            first: value((ALL.to_owned(), "All".to_owned())),
            others: values.map(value).collect(),
        },
    }
}

fn switch(key: &'static str, label: &'static str, on: bool) -> Opt {
    Opt {
        key,
        label,
        control: Control::Switch { on },
    }
}

/// The chosen side and group.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Filter {
    side: Option<Side>,
    group: Option<u32>,
}

impl Filter {
    pub(crate) fn of(settings: &Settings) -> Self {
        let side = settings.choice("side");
        let chosen = SIDES.iter().find(|(_, word, _)| *word == side);
        Self {
            side: chosen.map(|(side, ..)| *side),
            group: settings.choice("group").parse().ok(),
        }
    }

    /// Whether something of this side and group is shown.
    pub(crate) fn passes(self, side: Side, group: Option<u32>) -> bool {
        self.side.is_none_or(|chosen| chosen == side)
            && self.group.is_none_or(|chosen| group == Some(chosen))
    }
}
