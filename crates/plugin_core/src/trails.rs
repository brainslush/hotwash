//! Trails: the way of the last seconds, weaker the older it is.

use std::cell::RefCell;

use hotwash_plugin_api::view_core::{MissionTime, Place, Track};
use hotwash_plugin_api::{LayerError, Line, Lines, Now, Share, Side};

use crate::options::Filter;
use crate::scene::{tone_of, CoreScene, Living};
use crate::MARK_MS;

/// How many whole steps a trail has, each from one mark to the next. With the way since the last
/// mark a trail is 30 to 40 s long.
const STEPS: u8 = 3;
/// How long the whole steps are together.
pub(crate) const LONG_MS: i64 = STEPS as i64 * MARK_MS;
/// Who moves less than this in a step, in metres, leaves no trail in it.
const STILL_M: f32 = 0.1;

/// The layer of the whole steps as it was last made: many pictures come between two marks.
pub(crate) type Kept = RefCell<Option<KeptSteps>>;

/// The whole steps of all trails, and what they depend on.
#[derive(Debug)]
pub(crate) struct KeptSteps {
    mark: i64,
    /// Whose trails, until when, and of which side.
    of: Vec<(u32, MissionTime, Side)>,
    steps: Lines,
}

/// Somebody who has a trail.
struct Walked<'a> {
    id: u32,
    track: &'a Track,
    /// His last moment, or now.
    end: MissionTime,
    side: Side,
}

/// The last mark up to a time.
fn mark(t: MissionTime) -> i64 {
    t.ms() - t.ms() % MARK_MS
}

/// Some whole steps before the last mark.
fn ago(t: MissionTime, steps: u8) -> MissionTime {
    let ms = mark(t) - i64::from(steps) * MARK_MS;
    MissionTime::try_from(ms.max(0)).unwrap_or(t)
}

impl CoreScene {
    /// The trails of all vehicles and of all men on foot, for close up. From far there is `past`.
    /// That of somebody killed ends there.
    pub(crate) fn trails(
        &self,
        now: &Now<'_>,
        filter: Filter,
        living: &[Living],
    ) -> Result<[Lines; 2], LayerError> {
        let walked = self.walked(now, filter, living);
        Ok([self.steps(now.t(), &walked)?, ends(now.t(), &walked)?])
    }

    fn walked(&self, now: &Now<'_>, filter: Filter, living: &[Living]) -> Vec<Walked<'_>> {
        let mut walked = Vec::new();
        for (id, samples) in &self.vehicles {
            let Some(end) = self.last_alive(*id, now.t()) else {
                continue;
            };
            let Some(vehicle) = self.manned(*id, samples, end) else {
                continue;
            };
            if self.shows_vehicle(filter, &vehicle, end.ms()) {
                walked.push(Walked {
                    id: *id,
                    track: samples.track(),
                    end,
                    side: vehicle.side,
                });
            }
        }
        let on_foot = living.iter().filter(|man| man.vehicle.is_none());
        let mut add = |id: u32, end: MissionTime, side: Side, group: Option<u32>| {
            if let Some(samples) = self.men.get(&id).filter(|_| filter.passes(side, group)) {
                walked.push(Walked {
                    id,
                    track: samples.track(),
                    end,
                    side,
                });
            }
        };
        for man in on_foot {
            add(man.id, now.t(), man.side, man.group);
        }
        for (id, end) in self.just_killed(now.t()) {
            let samples = self.men.get(&id);
            let is_inside = samples.is_some_and(|samples| self.is_inside(samples, end));
            if !is_inside {
                let group = self.roster.group_at(id, end.ms());
                add(id, end, self.roster.side_at(id, end.ms()), group);
            }
        }
        walked
    }

    /// The men killed so shortly before `t` that their trail still shows, and the last moment of each.
    fn just_killed(&self, t: MissionTime) -> impl Iterator<Item = (u32, MissionTime)> + '_ {
        let oldest = t.ms() - i64::from(STEPS + 1) * MARK_MS;
        let killed = self.roster.killed_between(oldest, t.ms());
        killed.filter_map(|(id, at)| Some((id, MissionTime::try_from(at - 1).ok()?)))
    }

    /// The last moment up to `t` at which a man or vehicle was not killed yet.
    pub(crate) fn last_alive(&self, id: u32, t: MissionTime) -> Option<MissionTime> {
        match self.roster.killed_at(id) {
            Some(killed) if killed <= t.ms() => MissionTime::try_from(killed - 1).ok(),
            _ => Some(t),
        }
    }

    /// The whole steps, which stay the same until the next one is whole.
    fn steps(&self, t: MissionTime, walked: &[Walked<'_>]) -> Result<Lines, LayerError> {
        let until = |w: &Walked<'_>| w.end.min(ago(t, 0));
        let of = walked.iter().map(|w| (w.id, until(w), w.side)).collect();
        let mut kept = self.steps.borrow_mut();
        if let Some(old) = kept.as_ref() {
            if old.mark == mark(t) && old.of == of {
                return Ok(old.steps.clone());
            }
        }
        let mut lines = Vec::new();
        for w in walked {
            for step in (1..=STEPS).rev() {
                let strength = Share::new(1.0 - f32::from(step) / f32::from(STEPS + 1));
                let way = w.track.way(ago(t, step), ago(t, step - 1).min(w.end));
                lines.extend(way.iter().filter_map(|piece| line(piece, w.side, strength)));
            }
        }
        let steps = Lines::new("trails", lines)?;
        *kept = Some(KeptSteps {
            mark: mark(t),
            of,
            steps: steps.clone(),
        });
        Ok(steps)
    }
}

/// From the last mark to where everybody is now.
fn ends(t: MissionTime, walked: &[Walked<'_>]) -> Result<Lines, LayerError> {
    let mut lines = Vec::new();
    for w in walked {
        let way = w.track.way(ago(t, 0), w.end);
        lines.extend(
            way.iter()
                .filter_map(|piece| line(piece, w.side, Share::FULL)),
        );
    }
    Lines::new("trail-ends", lines)
}

/// A piece of a way; none if he stood still.
fn line(piece: &[Place], side: Side, strength: Share) -> Option<Line> {
    let from = piece.first()?;
    let moved =
        |place: &Place| (place.x - from.x).abs() > STILL_M || (place.y - from.y).abs() > STILL_M;
    piece.iter().any(moved).then(|| Line {
        points: piece.iter().map(|place| [place.x, place.y, 0.0]).collect(),
        tone: tone_of(side),
        dashed: false,
        arrow: false,
        width_px: 2.0,
        strength,
        thing: None,
    })
}
