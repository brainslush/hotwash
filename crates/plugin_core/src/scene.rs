//! One time window of a run on the map.

use std::collections::BTreeMap;
use std::sync::Arc;

use hotwash_plugin_api::view_core::{MissionTime, Place, SampleGap};
use hotwash_plugin_api::{
    Areas, Fact, Label, Labels, Layer, LayerError, Lines, Now, Point, Points, Scene, Settings,
    Share, Side, State, Symbol, SymbolKind, Symbols, TableError, Tables, ThingId, Tone,
};

use crate::cluster::{self, Cluster, Together, FAR};
use crate::driver::Drivers;
use crate::fallen::{self, Fallen};
use crate::hits::Hits;
use crate::kills::{self, Row};
use crate::markers::{Drawn, Markers};
use crate::options::{Filter, CLOSE};
use crate::past::{self, Marks};
use crate::roster::Roster;
use crate::samples::{self, All, OfMan, Samples};
use crate::shots::Shots;
use crate::trails::Kept;

/// A marker covers what is this near to its middle.
const MARKER_PX: f32 = 9.0;
/// How strong the dot of a man is who is away from his marker.
const FAINT: f32 = 0.55;
/// How strong a vehicle is that somebody used and nobody living is in.
const EMPTY: f32 = 0.5;

/// The rows of a window, by who and what they are about.
#[derive(Debug)]
pub(crate) struct CoreScene {
    pub(crate) roster: Roster,
    pub(crate) men: All<OfMan>,
    pub(crate) vehicles: All<Vec<u32>>,
    drivers: Drivers,
    pub(crate) fallen: Vec<Fallen>,
    pub(crate) kills: Vec<Row>,
    pub(crate) hits: Hits,
    shots: Shots,
    markers: Markers,
    pub(crate) steps: Kept,
    pub(crate) together: Together,
    pub(crate) unbroken: cluster::Unbroken,
    pub(crate) marks: Marks,
    pub(crate) paths: past::Kept,
}

/// A living man at a moment.
pub(crate) struct Living {
    pub(crate) id: u32,
    pub(crate) place: Place,
    pub(crate) side: Side,
    pub(crate) group: Option<u32>,
    /// The one he sits in, if it is on the map.
    pub(crate) vehicle: Option<u32>,
}

/// A vehicle at a moment.
pub(crate) struct Manned {
    pub(crate) id: u32,
    pub(crate) place: Place,
    /// That of its first living man, else of its last driver; `Unknown` if nobody was ever in it.
    pub(crate) side: Side,
    /// Its living men, the driver first.
    pub(crate) crew: Vec<u32>,
}

impl CoreScene {
    pub(crate) fn of(tables: &Tables, gap: SampleGap) -> Result<Self, TableError> {
        Ok(Self {
            roster: Roster::of(tables)?,
            men: samples::men(tables, gap)?,
            vehicles: samples::vehicles(tables, gap)?,
            drivers: Drivers::of(tables)?,
            fallen: fallen::all(tables)?,
            kills: kills::rows(tables)?,
            hits: Hits::of(tables)?,
            shots: Shots::of(tables)?,
            markers: Markers::of(tables)?,
            steps: Kept::default(),
            together: Together::of(tables)?,
            unbroken: cluster::Unbroken::default(),
            marks: Marks::of(tables)?,
            paths: past::Kept::default(),
        })
    }

    /// The vehicles that are not destroyed.
    pub(crate) fn vehicles_at(&self, t: MissionTime) -> Vec<Manned> {
        let all = self.vehicles.iter();
        let there = all.filter(|(id, _)| self.roster.is_alive(**id, t.ms()));
        let manned = there.filter_map(|(id, samples)| self.manned(*id, samples, t));
        manned.collect()
    }

    /// A vehicle and who is alive in it.
    pub(crate) fn manned(
        &self,
        id: u32,
        samples: &Samples<Vec<u32>>,
        t: MissionTime,
    ) -> Option<Manned> {
        let (place, crew) = samples.at(t)?;
        let living = crew
            .iter()
            .filter(|man| self.roster.is_alive(**man, t.ms()));
        let crew: Vec<u32> = living.copied().collect();
        let who = crew.first().copied();
        let who = who.or_else(|| self.drivers.last(id, t.ms()));
        let side = who.map_or(Side::Unknown, |man| self.roster.side_at(man, t.ms()));
        Some(Manned {
            id,
            place,
            side,
            crew,
        })
    }

    /// Whether a man sits in a vehicle that is on the map.
    pub(crate) fn is_inside(&self, man: &Samples<OfMan>, t: MissionTime) -> bool {
        let vehicle = man.at(t).map_or(0, |(_, newest)| newest.vehicle);
        let on_map = self.vehicles.get(&vehicle).and_then(|all| all.at(t));
        on_map.is_some() && self.roster.is_alive(vehicle, t.ms())
    }

    /// The living men.
    pub(crate) fn men_at(&self, t: MissionTime, vehicles: &[Manned]) -> Vec<Living> {
        let there = |(id, samples): (&u32, &Samples<OfMan>)| {
            if !self.roster.is_alive(*id, t.ms()) {
                return None;
            }
            let (place, newest) = samples.at(t)?;
            let vehicle = vehicles.iter().find(|v| v.id == newest.vehicle);
            let group = self.roster.group_at(*id, t.ms());
            Some(Living {
                id: *id,
                place: vehicle.map_or(place, |v| v.place),
                side: self.roster.side_in(*id, group),
                group,
                vehicle: vehicle.map(|v| v.id),
            })
        };
        self.men.iter().filter_map(there).collect()
    }

    /// The living men of a group. Looks up only where these are.
    pub(crate) fn living_of(&self, group: u32, t: MissionTime) -> impl Iterator<Item = u32> + '_ {
        let of = self.men.keys().copied();
        let of = of.filter(move |id| self.roster.group_at(*id, t.ms()) == Some(group));
        of.filter(move |id| self.is_living(*id, t))
    }

    /// Whether a man is alive and on the map.
    pub(crate) fn is_living(&self, id: u32, t: MissionTime) -> bool {
        let is_there = |samples: &Samples<OfMan>| samples.at(t).is_some();
        self.roster.is_alive(id, t.ms()) && self.men.get(&id).is_some_and(is_there)
    }

    /// Whether a vehicle is shown: one of its men is, or it is empty and the side of its last driver
    /// is.
    pub(crate) fn shows_vehicle(&self, filter: Filter, vehicle: &Manned, t: i64) -> bool {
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

    /// The trails of everybody close up, and the paths of what is picked.
    fn ways(
        &self,
        now: &Now<'_>,
        filter: Filter,
        there: &past::There<'_>,
    ) -> Result<[Lines; 4], LayerError> {
        let none = |id| Lines::new(id, Vec::new());
        let [mut trails, mut ends] = [none("trails")?, none("trail-ends")?];
        if !now.settings().on("trails") {
            return Ok([trails, ends, none("paths")?, none("path-ends")?]);
        }
        let is_close = now.metres_per_pixel() <= CLOSE;
        if is_close {
            [trails, ends] = self.trails(now, filter, there.living)?;
        }
        let [paths, path_ends] = self.paths(now, filter, there, is_close)?;
        Ok([trails, ends, paths, path_ends])
    }

    /// Whether one of some men is picked, or his group.
    pub(crate) fn has_picked(&self, now: &Now<'_>, men: &[u32]) -> bool {
        let picked = now.picked();
        // Mostly men are picked, and then nobody's group matters.
        let has_group = picked
            .iter()
            .any(|thing| matches!(thing, ThingId::Group(_)));
        let is_picked = |man: &u32| {
            let group = || self.roster.group_at(*man, now.t().ms());
            picked.contains(&ThingId::Man(*man))
                || has_group && group().is_some_and(|group| picked.contains(&ThingId::Group(group)))
        };
        !picked.is_empty() && men.iter().any(is_picked)
    }

    /// The side and group of somebody killed, or of the last man of a wreck.
    pub(crate) fn belonged(&self, fallen: &Fallen) -> (Side, Option<u32>) {
        if fallen.man == 0 {
            return (Side::Unknown, None);
        }
        let side = self.roster.side_at(fallen.man, fallen.t);
        (side, self.roster.group_at(fallen.man, fallen.t))
    }

    fn fallen_at(&self, filter: Filter, t: i64) -> Vec<Symbol> {
        let there = self.fallen.iter().take_while(|fallen| fallen.t <= t);
        let symbol = |fallen: &Fallen| {
            let (side, group) = self.belonged(fallen);
            filter.passes(side, group).then(|| Symbol {
                place: fallen.place,
                heading: fallen.heading,
                tone: if fallen.is_vehicle {
                    Tone::Muted
                } else {
                    Tone::Side(side)
                },
                kind: if fallen.is_vehicle {
                    SymbolKind::Vehicle
                } else {
                    SymbolKind::Dead
                },
                state: State::Dead,
                strength: Share::FULL,
                thing: Some(fallen.thing()),
                men: Arc::default(),
                is_picked: false,
            })
        };
        there.filter_map(symbol).collect()
    }

    /// A marker for each cluster, with what it is called.
    fn cluster_markers(
        &self,
        now: &Now<'_>,
        clusters: &[Cluster],
        all_men: &[Living],
    ) -> (Vec<Symbol>, Vec<Label>) {
        let mut squads: BTreeMap<u32, usize> = BTreeMap::new();
        for group in all_men.iter().filter_map(|man| man.group) {
            *squads.entry(group).or_default() += 1;
        }
        let markers = clusters.iter().filter(|cluster| cluster.men.len() > 1);
        let marker = |cluster: &Cluster| {
            let count = cluster.men.len();
            let groups = self.groups_of(&cluster.men, now.t());
            let largest = groups.first();
            let first = largest.and_then(|(group, _)| self.roster.group(*group));
            // Among several, a squad says who they are only if most of it is here.
            let is_few =
                |(group, here): &(u32, usize)| squads.get(group).is_some_and(|all| here * 2 < *all);
            let is_mixed = groups.len() > 1 && largest.is_some_and(is_few);
            let text = match (first, groups.len()) {
                (None, _) => count.to_string(),
                _ if is_mixed => format!("Mixed, {count}"),
                (Some(group), 1) => format!("{}, {count}", group.callsign),
                (Some(group), all) => format!("{} +{}, {count}", group.callsign, all - 1),
            };
            let symbol = Symbol {
                men: cluster.men[..].into(),
                is_picked: self.has_picked(now, &cluster.men),
                ..living(
                    SymbolKind::Group,
                    cluster.thing,
                    &cluster.place,
                    cluster.side,
                )
            };
            (
                symbol,
                label(cluster.thing, spot(&cluster.place), text, cluster.side),
            )
        };
        markers.map(marker).unzip()
    }
}

/// A faint dot at the place of each man of a marker who is not under it.
fn men_away(now: &Now<'_>, clusters: &[Cluster], living: &[Living]) -> Vec<Point> {
    let markers = clusters.iter().filter(|cluster| cluster.men.len() > 1);
    let middle = |cluster: &Cluster| {
        let place = [cluster.place.x, cluster.place.y];
        cluster
            .men
            .iter()
            .map(move |man| (*man, place))
            .collect::<Vec<_>>()
    };
    let middles: BTreeMap<u32, [f32; 2]> = markers.flat_map(middle).collect();
    let dot = |man: &Living| {
        let [x, y] = *middles.get(&man.id)?;
        let far_m = (man.place.x - x).hypot(man.place.y - y);
        (far_m > MARKER_PX * now.metres_per_pixel()).then(|| Point {
            place: spot(&man.place),
            tone: Tone::Side(man.side),
            // The page draws it as small as a point gets.
            radius_m: 0.1,
            strength: Share::new(FAINT),
            thing: Some(ThingId::Man(man.id)),
        })
    };
    living.iter().filter_map(dot).collect()
}

fn spot(place: &Place) -> [f32; 3] {
    [place.x, place.y, place.z]
}

/// The tone of a vehicle: grey if nobody was ever in it.
pub(crate) fn tone_of(side: Side) -> Tone {
    match side {
        Side::Unknown => Tone::Muted,
        side => Tone::Side(side),
    }
}

fn label(thing: ThingId, place: [f32; 3], text: String, side: Side) -> Label {
    Label {
        thing: Some(thing),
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
        men: Arc::default(),
        is_picked: false,
    }
}

/// What a switch turns on.
fn chosen<T>(settings: &Settings, switch: &str, all: impl FnOnce() -> Vec<T>) -> Vec<T> {
    if settings.on(switch) {
        all()
    } else {
        Vec::new()
    }
}

impl Scene for CoreScene {
    fn layers(&self, now: &Now<'_>) -> Result<Vec<Layer>, LayerError> {
        let (t, settings) = (now.t(), now.settings());
        let filter = Filter::of(settings);
        let vehicles = self.vehicles_at(t);
        let all_men = self.men_at(t, &vehicles);
        let shown = vehicles.iter();
        let shown = shown.filter(|v| self.shows_vehicle(filter, v, t.ms()));

        let is_far = now.metres_per_pixel() >= FAR;
        let clusters = if now.metres_per_pixel() > CLOSE {
            self.clusters_at(now, filter, &all_men)
        } else {
            Vec::new()
        };
        let is_picked = |men: &[u32]| self.has_picked(now, men);

        let mut labels = Vec::new();
        let mut manned = Vec::new();
        for v in shown {
            let thing = ThingId::Vehicle(v.id);
            let is_light = v.crew.is_empty() && v.side != Side::Unknown;
            manned.push(Symbol {
                is_picked: is_picked(&v.crew),
                tone: tone_of(v.side),
                strength: Share::new(if is_light { EMPTY } else { 1.0 }),
                ..living(SymbolKind::Vehicle, thing, &v.place, v.side)
            });
            if !v.crew.is_empty() {
                labels.push(label(
                    thing,
                    spot(&v.place),
                    v.crew.len().to_string(),
                    v.side,
                ));
            }
        }
        let (single, groups) = if is_far {
            let (groups, names) = self.cluster_markers(now, &clusters, &all_men);
            labels.extend(names);
            let single = clusters.iter().filter(|cluster| cluster.men.len() == 1);
            let single = single.map(|one| (one.men[0], one.thing, one.place, one.side));
            (single.collect(), groups)
        } else {
            let men = all_men.iter().filter(|man| man.vehicle.is_none());
            let men = men.filter(|man| filter.passes(man.side, man.group));
            let single = men.map(|man| (man.id, ThingId::Man(man.id), man.place, man.side));
            (single.collect::<Vec<_>>(), Vec::new())
        };
        let dots = if is_far {
            men_away(now, &clusters, &all_men)
        } else {
            Vec::new()
        };
        let mut walking = Vec::new();
        for (id, thing, place, side) in single {
            walking.push(Symbol {
                is_picked: is_picked(&[id]),
                ..living(SymbolKind::Man, thing, &place, side)
            });
            let name = self.roster.player_name(id, t.ms());
            if let Some(name) = name.filter(|_| settings.on("names")) {
                labels.push(label(thing, spot(&place), name.to_owned(), side));
            }
        }
        let fallen = chosen(settings, "fallen", || self.fallen_at(filter, t.ms()));
        let there = past::There {
            living: &all_men,
            vehicles: &vehicles,
            markers: &clusters,
        };
        let [trails, trail_ends, paths, path_ends] = self.ways(now, filter, &there)?;
        let shots = chosen(settings, "shots", || {
            self.shots.at(t.ms(), &self.roster, filter)
        });
        let kill_lines = chosen(settings, "hits", || self.kill_lines(now, filter));
        let rings = chosen(settings, "hits", || self.hit_rings(now, filter));
        let markers = if settings.on("markers") {
            self.markers.at(t.ms(), now.metres_per_pixel())
        } else {
            Drawn::default()
        };
        Ok(vec![
            Layer::Areas(Areas::new("areas", markers.areas)?),
            Layer::Lines(Lines::new("marker-lines", markers.lines)?),
            Layer::Lines(trails),
            Layer::Lines(trail_ends),
            Layer::Lines(paths),
            Layer::Lines(path_ends),
            Layer::Lines(Lines::new("shots", shots)?),
            Layer::Lines(Lines::new("kill-lines", kill_lines)?),
            Layer::Lines(Lines::new("hits", rings)?),
            Layer::Points(Points::new("icons", markers.icons)?),
            Layer::Points(Points::new("men-away", dots)?),
            Layer::Symbols(Symbols::new("fallen", fallen)?),
            Layer::Symbols(Symbols::new("vehicles", manned)?),
            Layer::Symbols(Symbols::new("men", walking)?),
            Layer::Symbols(Symbols::new("groups", groups)?),
            Layer::Labels(Labels::new("labels", labels)?),
            Layer::Labels(Labels::new("marker-texts", markers.texts)?),
        ])
    }

    fn picks(&self, now: &Now<'_>, thing: ThingId) -> Vec<ThingId> {
        match thing {
            ThingId::Cluster(man) => self.men_with(now, man),
            other => vec![other],
        }
    }

    fn about(&self, now: &Now<'_>) -> Vec<Fact> {
        self.facts(now)
    }

    fn brief(&self, now: &Now<'_>, thing: ThingId) -> Vec<Fact> {
        self.card(now, thing)
    }
}
