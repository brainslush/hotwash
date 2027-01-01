//! Who is unconscious, and when.

use std::collections::BTreeMap;

use hotwash_plugin_api::arrow_array::types::{Int64Type, UInt32Type};
use hotwash_plugin_api::{TableError, Tables};

use crate::rows::Death;

/// The times each man is out: from, and until if that ever ends, in ms.
#[derive(Debug, Clone)]
pub(crate) struct Unconscious(BTreeMap<u32, Vec<(i64, Option<i64>)>>);

impl Unconscious {
    pub(crate) fn of(whole: &Tables, deaths: &BTreeMap<u32, Death>) -> Result<Self, TableError> {
        let mut rows = Vec::new();
        for batch in whole.table("ace.uncon")?.batches() {
            let t = batch.numbers::<Int64Type>("t")?;
            let man = batch.numbers::<UInt32Type>("unit")?;
            let on = batch.flags("on")?;
            rows.extend((0..batch.rows()).map(|i| (t.value(i), man.value(i), on.value(i))));
        }
        // ACE goes on about the dead. His death ends it, and nothing after it counts.
        rows.retain(|(t, man, _)| deaths.get(man).is_none_or(|death| *t < death.t));
        rows.extend(deaths.iter().map(|(man, death)| (death.t, *man, false)));
        rows.sort_by_key(|(t, ..)| *t);
        let mut all: BTreeMap<u32, Vec<(i64, Option<i64>)>> = BTreeMap::new();
        for (t, man, on) in rows {
            let times = all.entry(man).or_default();
            match (times.last_mut(), on) {
                (Some((_, until @ None)), false) => *until = Some(t),
                (Some((_, None)), true) | (_, false) => {}
                (_, true) => times.push((t, None)),
            }
        }
        all.retain(|_, times| !times.is_empty());
        Ok(Self(all))
    }

    /// Each man who is ever out, and when.
    pub(crate) fn all(&self) -> impl Iterator<Item = (u32, &[(i64, Option<i64>)])> {
        self.0.iter().map(|(man, times)| (*man, &times[..]))
    }

    /// Since when a man is out.
    pub(crate) fn since(&self, man: u32, t: i64) -> Option<i64> {
        let mut times = self.0.get(&man)?.iter();
        let now = times.find(|(from, until)| *from <= t && until.is_none_or(|until| t < until))?;
        Some(now.0)
    }
}
