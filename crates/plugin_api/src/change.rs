//! What a plugin says about things and times beside its layers.

use hotwash_view_core::MissionTime;

use crate::{State, SymbolName, ThingId, Tone};

/// What a plugin changes about a thing on the map, also one of another plugin. It cannot move or
/// hide it, and does nothing for a thing that is not there.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    /// The thing.
    pub thing: ThingId,
    /// Another symbol, and the state it stands for. It is shown if the thing's own state is not
    /// higher. Of several the highest state wins, then the first plugin of the build.
    pub symbol: Option<(State, SymbolName)>,
    /// Small symbols beside it. Those of all plugins stand side by side, three at most.
    pub signs: Vec<(SymbolName, Tone)>,
    /// How much it stands out.
    pub stress: Stress,
}

/// How much a thing stands out. `Dim` of one plugin wins over `Strong` of another.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Stress {
    /// Like any other.
    #[default]
    Normal,
    /// Faint.
    Dim,
    /// Larger.
    Strong,
}

/// Something to tell about a picked thing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    /// What it is about, such as `Group`.
    pub label: String,
    /// What there is to say.
    pub text: String,
}

/// A moment marked on the timeline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    /// When.
    pub t: MissionTime,
    /// What kind of moment.
    pub tone: Tone,
}
