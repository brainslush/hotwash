//! One man's or vehicle's samples and his place between them.

use crate::{MissionTime, SampleGap};

/// One recorded sample (`core.s`, `core.vs`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    /// When.
    pub t: MissionTime,
    /// East, world metres.
    pub x: f32,
    /// North, world metres.
    pub y: f32,
    /// Over the ground, metres.
    pub z: f32,
    /// Degrees clockwise from north.
    pub heading: f32,
    /// Velocity east, m/s.
    pub vx: f32,
    /// Velocity north, m/s.
    pub vy: f32,
}

/// Where someone is at a moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// East, world metres.
    pub x: f32,
    /// North, world metres.
    pub y: f32,
    /// Over the ground, metres.
    pub z: f32,
    /// Degrees clockwise from north, 0 to under 360.
    pub heading: f32,
}

/// Samples a [`Track`] refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TrackError {
    /// A sample before the one it follows.
    #[error("sample {index} is earlier than the one before it")]
    OutOfOrder {
        /// Its index.
        index: usize,
    },
    /// A sample with a value that is not a number.
    #[error("sample {index} has a value that is not finite")]
    NotFinite {
        /// Its index.
        index: usize,
    },
}

/// The samples of one man or vehicle, in time order.
#[derive(Debug, Clone)]
pub struct Track {
    samples: Vec<Sample>,
    gap: SampleGap,
}

impl Track {
    /// The track of samples in time order; of two at one time the later one counts.
    ///
    /// # Errors
    /// [`TrackError`] for a sample out of order or not finite.
    pub fn new(samples: Vec<Sample>, gap: SampleGap) -> Result<Self, TrackError> {
        for (index, s) in samples.iter().enumerate() {
            if index > 0 && s.t < samples[index - 1].t {
                return Err(TrackError::OutOfOrder { index });
            }
            if ![s.x, s.y, s.z, s.heading, s.vx, s.vy]
                .iter()
                .all(|v| v.is_finite())
            {
                return Err(TrackError::NotFinite { index });
            }
        }
        Ok(Self { samples, gap })
    }

    /// The place at `t`: on the line between two samples. After the last one, in a hole longer
    /// than the run's sample gap reaches and before a jump, on with the last velocity, as far as
    /// the gap reaches. `None` before the first sample and beyond that reach.
    #[must_use]
    pub fn at(&self, t: MissionTime) -> Option<Place> {
        let next = self.samples.partition_point(|s| s.t <= t);
        let last = self.samples.get(next.checked_sub(1)?)?;
        let since = t.ms() - last.t.ms();
        if let Some(to) = self.samples.get(next).filter(|to| self.joins(last, to)) {
            let span = to.t.ms() - last.t.ms();
            return Some(between(last, to, ratio(since, span)));
        }
        (since <= self.reach()).then(|| on_from(last, since))
    }

    /// The way that [`Track::at`] takes from one time to another, the oldest piece first: the places
    /// where it begins, turns and ends. A new piece begins after a jump and after a time in which
    /// there is no place. A piece in which nothing happens has one place.
    #[must_use]
    pub fn way(&self, from: MissionTime, to: MissionTime) -> Vec<Vec<Place>> {
        if to < from {
            return Vec::new();
        }
        let first = self.samples.partition_point(|s| s.t <= from);
        let between = &self.samples[first..self.samples.partition_point(|s| s.t <= to)];
        let mut last = first.checked_sub(1).map(|i| &self.samples[i]);
        let mut pieces = Vec::new();
        let mut piece: Vec<Place> = self.at(from).into_iter().collect();
        for (i, sample) in between.iter().enumerate() {
            if between.get(i + 1).is_some_and(|next| next.t == sample.t) {
                // The later of two at one time counts.
                continue;
            }
            if let Some(last) = last.filter(|last| !self.joins(last, sample)) {
                piece.extend(self.end_of(last, from, sample.t));
                pieces.push(std::mem::take(&mut piece));
            }
            piece.push(on_from(sample, 0));
            last = Some(sample);
        }
        if let Some(last) = last.filter(|last| last.t < to && from < to) {
            piece.extend(self.at(to).or_else(|| self.end_of(last, from, to)));
        }
        pieces.push(piece);
        pieces.retain(|piece| !piece.is_empty());
        pieces
    }

    /// The last place after a sample that no other joins, if it is after `from`. At `until` there is
    /// another one, or nobody asks further.
    fn end_of(&self, last: &Sample, from: MissionTime, until: MissionTime) -> Option<Place> {
        let since = (until.ms() - last.t.ms()).min(self.reach());
        (last.t.ms() + since > from.ms()).then(|| on_from(last, since))
    }

    /// Whether the way from one sample to the next is the line between them.
    fn joins(&self, last: &Sample, to: &Sample) -> bool {
        let span = to.t.ms() - last.t.ms();
        span <= self.reach() && !jumps(last, to, span)
    }

    fn reach(&self) -> i64 {
        i64::from(self.gap.reach_ms())
    }
}

/// The place `since` ms after a sample, on with its velocity.
fn on_from(last: &Sample, since: i64) -> Place {
    let (x, y) = expected(last, since);
    Place {
        x: narrow(x),
        y: narrow(y),
        z: last.z,
        heading: turn(last.heading, last.heading, 0.0),
    }
}

/// A sample further than this from where its man was expected is a jump (a teleport), in metres.
/// The recorder samples a man who is about 1 m off, so ordinary movement stays far below.
const JUMP_M: f64 = 50.0;

/// Whether `to`, `span` ms later, is too far from where `last` was heading.
fn jumps(last: &Sample, to: &Sample, span: i64) -> bool {
    let (x, y) = expected(last, span);
    let (east, north) = (f64::from(to.x) - x, f64::from(to.y) - y);
    // Asked for everybody in every picture, and `hypot` is slow in a browser.
    east * east + north * north > JUMP_M * JUMP_M
}

/// East and north `since` ms after a sample, on with its velocity.
fn expected(last: &Sample, since: i64) -> (f64, f64) {
    let seconds = ratio(since, 1000);
    (
        f64::from(last.x) + f64::from(last.vx) * seconds,
        f64::from(last.y) + f64::from(last.vy) * seconds,
    )
}

/// The place `share` of the way from one sample to the next.
fn between(from: &Sample, to: &Sample, share: f64) -> Place {
    let line = |a: f32, b: f32| narrow(f64::from(a) * (1.0 - share) + f64::from(b) * share);
    Place {
        x: line(from.x, to.x),
        y: line(from.y, to.y),
        z: line(from.z, to.z),
        heading: turn(from.heading, to.heading, share),
    }
}

/// `a / b` of two spans in ms.
#[expect(
    clippy::cast_precision_loss,
    reason = "spans of a mission are far below 2^52 ms"
)]
fn ratio(a: i64, b: i64) -> f64 {
    a as f64 / b as f64
}

/// The nearest `f32`, never infinite.
#[expect(clippy::cast_possible_truncation, reason = "clamped to f32's range")]
fn narrow(v: f64) -> f32 {
    v.clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32
}

/// The heading `share` of the way from `a` to `b`, the short way round, 0 to under 360.
fn turn(a: f32, b: f32, share: f64) -> f32 {
    let (a, b) = (
        f64::from(a).rem_euclid(360.0),
        f64::from(b).rem_euclid(360.0),
    );
    let short = (b - a + 540.0).rem_euclid(360.0) - 180.0;
    let heading = narrow((a + short * share).rem_euclid(360.0));
    // A hair under 360 rounds up to it.
    if heading >= 360.0 {
        0.0
    } else {
        heading
    }
}
