//! Mission time, windows of it, and the run's longest sample gap.

/// A time that is refused.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum TimeError {
    /// Before the mission's start.
    #[error("mission time {0} ms is negative")]
    Negative(i64),
    /// A window that does not end after its start.
    #[error("a window from {from} ms to {to} ms does not run forward")]
    Backward {
        /// Its start in ms.
        from: i64,
        /// Its end in ms.
        to: i64,
    },
    /// A sample gap that is not a time over 0 and up to an hour.
    #[error("a sample gap of {0} s, want over 0 and at most 3600")]
    Gap(f64),
}

/// Milliseconds since the mission's start, never negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MissionTime(i64);

impl MissionTime {
    /// The milliseconds.
    #[must_use]
    pub fn ms(self) -> i64 {
        self.0
    }
}

impl TryFrom<i64> for MissionTime {
    type Error = TimeError;

    fn try_from(ms: i64) -> Result<Self, TimeError> {
        if ms < 0 {
            return Err(TimeError::Negative(ms));
        }
        Ok(Self(ms))
    }
}

/// A stretch of mission time: its start belongs to it, its end does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeWindow {
    from: MissionTime,
    to: MissionTime,
}

impl TimeWindow {
    /// The window between two times.
    ///
    /// # Errors
    /// [`TimeError::Backward`] when `to` is not after `from`.
    pub fn new(from: MissionTime, to: MissionTime) -> Result<Self, TimeError> {
        if from >= to {
            return Err(TimeError::Backward {
                from: from.0,
                to: to.0,
            });
        }
        Ok(Self { from, to })
    }

    /// Its first moment.
    #[must_use]
    pub fn from(self) -> MissionTime {
        self.from
    }

    /// The moment after its last.
    #[must_use]
    pub fn to(self) -> MissionTime {
        self.to
    }

    /// Whether the moment is in it.
    #[must_use]
    pub fn contains(self, t: MissionTime) -> bool {
        self.from <= t && t < self.to
    }

    /// The window with `ms` more before it, from the mission's start at the earliest.
    #[must_use]
    pub fn with_lead(self, ms: u32) -> Self {
        Self {
            from: MissionTime((self.from.0 - i64::from(ms)).max(0)),
            to: self.to,
        }
    }
}

/// The longest time a run leaves between two samples of a man (its setting `gap_s`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleGap {
    ms: u32,
}

impl SampleGap {
    /// The recorder looks at a man every 0.25 s, a slow server later: his next sample may come
    /// this much after the gap.
    const SLACK_MS: u32 = 1000;

    /// The gap a run's settings give.
    ///
    /// # Errors
    /// [`TimeError::Gap`] when it is not over 0 and at most 3600.
    pub fn from_seconds(seconds: f64) -> Result<Self, TimeError> {
        if !(seconds > 0.0 && seconds <= 3600.0) {
            return Err(TimeError::Gap(seconds));
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "over 0 and at most 3 600 000, just checked"
        )]
        let ms = (seconds * 1000.0).round() as u32;
        Ok(Self { ms })
    }

    /// How long after a man's last sample he may still be there, in ms.
    #[must_use]
    pub fn reach_ms(self) -> u32 {
        self.ms + Self::SLACK_MS
    }
}

impl Default for SampleGap {
    /// The recorder's own default, 10 s.
    fn default() -> Self {
        Self { ms: 10_000 }
    }
}
