//! Who killed whom, for the timeline and the panel.

use std::collections::{BTreeMap, BTreeSet};

use hotwash_plugin_api::arrow_array::types::{Int64Type, UInt32Type};
use hotwash_plugin_api::view_core::MissionTime;
use hotwash_plugin_api::{Side, TableError, Tables, ThingId, Tone};

use crate::fallen;
use crate::roster::Roster;
use crate::scene::tone_of;

/// A man who was killed or a vehicle that was destroyed.
#[derive(Debug, Clone, PartialEq)]
pub struct Kill {
    /// When.
    pub t: MissionTime,
    /// Who or what.
    pub victim: ThingId,
    /// The victim's side; muted for a vehicle nobody was ever in.
    pub tone: Tone,
    /// Who killed whom, for people.
    pub text: String,
}

impl Kill {
    /// Where to begin to see how it came about.
    #[must_use]
    pub fn five_seconds_before(&self) -> MissionTime {
        // Never below 0, so it is a time.
        MissionTime::try_from((self.t.ms() - 5000).max(0)).unwrap_or(self.t)
    }
}

/// All kills of a run in the order of time, each victim once.
#[derive(Debug, Clone, PartialEq)]
pub struct Kills(Vec<Kill>);

impl Kills {
    /// From the tables loaded whole.
    ///
    /// # Errors
    /// [`TableError`] for a table or column that is not as expected.
    pub fn of(whole: &Tables) -> Result<Self, TableError> {
        let roster = Roster::of(whole)?;
        let fallen = fallen::all(whole)?;
        let last_men: BTreeMap<u32, u32> = fallen.iter().map(|f| (f.id, f.man)).collect();
        let kill = |row: Row| {
            let (t, victim, by) = (row.t, row.victim, row.who());
            let (thing, tone, end) = if roster.vehicle(victim).is_some() {
                let man = last_men.get(&victim).filter(|man| **man != 0);
                let side = man.map_or(Side::Unknown, |man| roster.side_at(*man, t));
                (ThingId::Vehicle(victim), tone_of(side), "was destroyed")
            } else {
                roster.man(victim)?;
                let tone = Tone::Side(roster.side_at(victim, t));
                (ThingId::Man(victim), tone, "died")
            };
            let name = roster.call(victim, t)?;
            let killer = roster.call(by, t).filter(|_| by != victim);
            Some(Kill {
                t: MissionTime::try_from(t).ok()?,
                victim: thing,
                tone,
                text: killer.map_or_else(
                    || format!("{name} {end}"),
                    |killer| format!("{killer} › {name}"),
                ),
            })
        };
        Ok(Self(rows(whole)?.into_iter().filter_map(kill).collect()))
    }

    /// All of them.
    #[must_use]
    pub fn all(&self) -> &[Kill] {
        &self.0
    }

    /// The last ones before a time, the newest first.
    #[must_use]
    pub fn last_before(&self, t: MissionTime, most: usize) -> Vec<&Kill> {
        let before = self.0.partition_point(|kill| kill.t < t);
        self.0[..before].iter().rev().take(most).collect()
    }
}

/// A row of `core.kill`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Row {
    pub(crate) t: i64,
    pub(crate) victim: u32,
    /// A man, or the vehicle he shot from; 0 if not known.
    pub(crate) killer: u32,
    /// The man; 0 if not known.
    pub(crate) by: u32,
}

impl Row {
    /// By whom, or else from what.
    pub(crate) fn who(self) -> u32 {
        if self.by == 0 {
            self.killer
        } else {
            self.by
        }
    }
}

/// The first kill of each, in the order of time.
pub(crate) fn rows(whole: &Tables) -> Result<Vec<Row>, TableError> {
    let mut rows = Vec::new();
    for batch in whole.table("core.kill")?.batches() {
        let t = batch.numbers::<Int64Type>("t")?;
        let number = |column| batch.numbers::<UInt32Type>(column);
        let (victim, killer, by) = (number("u")?, number("killer")?, number("by")?);
        rows.extend((0..batch.rows()).map(|i| Row {
            t: t.value(i),
            victim: victim.value(i),
            killer: killer.value(i),
            by: by.value(i),
        }));
    }
    rows.sort_by_key(|row| row.t);
    let mut known = BTreeSet::new();
    rows.retain(|row| known.insert(row.victim));
    Ok(rows)
}
