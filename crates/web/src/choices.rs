//! What a person chose of the plugins' options.

use std::collections::BTreeMap;

use hotwash_plugin_api::{Control, Opt, Settings};

/// What is chosen, by plugin and key. Only what differs from the default is kept.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choices(BTreeMap<(String, String), String>);

impl Choices {
    /// What a plugin's scenes get.
    #[must_use]
    pub fn settings(&self, plugin: &str, options: &[Opt]) -> Settings {
        let mine = self.0.iter().filter(|((of, _), _)| of == plugin);
        Settings::new(options, mine.map(|((_, key), value)| (&**key, &**value)))
    }

    /// The value of an option: `on` or `off`, or that of a choice.
    #[must_use]
    pub fn value(&self, plugin: &str, option: &Opt) -> String {
        let name = (plugin.to_owned(), option.key.to_owned());
        let chosen = self.0.get(&name).filter(|value| has(option, value));
        chosen.map_or_else(|| default(option).to_owned(), Clone::clone)
    }

    /// Chooses a value. One the option does not have changes nothing.
    pub fn choose(&mut self, plugin: &str, option: &Opt, value: &str) {
        let name = (plugin.to_owned(), option.key.to_owned());
        if value == default(option) {
            self.0.remove(&name);
        } else if has(option, value) {
            self.0.insert(name, value.to_owned());
        }
    }

    /// Without what the options of these plugins do not have.
    #[must_use]
    pub fn known(&self, options: &[(&str, &[Opt])]) -> Self {
        let mut known = Self::default();
        for (plugin, options) in options {
            for option in *options {
                known.choose(plugin, option, &self.value(plugin, option));
            }
        }
        known
    }

    /// Puts in what a link says, whatever it is.
    pub(crate) fn insert(&mut self, plugin: &str, key: &str, value: String) {
        self.0.insert((plugin.to_owned(), key.to_owned()), value);
    }

    /// Plugin, key and value of each.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&str, &str, &str)> {
        let all = self.0.iter();
        all.map(|((plugin, key), value)| (&**plugin, &**key, &**value))
    }
}

fn default(option: &Opt) -> &str {
    match &option.control {
        Control::Switch { on: true } => "on",
        Control::Switch { on: false } => "off",
        Control::Choice { first, .. } => &first.value,
    }
}

fn has(option: &Opt, value: &str) -> bool {
    match &option.control {
        Control::Switch { .. } => matches!(value, "on" | "off"),
        Control::Choice { first, others } => {
            first.value == value || others.iter().any(|other| other.value == value)
        }
    }
}
