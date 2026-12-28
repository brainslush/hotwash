//! The looks of the map, and the colours of the ground in each. Those of shapes and tones are the
//! renderer's (`js/src/tones.js`).

/// How the map looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Look {
    /// Dark and quiet, so that what happened stands out.
    #[default]
    Dark,
    /// Like the map in the game: paper, and sea in light blue.
    Game,
}

/// Metres below the sea at which it is darkest.
const DEEP_M: f32 = 60.0;
/// Metres above the sea at which land is lightest.
const HIGH_M: f32 = 250.0;

impl Look {
    /// Red, green and blue of the sea, `depth_m` over its bottom.
    pub(crate) fn sea(self, depth_m: f32) -> [f32; 3] {
        let deep = (depth_m / DEEP_M).min(1.0);
        match self {
            Self::Dark => mix([36.0, 50.0, 62.0], [24.0, 32.0, 42.0], deep),
            Self::Game => [166.0, 202.0, 226.0],
        }
    }

    /// Red, green and blue of land in this height; `light` is 1 for level ground.
    pub(crate) fn land(self, height_m: f32, light: f32) -> [f32; 3] {
        let high = (height_m / HIGH_M).min(1.0);
        match self {
            Self::Dark => mix([50.0, 51.0, 45.0], [64.0, 65.0, 56.0], high).map(|c| c * light),
            Self::Game => [240.0, 236.0, 224.0],
        }
    }
}

fn mix(from: [f32; 3], to: [f32; 3], share: f32) -> [f32; 3] {
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * share)
}
