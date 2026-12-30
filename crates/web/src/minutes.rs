//! Which minutes of a run a moment needs.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use hotwash_plugin_api::view_core::{MissionTime, SampleGap};
use hotwash_plugin_api::{Lead, Load, Need, Read};

use crate::Speed;

const MINUTE_MS: u32 = 60_000;

/// Tables, and how many minutes before its own a scene needs of each.
type Leads = BTreeMap<&'static str, u32>;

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

/// The minutes of a run, and the tables read by the minute, each with how many minutes before its
/// own a scene needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    first: u32,
    last: u32,
    /// Those that some plugin cannot do without.
    must: Leads,
    /// The others.
    may: Leads,
}

impl Span {
    /// For the tables that all plugins together read.
    #[must_use]
    pub fn new(t0: MissionTime, end: MissionTime, gap: SampleGap, reads: &[Read]) -> Self {
        let (mut must, mut may) = (BTreeMap::new(), BTreeMap::new());
        for read in reads {
            let lead_ms = match read.load {
                Load::Whole => continue,
                Load::Window(Lead::Ms(ms)) => ms,
                Load::Window(Lead::SampleGap) => gap.reach_ms(),
            };
            let all = match read.need {
                Need::Must => &mut must,
                Need::May => &mut may,
            };
            let lead = all.entry(read.table).or_insert(0);
            *lead = lead_ms.div_ceil(MINUTE_MS).max(*lead);
        }
        // What one plugin must have counts as that for all, with the longest lead of them.
        may.retain(|table, lead| match must.get_mut(table) {
            Some(own) => {
                *own = (*own).max(*lead);
                false
            }
            None => true,
        });
        Self {
            first: minute(t0),
            last: minute(end),
            must,
            may,
        }
    }

    /// The minute a moment is in. The scenes of its moments are the same.
    #[must_use]
    pub fn own(&self, t: MissionTime) -> u32 {
        minute(t)
    }

    /// The minutes of a table that the scene of a moment is made of: its own and those before it.
    #[must_use]
    pub fn minutes(&self, t: MissionTime, table: &str) -> RangeInclusive<u32> {
        let lead = self.must.get(table).or_else(|| self.may.get(table));
        self.back(minute(t), lead.copied().unwrap_or(0))
    }

    fn back(&self, own: u32, lead: u32) -> RangeInclusive<u32> {
        own.saturating_sub(lead).max(self.first).min(own)..=own
    }

    /// The keys of the scene of a moment, the newest minute first.
    fn keys(&self, t: MissionTime, tables: &Leads) -> Vec<Key> {
        let of = |(table, lead): (&&'static str, &u32)| {
            let table = *table;
            self.back(minute(t), *lead)
                .map(move |minute| (minute, table))
        };
        let mut keys: Vec<Key> = tables.iter().flat_map(of).collect();
        keys.sort_by_key(|(minute, _)| Reverse(*minute));
        keys
    }

    /// Whether the scene of a moment can be made.
    pub fn there(&self, t: MissionTime, is_here: impl Fn(Key) -> bool) -> There {
        let are_here = |tables| self.keys(t, tables).into_iter().all(&is_here);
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
        let mut needed = self.keys(t, &self.must);
        if there != There::Nothing {
            needed.extend(self.keys(t, &self.may));
        }
        if there == There::All {
            let ahead = (speed.times().div_ceil(10) + 1).clamp(2, 8);
            let own = minute(t);
            let next = (own + 1..=own.saturating_add(ahead)).filter(|m| *m <= self.last);
            for minute in next {
                let tables = self.must.keys().chain(self.may.keys());
                needed.extend(tables.map(|table| (minute, *table)));
            }
        }
        needed
    }
}

fn minute(t: MissionTime) -> u32 {
    u32::try_from(t.ms() / i64::from(MINUTE_MS)).unwrap_or(u32::MAX - 1)
}
