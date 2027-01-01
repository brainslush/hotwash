//! How each man is at a moment.

use std::collections::BTreeMap;

use hotwash_plugin_api::{TableError, Tables};

use crate::out::Unconscious;
use crate::rows::{self, Body, Rows, Vitals};
use crate::words;

/// So long a measurement says how a man is now, in ms. They come every 20 s while he is not well.
const FRESH_MS: i64 = 40_000;
/// A man's blood when he has lost none, in litres.
const ALL_BLOOD_L: f32 = 6.0;
/// With less blood than this ACE counts him as having lost a good part of it.
const LOW_BLOOD_L: f32 = 5.1;

/// The rows of each man, in the order of time.
type ByMan<T> = BTreeMap<u32, Vec<(i64, T)>>;

/// The state of all men over a run.
#[derive(Debug, Clone)]
pub(crate) struct Patients {
    /// When each died, in ms.
    deaths: BTreeMap<u32, i64>,
    pub(crate) out: Unconscious,
    /// None if the run does not have it.
    bodies: Option<ByMan<Body>>,
    vitals: ByMan<Vitals>,
}

fn by_man<T>(rows: Rows<T>) -> ByMan<T> {
    let mut all: ByMan<T> = BTreeMap::new();
    for (t, man, row) in rows {
        all.entry(man).or_default().push((t, row));
    }
    for all in all.values_mut() {
        all.sort_by_key(|(t, _)| *t);
    }
    all
}

/// The rows up to a time.
fn until<T>(all: &[(i64, T)], t: i64) -> &[(i64, T)] {
    &all[..all.partition_point(|(at, _)| *at <= t)]
}

impl Patients {
    pub(crate) fn of(whole: &Tables) -> Result<Self, TableError> {
        let deaths = rows::deaths(whole)?;
        Ok(Self {
            out: Unconscious::of(whole, &deaths)?,
            deaths: deaths.into_iter().map(|(man, d)| (man, d.t)).collect(),
            bodies: rows::bodies(whole)?.map(by_man),
            vitals: by_man(rows::vitals(whole)?),
        })
    }

    fn is_dead(&self, man: u32, t: i64) -> bool {
        self.deaths.get(&man).is_some_and(|death| *death <= t)
    }

    /// What is known of the living up to a time, by man.
    fn bodies(&self, t: i64) -> impl Iterator<Item = (u32, &[(i64, Body)])> {
        let all = self.bodies.iter().flatten();
        all.filter(move |(man, _)| !self.is_dead(**man, t))
            .map(move |(man, all)| (*man, until(all, t)))
    }

    /// Who bleeds or is in cardiac arrest, and how he is.
    pub(crate) fn urgent(&self, t: i64) -> impl Iterator<Item = (u32, Body)> + '_ {
        let last = self.bodies(t);
        let last = last.filter_map(|(man, all)| Some((man, all.last()?.1)));
        last.filter(|(_, body)| body.is_arrested || body.bleeding > 0.0)
    }

    fn body(&self, man: u32, t: i64) -> Option<&[(i64, Body)]> {
        let all = self.bodies.as_ref()?.get(&man)?;
        (!self.is_dead(man, t)).then(|| until(all, t))
    }

    /// Since when his heart has stopped.
    pub(crate) fn arrest_since(&self, man: u32, t: i64) -> Option<i64> {
        let all = self.body(man, t)?.iter().rev();
        let arrest = all.take_while(|(_, body)| body.is_arrested);
        arrest.last().map(|(t, _)| *t)
    }

    /// How strongly he bleeds.
    pub(crate) fn bleeding(&self, man: u32, t: i64) -> Option<&'static str> {
        words::bleeding(self.body(man, t)?.last()?.1.bleeding)
    }

    /// How he is, in a line.
    pub(crate) fn now(&self, man: u32, t: i64) -> String {
        if self.is_dead(man, t) {
            return "dead".to_owned();
        }
        let is_out = self.out.since(man, t).is_some();
        let blood = self.measured(man, t).map(|(_, vitals)| vitals.blood);
        let has_all_blood = blood.is_none_or(|blood| blood >= ALL_BLOOD_L);
        let mut all = Vec::new();
        let body = self
            .body(man, t)
            .and_then(<[_]>::last)
            .map(|(_, body)| body);
        if body.is_some_and(|body| body.is_arrested) {
            all.push("cardiac arrest".to_owned());
        }
        if is_out {
            all.push("unconscious".to_owned());
        }
        if let Some(body) = body {
            if let Some(strength) = words::bleeding(body.bleeding) {
                all.push(format!("bleeding {strength}"));
            } else if body.open != 0 {
                all.push("open wounds, not bleeding".to_owned());
            }
            if blood.is_some_and(|blood| blood < LOW_BLOOD_L) {
                all.push("low blood".to_owned());
            }
            for (what, bits) in [
                ("tourniquet on the", body.tourniquets),
                ("broken", body.fractures),
                ("splint on the", body.splints),
            ] {
                if bits != 0 {
                    all.push(format!("{what} {}", words::parts(bits)));
                }
            }
        }
        match (&all[..], &self.bodies) {
            ([], Some(_)) if has_all_blood => "well".to_owned(),
            // In a run without his state more is not known.
            ([], _) => "awake".to_owned(),
            _ => all.join(", "),
        }
    }

    /// What was measured last and when, if that is not long ago.
    fn measured(&self, man: u32, t: i64) -> Option<&(i64, Vitals)> {
        let last = until(self.vitals.get(&man)?, t).last()?;
        (!self.is_dead(man, t) && t - last.0 <= FRESH_MS).then_some(last)
    }

    /// What was measured last, in a line, if that is not long ago.
    pub(crate) fn vitals(&self, man: u32, t: i64) -> Option<String> {
        let (at, vitals) = self.measured(man, t)?;
        let Vitals { blood, pulse, .. } = vitals;
        let [low, high] = vitals.pressure;
        let oxygen = vitals
            .oxygen
            .map(|oxygen| format!(", oxygen {oxygen:.0} %"));
        let oxygen = oxygen.unwrap_or_default();
        let ago = (t - at) / 1000;
        Some(format!(
            "Blood {blood:.1} l, pulse {pulse:.0}, {high:.0}/{low:.0}{oxygen} ({ago} s ago)"
        ))
    }
}
