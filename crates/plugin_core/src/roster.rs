//! Who is who, and when: groups, sides, players, the living.

use std::collections::BTreeMap;

use hotwash_plugin_api::arrow_array::types::{Int64Type, UInt32Type};
use hotwash_plugin_api::{Side, TableError, Tables};

/// A man as he was first seen.
#[derive(Debug)]
pub(crate) struct Man {
    pub(crate) name: String,
    pub(crate) role: String,
    group: u32,
    side: Side,
    is_player: bool,
}

/// A vehicle as it was first seen.
#[derive(Debug)]
pub(crate) struct Vehicle {
    pub(crate) class: String,
    pub(crate) side: Side,
}

/// A group.
#[derive(Debug)]
pub(crate) struct Group {
    pub(crate) callsign: String,
    pub(crate) side: Side,
}

/// Values and since when they hold, in ms, in the order of time.
pub(crate) type Since<T> = Vec<(i64, T)>;

/// The value that holds at a time.
pub(crate) fn at<T>(all: &[(i64, T)], t: i64) -> Option<&T> {
    let next = all.partition_point(|(since, _)| *since <= t);
    Some(&all.get(next.checked_sub(1)?)?.1)
}

/// Everyone and everything with a number in the run.
#[derive(Debug, Default)]
pub(crate) struct Roster {
    men: BTreeMap<u32, Man>,
    vehicles: BTreeMap<u32, Vehicle>,
    groups: BTreeMap<u32, Group>,
    /// The groups a man joined.
    joined: BTreeMap<u32, Since<u32>>,
    /// The player in a man; none after he left.
    players: BTreeMap<u32, Since<Option<String>>>,
    /// The first kill of a man or vehicle.
    killed: BTreeMap<u32, i64>,
}

impl Roster {
    /// From the tables loaded whole.
    pub(crate) fn of(whole: &Tables) -> Result<Self, TableError> {
        let mut roster = Self::default();
        roster.read_seen(whole)?;
        roster.read_joined(whole)?;
        roster.read_players(whole)?;
        for batch in whole.table("core.kill")?.batches() {
            let t = batch.numbers::<Int64Type>("t")?;
            let victim = batch.numbers::<UInt32Type>("u")?;
            for i in 0..batch.rows() {
                let first = roster.killed.entry(victim.value(i)).or_insert(i64::MAX);
                *first = t.value(i).min(*first);
            }
        }
        Ok(roster)
    }

    fn read_seen(&mut self, whole: &Tables) -> Result<(), TableError> {
        for batch in whole.table("core.unit")?.batches() {
            let id = batch.numbers::<UInt32Type>("u")?;
            let group = batch.numbers::<UInt32Type>("g")?;
            let (side, role) = (batch.texts("side")?, batch.texts("role")?);
            let (name, player) = (batch.texts("name")?, batch.flags("player")?);
            self.men.extend((0..batch.rows()).map(|i| {
                let man = Man {
                    name: name.value(i).to_owned(),
                    role: role.value(i).to_owned(),
                    group: group.value(i),
                    side: Side::of(side.value(i)),
                    is_player: player.value(i),
                };
                (id.value(i), man)
            }));
        }
        for batch in whole.table("core.vehicle")?.batches() {
            let id = batch.numbers::<UInt32Type>("veh")?;
            let (class, side) = (batch.texts("class")?, batch.texts("side")?);
            self.vehicles.extend((0..batch.rows()).map(|i| {
                let vehicle = Vehicle {
                    class: class.value(i).to_owned(),
                    side: Side::of(side.value(i)),
                };
                (id.value(i), vehicle)
            }));
        }
        for batch in whole.table("core.group")?.batches() {
            let id = batch.numbers::<UInt32Type>("g")?;
            let (callsign, side) = (batch.texts("callsign")?, batch.texts("side")?);
            self.groups.extend((0..batch.rows()).map(|i| {
                let group = Group {
                    callsign: callsign.value(i).to_owned(),
                    side: Side::of(side.value(i)),
                };
                (id.value(i), group)
            }));
        }
        Ok(())
    }

    /// Only joining a group counts: the recorder has a man leave his group when he dies, and he
    /// keeps his side.
    fn read_joined(&mut self, whole: &Tables) -> Result<(), TableError> {
        for batch in whole.table("core.member")?.batches() {
            let t = batch.numbers::<Int64Type>("t")?;
            let man = batch.numbers::<UInt32Type>("unit")?;
            let group = batch.numbers::<UInt32Type>("group")?;
            let what = batch.texts("op")?;
            for i in (0..batch.rows()).filter(|i| what.value(*i) == "join") {
                let all = self.joined.entry(man.value(i)).or_default();
                all.push((t.value(i), group.value(i)));
            }
        }
        for all in self.joined.values_mut() {
            all.sort_by_key(|(t, _)| *t);
        }
        Ok(())
    }

    /// A player leaves only the man he is in: when one takes over from another in one look of the
    /// recorder, the order of their rows says nothing.
    fn read_players(&mut self, whole: &Tables) -> Result<(), TableError> {
        let mut rows = Vec::new();
        for batch in whole.table("core.player")?.batches() {
            let t = batch.numbers::<Int64Type>("t")?;
            let man = batch.numbers::<UInt32Type>("unit")?;
            let (name, what) = (batch.texts("name")?, batch.texts("op")?);
            rows.extend((0..batch.rows()).map(|i| {
                let took = what.value(i) == "take";
                (t.value(i), man.value(i), name.value(i), took)
            }));
        }
        rows.sort_by_key(|(t, ..)| *t);
        for (t, man, name, took) in rows {
            let all = self.players.entry(man).or_default();
            let now = all.last().and_then(|(_, player)| player.as_deref());
            if took {
                all.push((t, Some(name.to_owned())));
            } else if now.is_none_or(|now| now == name) {
                all.push((t, None));
            }
        }
        Ok(())
    }

    pub(crate) fn man(&self, id: u32) -> Option<&Man> {
        self.men.get(&id)
    }

    pub(crate) fn vehicle(&self, id: u32) -> Option<&Vehicle> {
        self.vehicles.get(&id)
    }

    pub(crate) fn group(&self, id: u32) -> Option<&Group> {
        self.groups.get(&id)
    }

    /// The groups that ever had a man.
    pub(crate) fn used_groups(&self) -> BTreeMap<u32, &Group> {
        let first = self.men.values().map(|man| man.group);
        let later = self.joined.values().flatten().map(|(_, group)| *group);
        let known = |id: u32| Some((id, self.groups.get(&id)?));
        first.chain(later).filter_map(known).collect()
    }

    /// The group a man is in, or was last in.
    pub(crate) fn group_at(&self, man: u32, t: i64) -> Option<u32> {
        let joined = self.joined.get(&man).and_then(|all| at(all, t)).copied();
        let group = joined.or_else(|| Some(self.men.get(&man)?.group))?;
        self.groups.contains_key(&group).then_some(group)
    }

    /// A man's side is that of his group. `core.side` says civilian for a captive, which ACE
    /// makes of everyone who is unconscious.
    pub(crate) fn side_at(&self, man: u32, t: i64) -> Side {
        self.side_in(man, self.group_at(man, t))
    }

    /// A man's side in the group he is in.
    pub(crate) fn side_in(&self, man: u32, group: Option<u32>) -> Side {
        if let Some(group) = group.and_then(|group| self.group(group)) {
            return group.side;
        }
        self.man(man).map_or(Side::Unknown, |man| man.side)
    }

    /// The name of the player in a man.
    pub(crate) fn player_name(&self, man: u32, t: i64) -> Option<&str> {
        if let Some(player) = self.players.get(&man).and_then(|all| at(all, t)) {
            return player.as_deref();
        }
        let man = self.men.get(&man)?;
        man.is_player.then_some(&*man.name)
    }

    /// The name to call a man by.
    pub(crate) fn name(&self, man: u32, t: i64) -> Option<&str> {
        let own = || Some(&*self.men.get(&man)?.name);
        self.player_name(man, t).or_else(own)
    }

    /// What to call a man or vehicle.
    pub(crate) fn call(&self, id: u32, t: i64) -> Option<&str> {
        let class = || Some(&*self.vehicle(id)?.class);
        self.name(id, t).or_else(class)
    }

    /// Whether a man or vehicle was not killed yet.
    pub(crate) fn is_alive(&self, id: u32, t: i64) -> bool {
        self.killed_at(id).is_none_or(|killed| t < killed)
    }

    /// Who was killed or destroyed after one time and up to another, and when.
    pub(crate) fn killed_between(
        &self,
        from: i64,
        to: i64,
    ) -> impl Iterator<Item = (u32, i64)> + '_ {
        let killed = self.killed.iter().map(|(id, at)| (*id, *at));
        killed.filter(move |(_, at)| from < *at && *at <= to)
    }

    /// When a man was killed or a vehicle destroyed.
    pub(crate) fn killed_at(&self, id: u32) -> Option<i64> {
        self.killed.get(&id).copied()
    }
}
