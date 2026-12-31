//! Whether the shown time waits for something, and when a person is told.

/// How long loading takes before anybody is told: a text that comes and goes at once only blinks.
const QUIET_MS: f64 = 300.0;

/// Whether the shown time waits for something.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Wait {
    /// Everything for it is here, or will be in a moment.
    #[default]
    Nothing,
    /// Its tables are on their way.
    Loading,
    /// They did not come and are asked for again.
    NoAnswer,
}

/// Remembers since when the shown time waits.
#[derive(Debug, Default)]
pub struct Waiting {
    since_ms: Option<f64>,
}

impl Waiting {
    /// What to tell now. That there is no answer is told at once.
    pub fn tell(&mut self, now_ms: f64, is_loaded: bool, has_trouble: bool) -> Wait {
        if is_loaded {
            self.since_ms = None;
            return Wait::Nothing;
        }
        let since_ms = *self.since_ms.get_or_insert(now_ms);
        if has_trouble {
            Wait::NoAnswer
        } else if now_ms - since_ms < QUIET_MS {
            Wait::Nothing
        } else {
            Wait::Loading
        }
    }
}
