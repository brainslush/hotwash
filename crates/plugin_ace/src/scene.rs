//! What of the men's state is on the map and on the card.

use std::collections::BTreeMap;

use hotwash_plugin_api::{
    Change, Fact, Layer, LayerError, Now, Scene, State, Stress, ThingId, Tone,
};

use crate::patients::Patients;
use crate::symbols::{ARREST, BLEEDING, UNCONSCIOUS};

/// The switch for the signs.
pub(crate) const SIGNS: &str = "signs";

/// `mm:ss`, and from one hour on `h:mm:ss`.
pub(crate) fn clock(ms: i64) -> String {
    let (minutes, seconds) = (ms / 60_000, ms / 1000 % 60);
    match minutes / 60 {
        0 => format!("{minutes:02}:{seconds:02}"),
        hours => format!("{hours}:{:02}:{seconds:02}", minutes % 60),
    }
}

impl Scene for Patients {
    fn layers(&self, _: &Now<'_>) -> Result<Vec<Layer>, LayerError> {
        Ok(Vec::new())
    }

    fn changes(&self, now: &Now<'_>) -> Vec<Change> {
        let t = now.t().ms();
        let mut all: BTreeMap<u32, Change> = BTreeMap::new();
        let none = |man: u32| Change {
            thing: ThingId::Man(man),
            symbol: None,
            signs: Vec::new(),
            stress: Stress::Normal,
        };
        for (man, _) in self.out.all() {
            if self.out.since(man, t).is_some() {
                let change = all.entry(man).or_insert_with(|| none(man));
                change.symbol = Some((State::Unconscious, UNCONSCIOUS));
            }
        }
        if now.settings().on(SIGNS) {
            for (man, body) in self.urgent(t) {
                let arrest = body.is_arrested.then_some((ARREST, Tone::Bad));
                let bleeds = (body.bleeding > 0.0).then_some((BLEEDING, Tone::Warning));
                let change = all.entry(man).or_insert_with(|| none(man));
                change.signs = arrest.into_iter().chain(bleeds).collect();
            }
        }
        all.into_values().collect()
    }

    fn about(&self, now: &Now<'_>) -> Vec<Fact> {
        let [thing] = *now.picked() else {
            return Vec::new();
        };
        self.brief(now, thing)
    }

    fn brief(&self, now: &Now<'_>, thing: ThingId) -> Vec<Fact> {
        let (ThingId::Man(man), t) = (thing, now.t().ms()) else {
            return Vec::new();
        };
        let fact = |label: &str, text: String| Fact {
            label: label.to_owned(),
            text,
        };
        let out = self.out.since(man, t);
        let out = out.map(|since| fact("Unconscious since", clock(since)));
        let arrest = self.arrest_since(man, t);
        let arrest = arrest.map(|since| fact("Cardiac arrest", format!("since {}", clock(since))));
        let bleeding = self.bleeding(man, t);
        let bleeding = bleeding.map(|strength| fact("Bleeding", strength.to_owned()));
        [out, arrest, bleeding].into_iter().flatten().collect()
    }
}
