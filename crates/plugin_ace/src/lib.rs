//! What ACE adds to a run on the map: who is unconscious. See `AGENTS.md`.

use std::collections::BTreeMap;

use hotwash_plugin_api::arrow_array::types::{Int64Type, UInt32Type};
use hotwash_plugin_api::view_core::SampleGap;
use hotwash_plugin_api::{
    Change, Fact, Layer, LayerError, Load, Need, Now, Plugin, Read, Scene, State, Stress, Stroke,
    SymbolName, SymbolShape, TableError, Tables, ThingId,
};

const UNCONSCIOUS: SymbolName = SymbolName::new("ace.unconscious");

/// A man who lies on his back: head and body.
const LYING: SymbolShape = SymbolShape {
    name: UNCONSCIOUS,
    turns: false,
    strokes: &[
        Stroke::Closed(&[
            [-0.95, 0.0],
            [-0.85, 0.25],
            [-0.6, 0.35],
            [-0.35, 0.25],
            [-0.25, 0.0],
            [-0.35, -0.25],
            [-0.6, -0.35],
            [-0.85, -0.25],
        ]),
        Stroke::Closed(&[[-0.1, 0.4], [0.95, 0.2], [0.95, -0.2], [-0.1, -0.4]]),
    ],
};

const fn whole(table: &'static str) -> Read {
    Read {
        table,
        major: 1,
        min_minor: 0,
        need: Need::Must,
        load: Load::Whole,
    }
}

/// The plugin of the ACE tables.
#[derive(Debug, Default, Clone, Copy)]
pub struct Ace;

impl Plugin for Ace {
    fn name(&self) -> &'static str {
        "ace"
    }

    fn reads(&self) -> &'static [Read] {
        const READS: &[Read] = &[whole("ace.uncon"), whole("core.kill")];
        READS
    }

    fn symbols(&self) -> &'static [SymbolShape] {
        &[LYING]
    }

    fn scene(&self, tables: &Tables, _: SampleGap) -> Result<Box<dyn Scene>, TableError> {
        Ok(Box::new(Unconscious::of(tables)?))
    }
}

/// `mm:ss`, and from one hour on `h:mm:ss`.
fn clock(ms: i64) -> String {
    let (minutes, seconds) = (ms / 60_000, ms / 1000 % 60);
    match minutes / 60 {
        0 => format!("{minutes:02}:{seconds:02}"),
        hours => format!("{hours}:{:02}:{seconds:02}", minutes % 60),
    }
}

/// The times each man is out: from, and until if that ever ends, in ms.
#[derive(Debug)]
struct Unconscious(BTreeMap<u32, Vec<(i64, Option<i64>)>>);

impl Unconscious {
    fn of(tables: &Tables) -> Result<Self, TableError> {
        let mut killed: BTreeMap<u32, i64> = BTreeMap::new();
        for batch in tables.table("core.kill")?.batches() {
            let t = batch.numbers::<Int64Type>("t")?;
            let man = batch.numbers::<UInt32Type>("u")?;
            for i in 0..batch.rows() {
                let first = killed.entry(man.value(i)).or_insert(i64::MAX);
                *first = t.value(i).min(*first);
            }
        }
        let mut rows = Vec::new();
        for batch in tables.table("ace.uncon")?.batches() {
            let t = batch.numbers::<Int64Type>("t")?;
            let man = batch.numbers::<UInt32Type>("unit")?;
            let on = batch.flags("on")?;
            rows.extend((0..batch.rows()).map(|i| (t.value(i), man.value(i), on.value(i))));
        }
        // ACE goes on about the dead. His kill ends it, and nothing after it counts.
        rows.retain(|(t, man, _)| killed.get(man).is_none_or(|killed| t < killed));
        rows.extend(killed.into_iter().map(|(man, t)| (t, man, false)));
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
        Ok(Self(all))
    }

    /// Since when a man is out.
    fn since(&self, man: u32, t: i64) -> Option<i64> {
        let mut times = self.0.get(&man)?.iter();
        let now = times.find(|(from, until)| *from <= t && until.is_none_or(|until| t < until))?;
        Some(now.0)
    }
}

impl Scene for Unconscious {
    fn layers(&self, _: &Now<'_>) -> Result<Vec<Layer>, LayerError> {
        Ok(Vec::new())
    }

    fn changes(&self, now: &Now<'_>) -> Vec<Change> {
        let out = |man: &&u32| self.since(**man, now.t().ms()).is_some();
        let change = |man: &u32| Change {
            thing: ThingId::Man(*man),
            symbol: Some((State::Unconscious, UNCONSCIOUS)),
            signs: Vec::new(),
            stress: Stress::Normal,
        };
        self.0.keys().filter(out).map(change).collect()
    }

    fn about(&self, now: &Now<'_>) -> Vec<Fact> {
        let [thing] = *now.picked() else {
            return Vec::new();
        };
        self.brief(now, thing)
    }

    fn brief(&self, now: &Now<'_>, thing: ThingId) -> Vec<Fact> {
        let ThingId::Man(man) = thing else {
            return Vec::new();
        };
        let fact = |since: i64| Fact {
            label: "Unconscious since".to_owned(),
            text: clock(since),
        };
        let since = self.since(man, now.t().ms());
        since.map(fact).into_iter().collect()
    }
}
