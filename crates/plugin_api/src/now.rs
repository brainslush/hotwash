//! The moment a picture is drawn for.

use hotwash_view_core::MissionTime;

use crate::ThingId;

/// What a scene is asked about: the time shown and what else decides what to draw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Now {
    t: MissionTime,
    metres_per_pixel: f32,
    picked: Option<ThingId>,
}

impl Now {
    /// The moment `t`, seen from so far away, with this thing picked.
    #[must_use]
    pub fn new(t: MissionTime, metres_per_pixel: f32, picked: Option<ThingId>) -> Self {
        Self {
            t,
            metres_per_pixel,
            picked,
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

    /// What the person picked. The page marks it; a plugin may add to it.
    #[must_use]
    pub fn picked(&self) -> Option<ThingId> {
        self.picked
    }
}
