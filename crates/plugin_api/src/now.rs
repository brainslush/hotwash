//! The moment a picture is drawn for.

use hotwash_view_core::MissionTime;

use crate::{Settings, ThingId};

/// What a scene is asked about: the time shown and what else decides what to draw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Now<'a> {
    t: MissionTime,
    metres_per_pixel: f32,
    picked: &'a [ThingId],
    settings: &'a Settings,
}

impl<'a> Now<'a> {
    /// The moment `t`, seen from so far away, with these things picked and this chosen for the
    /// plugin.
    #[must_use]
    pub fn new(
        t: MissionTime,
        metres_per_pixel: f32,
        picked: &'a [ThingId],
        settings: &'a Settings,
    ) -> Self {
        Self {
            t,
            metres_per_pixel,
            picked,
            settings,
        }
    }

    /// The mission time shown.
    #[must_use]
    pub fn t(&self) -> MissionTime {
        self.t
    }

    /// How many metres of the map a pixel shows: a crowd seen from far is better one symbol.
    #[must_use]
    pub fn metres_per_pixel(&self) -> f32 {
        self.metres_per_pixel
    }

    /// What the person picked: nothing, a thing, or what [`crate::Scene::picks`] made of one. The
    /// page marks it; a plugin may add to it.
    #[must_use]
    pub fn picked(&self) -> &'a [ThingId] {
        self.picked
    }

    /// What is chosen for the plugin whose scene is asked.
    #[must_use]
    pub fn settings(&self) -> &'a Settings {
        self.settings
    }
}
