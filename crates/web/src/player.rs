//! The time a person watches: the only thing that moves it. Knows no browser.

use std::str::FromStr;

use hotwash_plugin_api::view_core::MissionTime;

/// The most real time one picture stands for. More has passed when the page was in the
/// background, and nobody watched that.
const LONGEST_MS: f64 = 250.0;
/// How long a finger on the timeline rests before the map jumps.
const REST_MS: f64 = 250.0;

/// How fast a run plays.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Speed {
    /// As it happened.
    X1,
    /// Twice as fast.
    X2,
    /// 5 times.
    X5,
    /// 10 times.
    #[default]
    X10,
    /// 20 times.
    X20,
    /// A minute in a second.
    X60,
}

/// A text that is no [`Speed`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("there is no such speed")]
pub struct UnknownSpeed;

impl Speed {
    /// All, the slowest first.
    pub const ALL: [Self; 6] = [
        Self::X1,
        Self::X2,
        Self::X5,
        Self::X10,
        Self::X20,
        Self::X60,
    ];

    /// How many times faster than it happened.
    #[must_use]
    pub fn times(self) -> u32 {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X5 => 5,
            Self::X10 => 10,
            Self::X20 => 20,
            Self::X60 => 60,
        }
    }
}

impl FromStr for Speed {
    type Err = UnknownSpeed;

    fn from_str(times: &str) -> Result<Self, UnknownSpeed> {
        let is = |speed: &Self| speed.times().to_string() == times;
        Self::ALL.into_iter().find(is).ok_or(UnknownSpeed)
    }
}

/// A finger on the timeline.
#[derive(Debug, Clone, Copy)]
struct Finger {
    at: MissionTime,
    since_ms: f64,
}

/// The time of a run: it plays, stands or jumps, and never leaves the run.
#[derive(Debug, Clone)]
pub struct Player {
    t0: MissionTime,
    end: MissionTime,
    /// With parts of a millisecond, so that nothing is lost at a slow speed.
    t_ms: f64,
    is_playing: bool,
    speed: Speed,
    finger: Option<Finger>,
    /// A button that goes back or forth is held.
    is_winding: bool,
    /// When the last picture was.
    before_ms: Option<f64>,
}

impl Player {
    /// How often a button that is held goes a step.
    pub const WIND_MS: u32 = 125;

    /// Stands at a time of a run.
    #[must_use]
    pub fn new(t0: MissionTime, end: MissionTime, at: MissionTime) -> Self {
        let mut player = Self {
            t0,
            end,
            t_ms: 0.0,
            is_playing: false,
            speed: Speed::default(),
            finger: None,
            is_winding: false,
            before_ms: None,
        };
        player.go(at);
        player
    }

    /// To be called once per picture. Time only passes while everything for it is loaded.
    pub fn tick(&mut self, now_ms: f64, is_loaded: bool) {
        let before_ms = self.before_ms.replace(now_ms).unwrap_or(now_ms);
        let passed = (now_ms - before_ms).clamp(0.0, LONGEST_MS);
        if let Some(finger) = self.finger {
            if now_ms - finger.since_ms >= REST_MS {
                self.t_ms = float(finger.at);
            }
            return;
        }
        if !self.is_playing || !is_loaded || self.is_winding {
            return;
        }
        self.t_ms += passed * f64::from(self.speed.times());
        if self.t_ms >= float(self.end) {
            self.t_ms = float(self.end);
            self.is_playing = false;
        }
    }

    /// The time the map shows.
    #[must_use]
    pub fn t(&self) -> MissionTime {
        #[expect(clippy::cast_possible_truncation, reason = "within the run")]
        let ms = self.t_ms as i64;
        MissionTime::try_from(ms).unwrap_or(self.t0)
    }

    /// The time the clock shows: that under the finger while one is on the timeline.
    #[must_use]
    pub fn shown(&self) -> MissionTime {
        self.finger.map_or_else(|| self.t(), |finger| finger.at)
    }

    /// Plays or stands. At the end it plays from the start.
    pub fn toggle(&mut self) {
        self.is_playing = !self.is_playing;
        if self.is_playing && self.t() >= self.end {
            self.t_ms = float(self.t0);
        }
    }

    /// Goes to a time.
    pub fn go(&mut self, to: MissionTime) {
        self.finger = None;
        self.t_ms = float(self.within(to));
    }

    /// Goes some milliseconds on or back.
    pub fn by(&mut self, ms: i64) {
        let to = self.shown().ms().saturating_add(ms).max(0);
        self.go(MissionTime::try_from(to).unwrap_or(self.t0));
    }

    /// Goes some milliseconds on or back for a button that is held: once when it is pressed, then
    /// every [`Self::WIND_MS`] until [`Self::stop_winding`]. Until then playing waits. The steps
    /// after the first are longer at a high speed: winding is at least twice as fast as playing.
    pub fn wind(&mut self, by_ms: i64) {
        let played_ms = i64::from(self.speed.times() * Self::WIND_MS);
        let least_ms = if self.is_winding { 2 * played_ms } else { 0 };
        self.is_winding = true;
        self.by(by_ms.signum() * by_ms.saturating_abs().max(least_ms));
    }

    /// The button was let go.
    pub fn stop_winding(&mut self) {
        self.is_winding = false;
    }

    /// A finger on the timeline moved here.
    pub fn drag(&mut self, now_ms: f64, to: MissionTime) {
        self.finger = Some(Finger {
            at: self.within(to),
            since_ms: now_ms,
        });
    }

    /// The finger let go here.
    pub fn let_go(&mut self, to: MissionTime) {
        self.go(to);
    }

    /// Sets how fast it plays.
    pub fn set_speed(&mut self, speed: Speed) {
        self.speed = speed;
    }

    /// How fast it plays.
    #[must_use]
    pub fn speed(&self) -> Speed {
        self.speed
    }

    /// Whether it plays.
    #[must_use]
    pub fn is_playing(&self) -> bool {
        self.is_playing
    }

    fn within(&self, t: MissionTime) -> MissionTime {
        t.clamp(self.t0, self.end)
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a mission is no 285 000 years long"
)]
fn float(t: MissionTime) -> f64 {
    t.ms() as f64
}
