//! Who is who.

use std::collections::BTreeMap;

use arrow_array::types::{Int64Type, UInt32Type};
use hotwash_view_core::MissionTime;

use crate::{Load, Need, Read, TableError, Tables};

/// Who is who: a man's name at a time, and the player in him.
#[derive(Debug, Clone, Default)]
pub struct Men {
    men: BTreeMap<u32, Man>,
    /// The player in a man and since when, in ms; none after he left.
    players: BTreeMap<u32, Vec<(i64, Option<String>)>>,
}

/// A man as he was first seen.
#[derive(Debug, Clone)]
struct Man {
    name: String,
    is_player: bool,
}

const fn whole(table: &'static str) -> Read {
    Read {
        table,
        major: 1,
        min_minor: 0,
        need: Need::Must,
        load: Load::Whole,
    }
}

impl Men {
    /// The tables it is made of. A plugin that uses it lists them in its reads.
    pub const READS: [Read; 2] = [whole("core.unit"), whole("core.player")];

    /// From the tables loaded whole.
    ///
    /// # Errors
    /// [`TableError`] for a table or column that is not as expected.
    pub fn of(whole: &Tables) -> Result<Self, TableError> {
        let mut men = Self::default();
        for batch in whole.table("core.unit")?.batches() {
            let id = batch.numbers::<UInt32Type>("u")?;
            let (name, player) = (batch.texts("name")?, batch.flags("player")?);
            men.men.extend((0..batch.rows()).map(|i| {
                let man = Man {
                    name: name.value(i).to_owned(),
                    is_player: player.value(i),
                };
                (id.value(i), man)
            }));
        }
        men.read_players(whole)?;
        Ok(men)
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

    /// The name of the player in him, or his own. None if the run does not have him.
    #[must_use]
    pub fn name(&self, man: u32, t: MissionTime) -> Option<&str> {
        let own = || Some(&*self.men.get(&man)?.name);
        self.player(man, t).or_else(own)
    }

    /// The name of the player in him. None if there is none.
    #[must_use]
    pub fn player(&self, man: u32, t: MissionTime) -> Option<&str> {
        let known = self.players.get(&man).and_then(|all| {
            let next = all.partition_point(|(since, _)| *since <= t.ms());
            all.get(next.checked_sub(1)?)
        });
        if let Some((_, player)) = known {
            return player.as_deref();
        }
        let man = self.men.get(&man)?;
        man.is_player.then_some(&*man.name)
    }
}
