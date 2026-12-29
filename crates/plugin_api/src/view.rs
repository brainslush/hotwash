//! What a panel sees of the page and may ask of it.

use hotwash_view_core::MissionTime;
use leptos::prelude::{Callable, Callback, Signal};

use crate::{Settings, ThingId};

/// The page as a panel sees it: states to read and two requests. The page decides about them, so
/// a panel cannot set the time itself.
#[derive(Debug, Clone, Copy)]
pub struct View {
    t: Signal<MissionTime>,
    settings: Signal<Settings>,
    picked: Signal<Option<ThingId>>,
    go: Callback<MissionTime>,
    pick: Callback<Option<ThingId>>,
}

impl View {
    /// The page's states, and what it does when asked.
    #[must_use]
    pub fn new(
        t: Signal<MissionTime>,
        settings: Signal<Settings>,
        picked: Signal<Option<ThingId>>,
        go: Callback<MissionTime>,
        pick: Callback<Option<ThingId>>,
    ) -> Self {
        Self {
            t,
            settings,
            picked,
            go,
            pick,
        }
    }

    /// The mission time shown.
    #[must_use]
    pub fn t(self) -> Signal<MissionTime> {
        self.t
    }

    /// What is chosen for the panel's plugin.
    #[must_use]
    pub fn settings(self) -> Signal<Settings> {
        self.settings
    }

    /// The picked thing.
    #[must_use]
    pub fn picked(self) -> Signal<Option<ThingId>> {
        self.picked
    }

    /// Asks the page to show another time.
    pub fn go(self, to: MissionTime) {
        self.go.run(to);
    }

    /// Asks the page to pick a thing, or nothing.
    pub fn pick(self, thing: Option<ThingId>) {
        self.pick.run(thing);
    }
}
