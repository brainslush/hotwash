//! What is told about a picked thing.

use hotwash_plugin_api::view_core::MissionTime;
use hotwash_plugin_api::{Fact, ThingId};

use crate::options::side_name;
use crate::scene::CoreScene;

fn fact(label: &str, text: impl Into<String>) -> Fact {
    Fact {
        label: label.to_owned(),
        text: text.into(),
    }
}

impl CoreScene {
    /// Nothing about a thing the run does not have.
    pub(crate) fn facts(&self, t: MissionTime, thing: ThingId) -> Vec<Fact> {
        let facts = match thing {
            ThingId::Man(id) => self.man(t, id),
            ThingId::Vehicle(id) => self.vehicle(t, id),
            ThingId::Group(id) => self.group(t, id),
            _ => None,
        };
        facts.unwrap_or_default()
    }

    fn man(&self, t: MissionTime, id: u32) -> Option<Vec<Fact>> {
        let ms = t.ms();
        let man = self.roster.man(id)?;
        let mut facts = vec![fact("Name", self.roster.name(id, ms)?)];
        let group = self.roster.group_at(id, ms);
        let group = group.and_then(|group| self.roster.group(group));
        facts.extend(group.map(|group| fact("Group", &*group.callsign)));
        facts.push(fact("Role", &*man.role));
        facts.push(fact("Side", side_name(self.roster.side_at(id, ms))));
        if !self.roster.is_alive(id, ms) {
            facts.push(fact("Health", "dead"));
        } else if let Some((_, newest)) = self.men.get(&id).and_then(|all| all.at(t)) {
            let health = (1.0 - newest.damage.clamp(0.0, 1.0)) * 100.0;
            facts.push(fact("Health", format!("{health:.0} %")));
        }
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
        let men = self.men_at(t, &[]);
        let alive = men.iter().filter(|man| man.group == Some(id)).count();
        Some(vec![
            fact("Callsign", &*group.callsign),
            fact("Side", side_name(group.side)),
            fact("Men alive", alive.to_string()),
        ])
    }
}
