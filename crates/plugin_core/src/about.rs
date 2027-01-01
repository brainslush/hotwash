//! What is told about a picked thing.

use std::collections::{BTreeMap, BTreeSet};

use hotwash_plugin_api::view_core::MissionTime;
use hotwash_plugin_api::{Fact, Now, ThingId};

use crate::clock::clock;
use crate::options::side_name;
use crate::scene::CoreScene;

fn fact(label: &str, text: impl Into<String>) -> Fact {
    Fact {
        label: label.to_owned(),
        text: text.into(),
    }
}

impl CoreScene {
    /// Nothing about a thing the run does not have. Several picked men are told of by their squads.
    pub(crate) fn facts(&self, now: &Now<'_>) -> Vec<Fact> {
        let t = now.t();
        let one = |thing: &ThingId| match *thing {
            ThingId::Man(id) => self.man(t, id),
            ThingId::Vehicle(id) => self.vehicle(t, id),
            ThingId::Group(id) => self.group(t, id),
            _ => None,
        };
        if let [thing] = now.picked() {
            return one(thing).unwrap_or_default();
        }
        let vehicles = now.picked().iter();
        let vehicles = vehicles.filter(|thing| matches!(thing, ThingId::Vehicle(_)));
        let vehicles = vehicles.filter_map(one).flatten();
        self.squads(t, now.picked())
            .into_iter()
            .chain(vehicles)
            .collect()
    }

    /// The least that tells who or what a thing is.
    pub(crate) fn card(&self, now: &Now<'_>, thing: ThingId) -> Vec<Fact> {
        let t = now.t();
        match thing {
            ThingId::Man(id) => {
                let name = self.name_and_group(t, id).into_iter().flatten();
                name.chain(self.health(t, id)).collect()
            }
            ThingId::Vehicle(id) => self.vehicle(t, id).unwrap_or_default(),
            ThingId::Group(id) => self.group(t, id).unwrap_or_default(),
            ThingId::Cluster(man) => self.squads(t, &self.men_with(now, man)),
            // Kinds this plugin does not draw.
            _ => Vec::new(),
        }
    }

    /// None if the run does not have him.
    fn name_and_group(&self, t: MissionTime, id: u32) -> Option<Vec<Fact>> {
        let mut facts = vec![fact("Name", self.roster.name(id, t.ms())?)];
        let group = self.roster.group_at(id, t.ms());
        let group = group.and_then(|group| self.roster.group(group));
        facts.extend(group.map(|group| fact("Group", &*group.callsign)));
        Some(facts)
    }

    fn health(&self, t: MissionTime, id: u32) -> Option<Fact> {
        self.roster.man(id)?;
        if !self.roster.is_alive(id, t.ms()) {
            return Some(fact("Health", "dead"));
        }
        let (_, newest) = self.men.get(&id)?.at(t)?;
        let health = (1.0 - newest.damage.clamp(0.0, 1.0)) * 100.0;
        Some(fact("Health", format!("{health:.0} %")))
    }

    fn man(&self, t: MissionTime, id: u32) -> Option<Vec<Fact>> {
        let ms = t.ms();
        let man = self.roster.man(id)?;
        let mut facts = self.name_and_group(t, id)?;
        facts.push(fact("Role", &*man.role));
        facts.push(fact("Side", side_name(self.roster.side_at(id, ms))));
        facts.extend(self.health(t, id));
        facts.extend(self.hits.last_of(id, ms).map(|hit| {
            let by = self.roster.call(hit.by, hit.t).unwrap_or("unknown");
            fact("Hit by", format!("{} {by}", clock(hit.t)))
        }));
        Some(facts)
    }

    fn vehicle(&self, t: MissionTime, id: u32) -> Option<Vec<Fact>> {
        let mut facts = vec![fact("Class", &*self.roster.vehicle(id)?.class)];
        let vehicles = self.vehicles_at(t);
        if let Some(vehicle) = vehicles.iter().find(|v| v.id == id) {
            let names = vehicle.crew.iter();
            let names = names.filter_map(|man| self.roster.name(*man, t.ms()));
            let names: Vec<&str> = names.collect();
            let crew = if names.is_empty() {
                "empty".to_owned()
            } else {
                names.join(", ")
            };
            facts.push(fact("Crew", crew));
        }
        Some(facts)
    }

    fn group(&self, t: MissionTime, id: u32) -> Option<Vec<Fact>> {
        let group = self.roster.group(id)?;
        let alive = self.living_of(id, t).count();
        Some(vec![
            fact("Callsign", &*group.callsign),
            fact("Side", side_name(group.side)),
            fact("Men alive", alive.to_string()),
        ])
    }

    /// A line for each squad with picked men, by its name: how many of its living men they are.
    fn squads(&self, t: MissionTime, picked: &[ThingId]) -> Vec<Fact> {
        let ms = t.ms();
        let mut squads: BTreeMap<(Option<u32>, &str), BTreeSet<u32>> = BTreeMap::new();
        for thing in picked {
            match *thing {
                ThingId::Man(id) if self.roster.man(id).is_some() => {
                    let side = side_name(self.roster.side_at(id, ms));
                    let men = squads.entry((self.roster.group_at(id, ms), side));
                    men.or_default().extend(self.is_living(id, t).then_some(id));
                }
                ThingId::Group(id) => {
                    if let Some(group) = self.roster.group(id) {
                        let men = squads.entry((Some(id), side_name(group.side)));
                        men.or_default().extend(self.living_of(id, t));
                    }
                }
                _ => {}
            }
        }
        // All squads in one go over the men: this is asked several times a second.
        let groups = squads.keys().filter_map(|(group, _)| *group);
        let mut living: BTreeMap<u32, usize> = groups.map(|group| (group, 0)).collect();
        for id in self.men.keys() {
            let group = self.roster.group_at(*id, ms);
            if let Some(count) = group.and_then(|group| living.get_mut(&group)) {
                *count += usize::from(self.is_living(*id, t));
            }
        }
        let line = |((group, side), men): ((Option<u32>, &str), BTreeSet<u32>)| {
            let here = men.len();
            let all = group.map_or(here, |group| living.get(&group).copied().unwrap_or(here));
            let count = match (here, all) {
                (1, 1) => "1 man".to_owned(),
                _ if here == all => format!("{all} men"),
                _ => format!("{here} of {all} men"),
            };
            let name = group.and_then(|group| self.roster.group(group));
            let name = name.map_or("No group", |group| &*group.callsign);
            (group.is_none(), fact(name, format!("{count}, {side}")))
        };
        let mut lines: Vec<(bool, Fact)> = squads.into_iter().map(line).collect();
        lines.sort_by(|a, b| (a.0, &a.1.label).cmp(&(b.0, &b.1.label)));
        lines.into_iter().map(|(_, fact)| fact).collect()
    }
}
