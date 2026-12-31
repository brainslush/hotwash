//! Treatments (`docs/format.md`, "Treatments"): what the server saw decides that one happened,
//! what the medic's machine tells of it adds to it, so each is written once.

use std::collections::VecDeque;

/// How long an entry of the server waits for the medic's machine, in ms of mission time.
const WAIT_MS: i64 = 10_000;
/// How long after its end the server may see a treatment.
const LATE_MS: i64 = 5_000;
/// How long before its end, by the two clocks.
const EARLY_MS: i64 = 1_000;

/// The kinds of treatment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// A bandage of any sort.
    Bandage,
    /// A tourniquet put on.
    Tourniquet,
    /// A tourniquet taken off.
    TourniquetOff,
    /// A splint.
    Splint,
    /// An injection or pills.
    Medicine,
    /// Blood, plasma or saline.
    Iv,
    /// A round of CPR.
    Cpr,
    /// One wound stitched.
    Stitch,
    /// Everything healed at once.
    FullHeal,
}

impl What {
    const ALL: [Self; 9] = [
        Self::Bandage,
        Self::Tourniquet,
        Self::TourniquetOff,
        Self::Splint,
        Self::Medicine,
        Self::Iv,
        Self::Cpr,
        Self::Stitch,
        Self::FullHeal,
    ];

    /// The kind with this name.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.as_str() == text)
    }

    /// Its name in `ace.treat`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bandage => "bandage",
            Self::Tourniquet => "tourniquet",
            Self::TourniquetOff => "tourniquet_off",
            Self::Splint => "splint",
            Self::Medicine => "medicine",
            Self::Iv => "iv",
            Self::Cpr => "cpr",
            Self::Stitch => "stitch",
            Self::FullHeal => "full_heal",
        }
    }

    /// Whether ACE's "failed" means that it was broken off. CPR also fails when the patient wakes,
    /// stitching after it closed some wounds.
    const fn can_break_off(self) -> bool {
        !matches!(self, Self::TourniquetOff | Self::Cpr | Self::Stitch)
    }
}

/// A treatment that took effect, as the server read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// When the server saw it, in ms of mission time.
    pub t: i64,
    /// The patient.
    pub unit: u32,
    /// Who did it, if the server could tell.
    pub medic: Option<u32>,
    /// What was done.
    pub what: What,
    /// The class of the item, if known.
    pub item: Option<String>,
    /// The part of the body, if known.
    pub part: Option<String>,
}

/// A treatment as the medic's machine tells it, whether or not it took effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    /// The machine.
    pub machine: u32,
    /// When its message arrived, in ms of mission time.
    pub arrived: i64,
    /// When the medic began.
    pub start: i64,
    /// When he ended or broke off.
    pub end: i64,
    /// The patient.
    pub unit: u32,
    /// The medic.
    pub medic: u32,
    /// What was done.
    pub what: What,
    /// The class of the item, if one was used.
    pub item: Option<String>,
    /// The part of the body.
    pub part: Option<String>,
    /// Whether he came to the end.
    pub done: bool,
}

/// A treatment to be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Treated {
    /// When it ended, in ms of mission time.
    pub t: i64,
    /// The patient.
    pub unit: u32,
    /// Who did it, if known.
    pub medic: Option<u32>,
    /// What was done.
    pub what: What,
    /// The class of the item, if known.
    pub item: Option<String>,
    /// The part of the body, if known.
    pub part: Option<String>,
    /// False when it was broken off.
    pub done: bool,
    /// The machine that told of it and when that arrived; none if only the server saw it.
    pub from: Option<(u32, i64)>,
}

/// What is decided by a time.
#[derive(Debug, Default)]
pub struct Decided {
    /// The treatments to be written.
    pub rows: Vec<Treated>,
    /// The machine of each message that found no treatment.
    pub dropped: Vec<u32>,
}

/// A message and whether an entry of the server took it.
#[derive(Debug)]
struct Message {
    told: Told,
    is_used: bool,
}

/// The treatments of a run that are not decided yet.
#[derive(Debug, Default)]
pub struct Treats {
    seen: Vec<Seen>,
    told: Vec<Message>,
}

impl Treats {
    /// The server saw a treatment.
    pub fn seen(&mut self, seen: Seen) {
        self.seen.push(seen);
    }

    /// A machine tells of one.
    pub fn told(&mut self, told: Told) {
        self.told.push(Message {
            told,
            is_used: false,
        });
    }

    /// How many messages of `machine` are held.
    #[must_use]
    pub fn held(&self, machine: u32) -> usize {
        let of = |m: &&Message| m.told.machine == machine;
        self.told.iter().filter(of).count()
    }

    /// What is decided by mission time `now`; with `last` everything is.
    pub fn ready(&mut self, now: i64, last: bool) -> Decided {
        let mut out = Decided::default();
        let (broken, told) = std::mem::take(&mut self.told)
            .into_iter()
            .partition(|m| !m.told.done && m.told.what.can_break_off());
        self.told = told;
        let broken: Vec<Message> = broken;
        out.rows
            .extend(broken.into_iter().map(|m| joined(m.told.end, m.told)));

        let (due, wait): (Vec<Seen>, Vec<Seen>) = std::mem::take(&mut self.seen)
            .into_iter()
            .partition(|s| last || now >= s.t + WAIT_MS);
        self.seen = wait;
        let mut due = VecDeque::from(due);
        due.make_contiguous().sort_by_key(|s| s.t);
        while let Some(s) = due.pop_front() {
            out.rows.push(self.decide(s, &due));
        }

        // Kept until every entry it could belong to is decided.
        self.told.retain(|m| {
            let keep = !last && now < m.told.end.saturating_add(LATE_MS + WAIT_MS);
            if !keep && !m.is_used {
                out.dropped.push(m.told.machine);
            }
            keep
        });
        out
    }

    /// The row of an entry, with the first message that fits it: entries and messages of the same
    /// treatment repeated come in the same order. An entry without a medic leaves a message that
    /// also fits one with a medic (`later` or still waiting): no medic is better than a wrong one.
    fn decide(&mut self, s: Seen, later: &VecDeque<Seen>) -> Treated {
        let known: Vec<&Seen> = if s.medic.is_none() {
            let others = later.iter().chain(&self.seen);
            others.filter(|o| o.medic.is_some()).collect()
        } else {
            Vec::new()
        };
        let message = self
            .told
            .iter_mut()
            .filter(|m| (m.told.what == What::Stitch || !m.is_used) && fits(&s, &m.told))
            .filter(|m| !known.iter().any(|o| fits(o, &m.told)))
            // The stitching under way at that time before one that just ended.
            .min_by_key(|m| {
                let is_under_way = (m.told.start..=m.told.end).contains(&s.t);
                (m.told.what == What::Stitch && !is_under_way, m.told.end)
            });
        if let Some(m) = message {
            m.is_used = true;
            // One stitching closes several wounds, each at its own time.
            let t = if s.what == What::Stitch {
                s.t
            } else {
                m.told.end
            };
            return joined(t, m.told.clone());
        }
        Treated {
            t: s.t,
            unit: s.unit,
            medic: s.medic,
            what: s.what,
            item: s.item,
            part: s.part,
            done: true,
            from: None,
        }
    }
}

/// Whether both can be the same treatment.
fn fits(s: &Seen, m: &Told) -> bool {
    let from = if m.what == What::Stitch {
        m.start
    } else {
        m.end
    };
    // Only of these does the server read the item; of the others it writes ACE's usual one.
    let is_other_item = matches!(s.what, What::Medicine | What::Iv)
        && matches!((&s.item, &m.item), (Some(a), Some(b)) if !a.eq_ignore_ascii_case(b));
    s.unit == m.unit
        && s.what == m.what
        && !is_other_item
        // Of the messages of one broken off only a stitching's had an effect.
        && (m.done || m.what == What::Stitch)
        && s.medic.is_none_or(|medic| medic == m.medic)
        && (s.part.is_none() || m.part.is_none() || s.part == m.part)
        && (from.saturating_sub(EARLY_MS)..=m.end.saturating_add(LATE_MS)).contains(&s.t)
}

/// The row of a message; a stitching that closed a wound counts as done.
fn joined(t: i64, m: Told) -> Treated {
    Treated {
        t,
        unit: m.unit,
        medic: Some(m.medic),
        what: m.what,
        item: m.item,
        part: m.part,
        done: m.done || !m.what.can_break_off(),
        from: Some((m.machine, m.arrived)),
    }
}
