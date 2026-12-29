//! Which minutes of a run a moment needs.

use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use hotwash_plugin_api::view_core::{MissionTime, SampleGap};
use hotwash_plugin_api::{Lead, Load, Need, Read};

use crate::Speed;

const MINUTE_MS: u32 = 60_000;

/// A minute of a table.
pub(crate) type Key = (u32, &'static str);

/// Whether the tables of a moment are here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum There {
    /// Not even those that a plugin must have.
    Nothing,
    /// Those that a plugin must have.
    Enough,
    /// All that are read.
    All,
}

/// The minutes of a run, how many before its own a scene needs, and the tables read by the minute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    first: u32,
    last: u32,
    lead: u32,
    /// Those that some plugin cannot do without.
    must: BTreeSet<&'static str>,
    /// The others.
    may: BTreeSet<&'static str>,
}

impl Span {
    /// For the tables that all plugins together read.
    #[must_use]
    pub fn new(t0: MissionTime, end: MissionTime, gap: SampleGap, reads: &[Read]) -> Self {
        let lead_ms = |read: &Read| match read.load {
            Load::Whole => 0,
            Load::Window(Lead::Ms(ms)) => ms,
            Load::Window(Lead::SampleGap) => gap.reach_ms(),
        };
        let lead_ms = reads.iter().map(lead_ms).max().unwrap_or(0);
        let of = |need| {
            let windows = reads.iter().filter(move |read| read.load != Load::Whole);
            let tables = windows.filter(move |read| read.need == need);
            tables.map(|read| read.table).collect::<BTreeSet<_>>()
        };
        let must = of(Need::Must);
        Self {
            first: minute(t0),
            last: minute(end),
            lead: lead_ms.div_ceil(MINUTE_MS),
            may: of(Need::May).difference(&must).copied().collect(),
            must,
        }
    }

    /// The minutes the scene of a moment is made of: its own and those before it.
    #[must_use]
    pub fn scene(&self, t: MissionTime) -> RangeInclusive<u32> {
        let own = minute(t);
        own.saturating_sub(self.lead).max(self.first).min(own)..=own
    }

    /// Whether the scene of a moment can be made.
    pub fn there(&self, t: MissionTime, is_here: impl Fn(Key) -> bool) -> There {
        let are_here = |tables: &BTreeSet<&'static str>| {
            let mut keys = keys(self.scene(t).rev(), tables);
            keys.all(&is_here)
        };
        match (are_here(&self.must), are_here(&self.may)) {
            (false, _) => There::Nothing,
            (true, false) => There::Enough,
            (true, true) => There::All,
        }
    }

    /// What to load at a moment, the most wanted first: of its own minute and those before it what
    /// a plugin must have; once that is here, the rest of them, which may be much more; and then
    /// the next minutes, more of them the faster it plays.
    pub fn needed(&self, t: MissionTime, speed: Speed, is_here: impl Fn(Key) -> bool) -> Vec<Key> {
        let there = self.there(t, is_here);
        let mut needed: Vec<Key> = keys(self.scene(t).rev(), &self.must).collect();
        if there != There::Nothing {
            needed.extend(keys(self.scene(t).rev(), &self.may));
        }
        if there == There::All {
            let ahead = (speed.times().div_ceil(10) + 1).clamp(2, 8);
            let own = minute(t);
            let next = (own + 1..=own.saturating_add(ahead)).filter(|m| *m <= self.last);
            for minute in next {
                needed.extend(keys(std::iter::once(minute), &self.must));
                needed.extend(keys(std::iter::once(minute), &self.may));
            }
        }
        needed
    }
}

fn keys<'a>(
    minutes: impl Iterator<Item = u32> + 'a,
    tables: &'a BTreeSet<&'static str>,
) -> impl Iterator<Item = Key> + 'a {
    minutes.flat_map(move |minute| tables.iter().map(move |table| (minute, *table)))
}

fn minute(t: MissionTime) -> u32 {
    u32::try_from(t.ms() / i64::from(MINUTE_MS)).unwrap_or(u32::MAX - 1)
}
