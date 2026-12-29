//! One time window of a run on the map.

use std::collections::BTreeMap;

use hotwash_plugin_api::view_core::{MissionTime, Place, SampleGap};
use hotwash_plugin_api::{
    Areas, Fact, Label, Labels, Layer, LayerError, Lines, Now, Points, Scene, Share, Side, State,
    Symbol, SymbolKind, Symbols, TableError, Tables, ThingId, Tone,
};

use crate::fallen::{self, Fallen};
use crate::markers::{Drawn, Markers};
use crate::options::Filter;
use crate::roster::Roster;
use crate::samples::{self, All, OfMan};
use crate::shots::Shots;

/// From this many metres in a pixel on, a group is one marker.
const GROUPS_FROM: f32 = 2.5;

/// The rows of a window, by who and what they are about.
#[derive(Debug)]
pub(crate) struct CoreScene {
    pub(crate) roster: Roster,
    pub(crate) men: All<OfMan>,
    vehicles: All<Vec<u32>>,
    fallen: Vec<Fallen>,
    shots: Shots,
    markers: Markers,
}

/// A living man at a moment.
pub(crate) struct Living {
    id: u32,
    place: Place,
    side: Side,
    pub(crate) group: Option<u32>,
    /// He sits in a vehicle that is on the map.
    is_inside: bool,
}

/// A vehicle at a moment.
pub(crate) struct Manned {
    pub(crate) id: u32,
    place: Place,
    side: Side,
    /// Its living men, the driver first.
    pub(crate) crew: Vec<u32>,
}

impl CoreScene {
    pub(crate) fn of(tables: &Tables, gap: SampleGap) -> Result<Self, TableError> {
        Ok(Self {
            roster: Roster::of(tables)?,
            men: samples::men(tables, gap)?,
            vehicles: samples::vehicles(tables, gap)?,
            fallen: fallen::all(tables)?,
            shots: Shots::of(tables)?,
            markers: Markers::of(tables)?,
        })
    }

    /// The vehicles that are not destroyed.
    pub(crate) fn vehicles_at(&self, t: MissionTime) -> Vec<Manned> {
        let there = |(id, samples): (&u32, &samples::Samples<Vec<u32>>)| {
            if !self.roster.is_alive(*id, t.ms()) {
                return None;
            }
            let (place, crew) = samples.at(t)?;
            let living = crew
                .iter()
                .filter(|man| self.roster.is_alive(**man, t.ms()));
            let crew: Vec<u32> = living.copied().collect();
            let side = match crew.first() {
                Some(man) => self.roster.side_at(*man, t.ms()),
                None => self.own_side(*id),
            };
            Some(Manned {
                id: *id,
                place,
                side,
                crew,
            })
        };
        self.vehicles.iter().filter_map(there).collect()
    }

    fn own_side(&self, vehicle: u32) -> Side {
        let vehicle = self.roster.vehicle(vehicle);
        vehicle.map_or(Side::Unknown, |vehicle| vehicle.side)
    }

    /// The living men.
    pub(crate) fn men_at(&self, t: MissionTime, vehicles: &[Manned]) -> Vec<Living> {
        let there = |(id, samples): (&u32, &samples::Samples<OfMan>)| {
            if !self.roster.is_alive(*id, t.ms()) {
                return None;
            }
            let (place, newest) = samples.at(t)?;
            let vehicle = vehicles.iter().find(|v| v.id == newest.vehicle);
            Some(Living {
                id: *id,
                place: vehicle.map_or(place, |v| v.place),
                side: self.roster.side_at(*id, t.ms()),
                group: self.roster.group_at(*id, t.ms()),
                is_inside: vehicle.is_some(),
            })
        };
        self.men.iter().filter_map(there).collect()
    }

    /// Whether a vehicle is shown: one of its men is, or it is empty and its own side is.
    fn shows(&self, filter: Filter, vehicle: &Manned, t: i64) -> bool {
        let man = |man: &u32| {
            let side = self.roster.side_at(*man, t);
            filter.passes(side, self.roster.group_at(*man, t))
        };
        if vehicle.crew.is_empty() {
            filter.passes(vehicle.side, None)
        } else {
            vehicle.crew.iter().any(man)
        }
    }

    fn fallen_at(&self, filter: Filter, t: i64) -> Vec<Symbol> {
        let there = self.fallen.iter().take_while(|fallen| fallen.t <= t);
        let symbol = |fallen: &Fallen| {
            let (side, group) = if fallen.man == 0 {
                (self.own_side(fallen.id), None)
            } else {
                let side = self.roster.side_at(fallen.man, fallen.t);
                (side, self.roster.group_at(fallen.man, fallen.t))
            };
            filter.passes(side, group).then(|| Symbol {
                place: fallen.place,
                heading: fallen.heading,
                tone: Tone::Side(side),
                kind: if fallen.is_vehicle {
                    SymbolKind::Vehicle
                } else {
                    SymbolKind::Dead
                },
                state: State::Dead,
                strength: Share::FULL,
                thing: Some(fallen.thing()),
            })
        };
        there.filter_map(symbol).collect()
    }

    /// A marker for each group in the middle of its men.
    fn group_markers(&self, men: &[&Living]) -> (Vec<Symbol>, Vec<Label>) {
        let mut groups: BTreeMap<u32, Vec<&Living>> = BTreeMap::new();
        for man in men {
            if let Some(group) = man.group {
                groups.entry(group).or_default().push(man);
            }
        }
        let marker = |(id, men): (&u32, &Vec<&Living>)| {
            let group = self.roster.group(*id)?;
            let place = middle(men);
            let symbol = Symbol {
                place,
                heading: 0.0,
                tone: Tone::Side(group.side),
                kind: SymbolKind::Group,
                state: State::Other,
                strength: Share::FULL,
                thing: Some(ThingId::Group(*id)),
            };
            let text = format!("{} {}", group.callsign, men.len());
            Some((symbol, label(place, text, group.side)))
        };
        groups.iter().filter_map(marker).unzip()
    }
}

/// The mean place of some men.
fn middle(men: &[&Living]) -> [f32; 3] {
    let average = |of: fn(&Place) -> f32| {
        let count = u16::try_from(men.len()).map_or(f32::MAX, f32::from);
        men.iter().map(|man| of(&man.place) / count).sum()
    };
    [average(|p| p.x), average(|p| p.y), average(|p| p.z)]
}

fn spot(place: &Place) -> [f32; 3] {
    [place.x, place.y, place.z]
}

fn label(place: [f32; 3], text: String, side: Side) -> Label {
    Label {
        place,
        text,
        tone: Tone::Side(side),
        strength: Share::FULL,
    }
}

fn living(kind: SymbolKind, thing: ThingId, place: &Place, side: Side) -> Symbol {
    Symbol {
        place: spot(place),
        heading: place.heading,
        tone: Tone::Side(side),
        kind,
        state: State::Other,
        strength: Share::FULL,
        thing: Some(thing),
    }
}

impl Scene for CoreScene {
    fn layers(&self, now: &Now<'_>) -> Result<Vec<Layer>, LayerError> {
        let (t, settings) = (now.t(), now.settings());
        let filter = Filter::of(settings);
        let vehicles = self.vehicles_at(t);
        let men = self.men_at(t, &vehicles);
        let men = men.iter().filter(|m| filter.passes(m.side, m.group));
        let shown = vehicles.iter().filter(|v| self.shows(filter, v, t.ms()));

        let mut labels = Vec::new();
        let mut manned = Vec::new();
        for v in shown {
            manned.push(living(
                SymbolKind::Vehicle,
                ThingId::Vehicle(v.id),
                &v.place,
                v.side,
            ));
            if !v.crew.is_empty() {
                labels.push(label(spot(&v.place), v.crew.len().to_string(), v.side));
            }
        }
        let is_far = now.metres_per_pixel() >= GROUPS_FROM;
        let (grouped, single): (Vec<&Living>, Vec<&Living>) =
            men.partition(|man| is_far && man.group.is_some());
        let (groups, callsigns) = self.group_markers(&grouped);
        labels.extend(callsigns);
        let on_foot = single.into_iter().filter(|man| !man.is_inside);
        let mut walking = Vec::new();
        for man in on_foot {
            walking.push(living(
                SymbolKind::Man,
                ThingId::Man(man.id),
                &man.place,
                man.side,
            ));
            let name = self.roster.player_name(man.id, t.ms());
            if let Some(name) = name.filter(|_| settings.on("names")) {
                labels.push(label(spot(&man.place), name.to_owned(), man.side));
            }
        }
        let fallen = if settings.on("fallen") {
            self.fallen_at(filter, t.ms())
        } else {
            Vec::new()
        };
        let shots = if settings.on("shots") {
            self.shots.at(t.ms(), &self.roster, filter)
        } else {
            Vec::new()
        };
        let markers = if settings.on("markers") {
            self.markers.at(t.ms(), now.metres_per_pixel())
        } else {
            Drawn::default()
        };
        Ok(vec![
            Layer::Areas(Areas::new("areas", markers.areas)?),
            Layer::Lines(Lines::new("marker-lines", markers.lines)?),
            Layer::Lines(Lines::new("shots", shots)?),
            Layer::Points(Points::new("icons", markers.icons)?),
            Layer::Symbols(Symbols::new("fallen", fallen)?),
            Layer::Symbols(Symbols::new("vehicles", manned)?),
            Layer::Symbols(Symbols::new("men", walking)?),
            Layer::Symbols(Symbols::new("groups", groups)?),
            Layer::Labels(Labels::new("labels", labels)?),
            Layer::Labels(Labels::new("marker-texts", markers.texts)?),
        ])
    }

    fn about(&self, now: &Now<'_>, thing: ThingId) -> Vec<Fact> {
        self.facts(now.t(), thing)
    }
}
