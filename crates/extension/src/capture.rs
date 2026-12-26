//! The men's movement rule (design 6.3): SQF sends every man's raw state each tick ([`State`]), this decides
//! which states become `core.s` rows.
//!
//! Per man it keeps his last sample and sends a new one when pose, lean, `unitPos`, damage (by
//! `dmg_step` or more) or vehicle changed, when he is `dev_m` off his last sample extrapolated
//! along its velocity (`|pos - (last + v_last · (t - t_last))|`), turned `turn_deg` or `gap_s`
//! passed; his first state and his death are always sent. Pose and lean are compared only when
//! the animation's text changed (in any case).

use std::collections::HashMap;

use hotwash_writer::{Row, Value};

/// The rule's parameters (the `start` meta's `settings`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule {
    /// Metres off the extrapolation that send a sample.
    pub dev_m: f32,
    /// Degrees of turn that send a sample.
    pub turn_deg: f32,
    /// Seconds after which a sample is sent anyway.
    pub gap_s: f32,
    /// Damage change that sends a sample.
    pub dmg_step: f32,
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            dev_m: 1.0,
            turn_deg: 20.0,
            gap_s: 10.0,
            dmg_step: 0.05,
        }
    }
}

/// One man's raw state at a tick, as SQF read it.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    /// The man's recorder id.
    pub u: u32,
    /// East.
    pub x: f32,
    /// North.
    pub y: f32,
    /// Over the ground (`getPosATL`).
    pub z: f32,
    /// `getDir`, degrees as read.
    pub h: f32,
    /// `animationState`.
    pub anim: String,
    /// `unitPos` as its code (0 auto, 1 up, 2 middle, 3 down).
    pub o: u32,
    /// Damage.
    pub d: f32,
    /// The vehicle's id, 0 none.
    pub veh: u32,
    /// Velocity east.
    pub vx: f32,
    /// Velocity north.
    pub vy: f32,
}

/// The states of one tick (or of one death).
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// Mission time, ms.
    pub t: i64,
    /// Every state is a sample (a man's death).
    pub all: bool,
    /// The men's states.
    pub states: Vec<State>,
}

/// A `core.s` row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    /// Mission time, ms.
    pub t: i64,
    /// The man.
    pub u: u32,
    /// East.
    pub x: f32,
    /// North.
    pub y: f32,
    /// Over the ground.
    pub z: f32,
    /// Whole degrees 0-359.
    pub h: u32,
    /// Pose code.
    pub p: u32,
    /// Lean code.
    pub l: u32,
    /// `unitPos` code.
    pub o: u32,
    /// Damage.
    pub d: f32,
    /// Vehicle id.
    pub veh: u32,
    /// Velocity east.
    pub vx: f32,
    /// Velocity north.
    pub vy: f32,
}

impl Sample {
    /// The row in `core.s`'s column order (`src`, `arrived` null: the server stamped it).
    #[must_use]
    pub fn row(&self) -> Row {
        vec![
            Value::I64(self.t),
            Value::U32(self.u),
            Value::F32(self.x),
            Value::F32(self.y),
            Value::F32(self.z),
            Value::U32(self.h),
            Value::U32(self.p),
            Value::U32(self.l),
            Value::U32(self.o),
            Value::F32(self.d),
            Value::U32(self.veh),
            Value::F32(self.vx),
            Value::F32(self.vy),
            Value::Null,
            Value::Null,
        ]
    }
}

/// What a man's last sample keeps for the next comparison.
#[derive(Debug, Clone)]
struct Last {
    t: i64,
    x: f32,
    y: f32,
    h: f32,
    anim: String,
    lean: u32,
    o: u32,
    d: f32,
    veh: u32,
    vx: f32,
    vy: f32,
}

/// The rule's parameters and every man's last sample, for one run.
#[derive(Debug, Clone)]
pub struct Capture {
    dev2: f32,
    turn: f32,
    gap_ms: f32,
    dmg: f32,
    last: HashMap<u32, Last>,
}

/// Characters 4-7 of an animation state, the pose (`perc`, `pknl`, `ppne`, others).
fn pose4(anim: &str) -> &str {
    anim.get(4..8).unwrap_or("")
}

/// The pose code: 0 other, 1 stand, 2 kneel, 3 prone.
fn pose(code: &str) -> u32 {
    [("perc", 1), ("pknl", 2), ("ppne", 3)]
        .into_iter()
        .find_map(|(c, p)| c.eq_ignore_ascii_case(code).then_some(p))
        .unwrap_or(0)
}

/// The forced adjusted lean of an animation state as its code (0 none, 1 left, 2 right, 3 up,
/// 4 down): the text from character 21 up to the next `_` of `aadj<pose>mstpsraswrfld<lean>`,
/// none for any other state.
#[must_use]
pub fn lean(anim: &str) -> u32 {
    if !anim
        .get(..4)
        .is_some_and(|p| p.eq_ignore_ascii_case("aadj"))
    {
        return 0;
    }
    // As SQF's splitString: empty pieces dropped.
    let dir = anim
        .get(21..)
        .and_then(|rest| rest.split('_').find(|s| !s.is_empty()))
        .unwrap_or("");
    [("left", 1), ("right", 2), ("up", 3), ("down", 4)]
        .into_iter()
        .find_map(|(t, l)| t.eq_ignore_ascii_case(dir).then_some(l))
        .unwrap_or(0)
}

/// The `unitPos` code: 0 auto, 1 up, 2 middle, 3 down; `None` for other text.
#[must_use]
pub fn unit_pos(text: &str) -> Option<u32> {
    [("auto", 0), ("up", 1), ("middle", 2), ("down", 3)]
        .into_iter()
        .find_map(|(t, o)| t.eq_ignore_ascii_case(text).then_some(o))
}

/// A heading as whole degrees 0-359 (`round`, 360 is north); `None` when not finite.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn heading(h: f64) -> Option<u32> {
    // Within ±2^62, so the cast cannot saturate.
    const LIMIT: f64 = 4.611_686_018_427_388e18;
    (h.is_finite() && h.abs() < LIMIT)
        .then(|| (h.round() as i64).rem_euclid(360))
        .and_then(|i| u32::try_from(i).ok())
}

impl Capture {
    /// A fresh rule: no man seen.
    #[must_use]
    pub fn new(r: &Rule) -> Self {
        Self {
            dev2: r.dev_m * r.dev_m,
            turn: r.turn_deg,
            gap_ms: r.gap_s * 1000.0,
            dmg: r.dmg_step,
            last: HashMap::new(),
        }
    }

    /// Whether `s` at `t` differs enough from `last` to be sent.
    #[allow(clippy::cast_precision_loss)]
    fn due(&self, last: &Last, t: i64, s: &State, lean: u32) -> bool {
        // Milliseconds of mission time fit an f32 exactly up to 4.6 hours, and a gap of
        // seconds needs no more.
        let dt_ms = t.saturating_sub(last.t) as f32;
        let dt = dt_ms / 1000.0;
        let ex = s.x - (last.vx).mul_add(dt, last.x);
        let ey = s.y - (last.vy).mul_add(dt, last.y);
        dt_ms >= self.gap_ms
            || ex.mul_add(ex, ey * ey) >= self.dev2
            || ((s.h - last.h + 540.0).rem_euclid(360.0) - 180.0).abs() >= self.turn
            || (!s.anim.eq_ignore_ascii_case(&last.anim)
                && (!pose4(&s.anim).eq_ignore_ascii_case(pose4(&last.anim)) || lean != last.lean))
            || s.o != last.o
            || (s.d - last.d).abs() >= self.dmg
            || s.veh != last.veh
    }

    /// The samples of one frame, in its states' order.
    pub fn frame(&mut self, f: Frame, out: &mut Vec<Sample>) {
        for s in f.states {
            let l = lean(&s.anim);
            let send = f.all
                || self
                    .last
                    .get(&s.u)
                    .is_none_or(|last| self.due(last, f.t, &s, l));
            if !send {
                continue;
            }
            out.push(Sample {
                t: f.t,
                u: s.u,
                x: s.x,
                y: s.y,
                z: s.z,
                h: heading(f64::from(s.h)).unwrap_or(0),
                p: pose(pose4(&s.anim)),
                l,
                o: s.o,
                d: s.d,
                veh: s.veh,
                vx: s.vx,
                vy: s.vy,
            });
            if f.all {
                // Dead: no state of his follows.
                self.last.remove(&s.u);
                continue;
            }
            self.last.insert(
                s.u,
                Last {
                    t: f.t,
                    x: s.x,
                    y: s.y,
                    h: s.h,
                    anim: s.anim,
                    lean: l,
                    o: s.o,
                    d: s.d,
                    veh: s.veh,
                    vx: s.vx,
                    vy: s.vy,
                },
            );
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    const KNEEL: &str = "amovpknlmstpsraswrfldnon";

    /// Man 1 kneeling at (100, 200) facing 90, walking east at 1.5 m/s.
    fn walker() -> State {
        State {
            u: 1,
            x: 100.0,
            y: 200.0,
            z: 0.01,
            h: 90.0,
            anim: KNEEL.into(),
            o: 0,
            d: 0.0,
            veh: 0,
            vx: 1.5,
            vy: 0.0,
        }
    }

    /// A frame's time, death flag and states.
    type Tick = (i64, bool, Vec<State>);

    fn sent(frames: Vec<Tick>) -> Vec<Sample> {
        let mut c = Capture::new(&Rule::default());
        let mut out = Vec::new();
        for (t, all, states) in frames {
            c.frame(Frame { t, all, states }, &mut out);
        }
        out
    }

    fn times(out: &[Sample]) -> Vec<i64> {
        out.iter().map(|s| s.t).collect()
    }

    /// The walker at `ms`, where dead reckoning from 1000 ms puts him, with `f` applied.
    fn at(ms: i64, f: impl FnOnce(&mut State)) -> Tick {
        let mut s = walker();
        #[allow(clippy::cast_precision_loss)]
        let dt = (ms - 1000) as f32 / 1000.0;
        s.x = 1.5f32.mul_add(dt, s.x);
        f(&mut s);
        (ms, false, vec![s])
    }

    #[test]
    fn the_first_state_is_a_sample_with_the_records_fields() {
        let out = sent(vec![at(1000, |s| s.h = 359.6)]);
        assert_eq!(
            out,
            [Sample {
                t: 1000,
                u: 1,
                x: 100.0,
                y: 200.0,
                z: 0.01,
                h: 0,
                p: 2,
                l: 0,
                o: 0,
                d: 0.0,
                veh: 0,
                vx: 1.5,
                vy: 0.0,
            }]
        );
        assert_eq!(out[0].row().len(), 15);
    }

    #[test]
    fn a_man_on_his_dead_reckoning_is_not_sent_off_it_by_a_metre_he_is() {
        let quiet = sent((0..20).map(|k| at(1000 + k * 250, |_| ())).collect());
        assert_eq!(times(&quiet), [1000], "on the extrapolation");
        let out = sent(vec![
            at(1000, |_| ()),
            at(1250, |s| s.y += 0.99),
            at(1500, |s| s.y += 1.0),
            at(1750, |s| {
                s.y += 1.7;
                s.x += 0.7;
            }),
            at(2000, |s| {
                s.y += 1.71;
                s.x += 0.71;
            }),
        ]);
        assert_eq!(times(&out), [1000, 1500, 2000]);
    }

    #[test]
    fn a_stop_is_seen_once_the_extrapolation_runs_a_metre_ahead() {
        let mut frames = vec![at(1000, |_| ())];
        frames.extend((1..12).map(|k| {
            at(1000 + k * 250, |s| {
                s.x = 100.0;
                s.vx = 0.0;
            })
        }));
        let out = sent(frames);
        assert_eq!(times(&out), [1000, 1750]);
        assert_eq!(out[1].x, 100.0);
    }

    #[test]
    fn a_turn_of_twenty_degrees_is_sent_also_across_north() {
        let out = sent(vec![
            at(1000, |s| s.h = 350.0),
            at(1250, |s| s.h = 9.9),
            at(1500, |s| s.h = 10.0),
            at(1750, |s| s.h = 350.5),
            at(2000, |s| s.h = 349.5),
            at(2250, |s| s.h = 330.0),
        ]);
        assert_eq!(times(&out), [1000, 1500, 2000]);
        assert_eq!(out[1].h, 10);
        assert_eq!(out[2].h, 350, "349.5 rounds up");
    }

    #[test]
    fn ten_seconds_without_a_sample_send_one() {
        let out = sent((0..=44).map(|k| at(1000 + k * 250, |_| ())).collect());
        assert_eq!(times(&out), [1000, 11000]);
    }

    #[test]
    fn each_state_change_is_sent_at_once() {
        type Change = (&'static str, fn(&mut State));
        let changes: [Change; 6] = [
            ("pose", |s| s.anim = "amovppnemstpsraswrfldnon".into()),
            ("lean", |s| s.anim = "aadjpknlmstpsraswrfldleft".into()),
            ("unitPos", |s| s.o = 2),
            ("damage", |s| s.d = 0.05),
            ("vehicle", |s| s.veh = 25),
            ("stance and lean in a transition", |s| {
                s.anim = "aadjpknlmstpsraswrflddown_aadjppnemstpsraswrflddown".into();
            }),
        ];
        for (what, change) in changes {
            let out = sent(vec![at(1000, |_| ()), at(1250, change), at(1500, change)]);
            assert_eq!(times(&out), [1000, 1250], "{what}");
        }
    }

    #[test]
    fn the_lean_is_written_as_p2_l1() {
        let out = sent(vec![
            at(1000, |_| ()),
            at(1250, |s| s.anim = "AadjPknlMstpSrasWrflDleft".into()),
        ]);
        assert_eq!((out[1].p, out[1].l), (2, 1));
    }

    #[test]
    fn an_animation_with_the_same_pose_and_lean_sends_nothing() {
        let out = sent(vec![
            at(1000, |_| ()),
            at(1250, |s| s.anim = "amovpknlmstpsraswrfldnon_turnl".into()),
            at(1500, |s| s.anim = "AMOVPKNLMSTPSRASWRFLDNON".into()),
        ]);
        assert_eq!(times(&out), [1000]);
    }

    #[test]
    fn damage_steps_of_less_than_005_add_up_from_the_last_sample() {
        let out = sent(vec![
            at(1000, |_| ()),
            at(1250, |s| s.d = 0.03),
            at(1500, |s| s.d = 0.049),
            at(1750, |s| s.d = 0.06),
            at(2000, |s| s.d = 0.1),
            at(2250, |s| s.d = 0.12),
        ]);
        assert_eq!(times(&out), [1000, 1750, 2250]);
    }

    #[test]
    fn a_death_is_always_sent() {
        let mut dead = walker();
        dead.x += 0.375;
        let out = sent(vec![at(1000, |_| ()), (1250, true, vec![dead])]);
        assert_eq!(times(&out), [1000, 1250]);
    }

    #[test]
    fn men_are_kept_apart() {
        let mut other = walker();
        other.u = 2;
        let mut frame = at(1000, |_| ());
        frame.2.push(other.clone());
        let mut next = at(1250, |s| s.d = 0.5);
        other.vx = 0.0;
        next.2.push(other);
        let out = sent(vec![frame, next]);
        let who: Vec<(i64, u32)> = out.iter().map(|s| (s.t, s.u)).collect();
        assert_eq!(who, [(1000, 1), (1000, 2), (1250, 1)]);
    }

    #[test]
    fn the_lean_reads_only_adjusted_states() {
        for (anim, want) in [
            ("aadjpknlmstpsraswrfldleft", 1),
            ("AadjPpneMstpSrasWrflDright", 2),
            ("aadjpercmstpsraswrfldup", 3),
            ("aadjpknlmstpsraswrflddown_aadjppnemstpsraswrflddown", 4),
            ("amovpknlmstpsraswrfldleft", 0),
            ("aadj", 0),
            ("aadjpknlmstpsraswrfldsideways", 0),
            ("", 0),
        ] {
            assert_eq!(lean(anim), want, "{anim}");
        }
    }
}
