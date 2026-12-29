//! What a person can choose about a plugin.

use std::collections::BTreeMap;

/// Something a person can choose, drawn by the page and kept in its link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opt {
    /// Its name in the link and in [`Settings`], unique within the plugin.
    pub key: &'static str,
    /// Its name for people.
    pub label: &'static str,
    /// What there is to choose.
    pub control: Control,
}

/// What an option looks like, with its default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Control {
    /// On or off.
    Switch {
        /// The default.
        on: bool,
    },
    /// One of several values.
    Choice {
        /// The default.
        first: Value,
        /// The other values, in the order shown.
        others: Vec<Value>,
    },
}

/// One value of a choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Value {
    /// Its name in the link and in [`Settings`].
    pub value: String,
    /// Its name for people.
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Chosen {
    Switch(bool),
    Choice(String),
}

/// What is chosen for one plugin.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings(BTreeMap<&'static str, Chosen>);

impl Settings {
    /// The options with what was chosen, by key; a switch is `on` or `off`. A value that an
    /// option does not have counts as its default, and a key without an option as nothing.
    #[must_use]
    pub fn new<'a>(options: &[Opt], chosen: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let asked: BTreeMap<&str, &str> = chosen.into_iter().collect();
        let of = |option: &Opt| {
            let asked = asked.get(option.key).copied();
            let chosen = match &option.control {
                Control::Switch { on } => Chosen::Switch(match asked {
                    Some("on") => true,
                    Some("off") => false,
                    _ => *on,
                }),
                Control::Choice { first, others } => {
                    let known = others.iter().find(|v| Some(&*v.value) == asked);
                    Chosen::Choice(known.unwrap_or(first).value.clone())
                }
            };
            (option.key, chosen)
        };
        Self(options.iter().map(of).collect())
    }

    /// Whether a switch is on; false for a key that is no switch.
    #[must_use]
    pub fn on(&self, key: &str) -> bool {
        matches!(self.0.get(key), Some(Chosen::Switch(true)))
    }

    /// The value of a choice; empty for a key that is no choice.
    #[must_use]
    pub fn choice(&self, key: &str) -> &str {
        match self.0.get(key) {
            Some(Chosen::Choice(value)) => value,
            _ => "",
        }
    }
}
