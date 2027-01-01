//! What happened to a man, line by line.

use std::collections::BTreeMap;

use hotwash_plugin_api::view_core::MissionTime;
use hotwash_plugin_api::{Men, TableError, Tables};

use crate::patients::Patients;
use crate::rows::{self, Death, Treat, Wound};
use crate::words;

/// The most lines a story has.
const LINES: usize = 20;
/// Wounds of one shooter in one part are one line for so long, in ms.
const WOUNDS_MS: i64 = 1000;
/// Bandages and stitches of one medic at one part are one line if each comes so soon after the last.
const BANDAGES_MS: i64 = 10_000;
/// The same for rounds of CPR, each of which takes a while.
const CPR_MS: i64 = 30_000;
/// The recorder sees the wound that killed a man or knocked him out up to so long after that.
const LATE_MS: i64 = 1000;

/// Something that happened to a man.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// When it happened or began.
    pub t: MissionTime,
    /// What, for people.
    pub text: String,
    /// Who did it, and with what. None if that is not known.
    pub by: Option<String>,
}

/// What happened to each man of a run.
#[derive(Debug, Clone)]
pub struct Story {
    men: Men,
    patients: Patients,
    /// By man, in the order of time.
    all: BTreeMap<u32, Vec<(i64, What)>>,
    has_treatment: bool,
}

#[derive(Debug, Clone)]
enum What {
    Wound(Wound),
    Out,
    Awake,
    Treat(Treat),
    Dead(Death),
}

/// Events that are told in one line.
struct Group<'a> {
    first: i64,
    last: i64,
    of: Vec<&'a What>,
}

impl Story {
    /// From the tables loaded whole.
    ///
    /// # Errors
    /// [`TableError`] for a table or column that is not as expected.
    pub fn of(whole: &Tables) -> Result<Self, TableError> {
        let deaths = rows::deaths(whole)?;
        let patients = Patients::of(whole)?;
        let mut all: BTreeMap<u32, Vec<(i64, What)>> = BTreeMap::new();
        let mut add = |man: u32, t: i64, what: What| all.entry(man).or_default().push((t, what));
        for (t, man, wound) in rows::wounds(whole)? {
            let death = deaths.get(&man).map_or(i64::MAX, |death| death.t);
            if t <= death.saturating_add(LATE_MS) {
                let t = t.min(death);
                let out = patients.out.since(man, t);
                let out = out.filter(|out| t - out <= LATE_MS);
                add(man, out.unwrap_or(t), What::Wound(wound));
            }
        }
        let treats = rows::treats(whole)?;
        let has_treatment = treats.is_some();
        for (t, man, treat) in treats.into_iter().flatten() {
            if deaths.get(&man).is_none_or(|death| t < death.t) {
                add(man, t, What::Treat(treat));
            }
        }
        for (man, times) in patients.out.all() {
            for (from, until) in times {
                add(man, *from, What::Out);
                let death = deaths.get(&man).map(|death| death.t);
                if let Some(until) = until.filter(|until| Some(*until) != death) {
                    add(man, until, What::Awake);
                }
            }
        }
        // The last, so that they stand behind what happened at the same time.
        for (man, death) in deaths {
            add(man, death.t, What::Dead(death));
        }
        for all in all.values_mut() {
            all.sort_by_key(|(t, _)| *t);
        }
        Ok(Self {
            men: Men::of(whole)?,
            patients,
            all,
            has_treatment,
        })
    }

    /// Whether the run has treatments: one of a recorder before version 1.1 of the plugin has not.
    #[must_use]
    pub fn has_treatment(&self) -> bool {
        self.has_treatment
    }

    /// How a man is at a time, in a line. Of a run without his state only whether he is awake.
    #[must_use]
    pub fn now(&self, man: u32, t: MissionTime) -> String {
        self.patients.now(man, t.ms())
    }

    /// Blood, pulse and the like, and how long ago they were measured. None if that is too long ago.
    #[must_use]
    pub fn vitals(&self, man: u32, t: MissionTime) -> Option<String> {
        self.patients.vitals(man, t.ms())
    }

    /// The last 20 things that happened to a man up to a time, the oldest first.
    #[must_use]
    pub fn lines(&self, man: u32, t: MissionTime) -> Vec<Line> {
        let all = self.all.get(&man).map_or(&[][..], |all| all);
        let before = all.partition_point(|(at, _)| *at <= t.ms());
        // Put together now and not before: a line does not know what is still to come.
        let mut groups: Vec<Group> = Vec::new();
        for (t, what) in &all[..before] {
            let mut open = groups.iter_mut().rev();
            if let Some(group) = open.find(|group| group.takes(*t, what)) {
                group.last = *t;
                group.of.push(what);
            } else {
                groups.push(Group {
                    first: *t,
                    last: *t,
                    of: vec![what],
                });
            }
        }
        let last = groups.len().saturating_sub(LINES);
        let line = |group: &Group| self.line(man, group);
        groups[last..].iter().filter_map(line).collect()
    }

    fn line(&self, man: u32, group: &Group) -> Option<Line> {
        let t = MissionTime::try_from(group.first).ok()?;
        let who = |by: Option<u32>| match by? {
            by if by == man => Some("self".to_owned()),
            by => self.men.name(by, t).map(str::to_owned),
        };
        let count = group.of.len();
        let (text, by) = match group.of.first()? {
            What::Wound(first) => {
                let wounds = group.of.iter().filter_map(|what| match what {
                    What::Wound(wound) => Some(wound),
                    _ => None,
                });
                let ammo = wounds.clone().find_map(|wound| wound.ammo.as_deref());
                let worst = wounds.max_by_key(|wound| words::rank(&wound.severity))?;
                let worst = words::wound(&worst.severity, &worst.kind);
                let part = words::part(&first.part);
                let text = if count == 1 {
                    format!("{part}, {worst}")
                } else {
                    format!("{part}, {count} wounds, worst: {worst}")
                };
                let accident = ammo.and_then(words::accident);
                let with = accident.or_else(|| ammo.and_then(words::calibre));
                // Of an accident that nobody caused ACE says that he did it himself.
                let is_nobodys = accident.is_some() && first.shooter == Some(man);
                let shooter = first.shooter.filter(|_| !is_nobodys);
                let with = with.map(str::to_owned);
                let by: Vec<String> = who(shooter).into_iter().chain(with).collect();
                (text, (!by.is_empty()).then(|| by.join(", ")))
            }
            What::Out => ("unconscious".to_owned(), None),
            What::Awake => ("awake".to_owned(), None),
            What::Treat(treat) => (treated(treat, count), who(treat.medic)),
            What::Dead(death) => {
                let cause = death.cause.as_deref().and_then(words::cause);
                let text =
                    cause.map_or_else(|| "dead".to_owned(), |cause| format!("dead: {cause}"));
                // A script that kills a man says that he did it himself.
                (text, who(death.by.filter(|by| *by != man)))
            }
        };
        Some(Line { t, text, by })
    }
}

impl Group<'_> {
    /// Whether something that happens now belongs to it.
    fn takes(&self, t: i64, what: &What) -> bool {
        match (self.of.first(), what) {
            (Some(What::Wound(first)), What::Wound(wound)) => {
                let is_same = (&first.part, first.shooter) == (&wound.part, wound.shooter);
                is_same && t - self.first <= WOUNDS_MS
            }
            (Some(What::Treat(first)), What::Treat(treat)) => {
                let most = match &*treat.what {
                    "bandage" | "stitch" => BANDAGES_MS,
                    "cpr" => CPR_MS,
                    _ => return false,
                };
                let of = |treat: &Treat| (treat.what.clone(), treat.medic, treat.part.clone());
                let are_done = first.is_done && treat.is_done;
                are_done && of(first) == of(treat) && t - self.last <= most
            }
            _ => false,
        }
    }
}

/// What was done, how often and where. A part says something only of what is put on it.
fn treated(treat: &Treat, count: usize) -> String {
    let mut text = words::treatment(&treat.what, treat.item.as_deref());
    if !treat.is_done {
        text.push_str(" broken off");
    }
    if count > 1 {
        text = format!("{text} ×{count}");
    }
    let is_put_on = !matches!(&*treat.what, "medicine" | "iv" | "cpr" | "full_heal");
    if let Some(part) = treat.part.as_deref().filter(|_| is_put_on) {
        text = format!("{text}, {}", words::part(part));
    }
    text
}
