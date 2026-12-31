//! Rows from clients with the mod (`docs/format.md`, "Client message"): held until what they
//! name is known, checked against who owned the man and when the client recorded, then handed on
//! as rows of `core.shot`, `core.hit` and `ace.wound`. What they tell of treatments joins what the
//! server saw ([`crate::treat`]).

use std::collections::{BTreeMap, HashMap};

use crate::batch::{text, time, u32_of};
use crate::sqf::{self, Value as Sqf};
use crate::treat::{Seen, Told, Treated, Treats, What};

/// How long after its arrival a row waits for what it names, in ms of mission time.
const HOLD_MS: i64 = 10_000;
/// How far from a row's time its sender may have owned the man: the owner is polled once a
/// second, so a change is known late.
const OWNER_SLACK_MS: i64 = 2_000;
/// Rows of one machine held at a time; more are dropped, so none can fill the memory.
const MAX_HELD: usize = 5_000;

/// What became of one client's rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    /// Written.
    pub rows: u64,
    /// Refused or never complete.
    pub dropped: u64,
    /// Stamped after their arrival, so cut to it.
    pub clamped: u64,
    /// The largest such cut, in ms.
    pub clamp_max_ms: i64,
}

/// A row ready for its table.
#[derive(Debug, Clone, PartialEq)]
pub struct ClientRow {
    /// The table's name.
    pub table: &'static str,
    /// The sender; none for a treatment that only the server saw.
    pub machine: Option<u32>,
    /// All its columns in order.
    pub values: Vec<Sqf>,
}

/// What a record says beside its time and man.
#[derive(Debug)]
enum Event {
    /// Weapon to elevation, then the impact (null when not seen): ten values.
    Shot(Vec<Sqf>),
    /// The instigator's net id, then both damages.
    Hit(Option<String>, Vec<Sqf>),
    /// Part, type and severity, the shooter's net id, the ammo.
    Wound(Vec<Sqf>, Option<String>, Sqf),
}

/// A treatment as told, its men still net ids.
#[derive(Debug)]
struct Treat {
    start: i64,
    end: i64,
    patient: String,
    medic: String,
    what: What,
    item: Option<String>,
    part: Option<String>,
    done: bool,
}

/// One record of a message.
#[derive(Debug)]
enum Record {
    /// Its time and man, and the rest.
    Row(i64, String, Event),
    Treat(Treat),
}

/// A treatment that waits for its men.
#[derive(Debug)]
struct HeldTreat {
    machine: u32,
    arrived: i64,
    treat: Treat,
}

#[derive(Debug)]
struct Held {
    machine: u32,
    arrived: i64,
    t: i64,
    man: String,
    event: Event,
}

/// When a client recorded: from its `on`, up to the moment the server took over.
#[derive(Debug, Clone, Copy)]
struct Window {
    from: i64,
    until: Option<i64>,
}

/// The clients of one run.
#[derive(Debug, Default)]
pub struct Clients {
    ids: HashMap<String, u32>,
    /// A man's owners: since when (a poll's time), which machine.
    owners: HashMap<u32, Vec<(i64, u32)>>,
    windows: HashMap<u32, Vec<Window>>,
    held: Vec<Held>,
    held_treats: Vec<HeldTreat>,
    treats: Treats,
    stats: BTreeMap<u32, Stats>,
}

impl Clients {
    /// The recorder id behind a `netId`.
    pub fn name(&mut self, net: String, u: u32) {
        self.ids.insert(net, u);
    }

    /// From `t` on `machine` owns man `u`.
    pub fn owner(&mut self, u: u32, t: i64, machine: u32) {
        self.owners.entry(u).or_default().push((t, machine));
    }

    /// `machine` records from `t` on.
    pub fn on(&mut self, machine: u32, t: i64) {
        self.windows.entry(machine).or_default().push(Window {
            from: t,
            until: None,
        });
    }

    /// The server records `machine`'s men again from `t` on.
    pub fn until(&mut self, machine: u32, t: i64) {
        if let Some(w) = self.windows.get_mut(&machine).and_then(|w| w.last_mut()) {
            w.until.get_or_insert(t);
        }
    }

    /// The server saw a treatment.
    pub fn seen(&mut self, seen: Seen) {
        self.treats.seen(seen);
    }

    /// Reads a client's message into held rows; why each part of it that did not read was
    /// skipped.
    pub fn take(&mut self, machine: u32, arrived: i64, message: &str) -> Vec<String> {
        let stats = self.stats.entry(machine).or_default();
        let records = match sqf::parse_lenient(message) {
            Ok(Sqf::Array(records)) => records,
            Ok(_) => return vec![format!("client {machine}: message not an array")],
            Err(e) => return vec![format!("client {machine}: {e}")],
        };
        let mut bad = Vec::new();
        let mut held = self.held.iter().filter(|h| h.machine == machine).count()
            + self
                .held_treats
                .iter()
                .filter(|h| h.machine == machine)
                .count()
            + self.treats.held(machine);
        for r in records {
            match record(r) {
                Ok(_) if held >= MAX_HELD => stats.dropped += 1,
                Ok(record) => {
                    held += 1;
                    let (Record::Row(t, ..) | Record::Treat(Treat { end: t, .. })) = record;
                    if t > arrived {
                        stats.clamped += 1;
                        stats.clamp_max_ms = stats.clamp_max_ms.max(t - arrived);
                    }
                    let t = t.min(arrived);
                    match record {
                        Record::Row(_, man, event) => self.held.push(Held {
                            machine,
                            arrived,
                            t,
                            man,
                            event,
                        }),
                        Record::Treat(treat) => self.held_treats.push(HeldTreat {
                            machine,
                            arrived,
                            treat: Treat { end: t, ..treat },
                        }),
                    }
                }
                Err(why) => {
                    stats.dropped += 1;
                    bad.push(format!("client {machine}: {why}"));
                }
            }
        }
        bad
    }

    /// Counts a row that [`Self::ready`] gave: written, or refused by its table.
    pub fn count(&mut self, machine: u32, written: bool) {
        let stats = self.stats.entry(machine).or_default();
        if written {
            stats.rows += 1;
        } else {
            stats.dropped += 1;
        }
    }

    /// The rows that are complete by mission time `seen`; with `last` nothing is held back.
    pub fn ready(&mut self, seen: i64, last: bool) -> Vec<ClientRow> {
        let mut out = Vec::new();
        for h in std::mem::take(&mut self.held) {
            let due = last || seen >= h.arrived + HOLD_MS;
            let man = self.man(&h);
            let by = match &h.event {
                Event::Shot(_) | Event::Hit(None, _) | Event::Wound(_, None, _) => Some(None),
                Event::Hit(Some(net), _) | Event::Wound(_, Some(net), _) => {
                    self.ids.get(net).map(|u| Some(*u))
                }
            };
            match (man, by) {
                (Some(man), Some(by)) => out.push(row(h, man, by)),
                (Some(man), None) if due => out.push(row(h, man, None)),
                _ if due => self.stats.entry(h.machine).or_default().dropped += 1,
                _ => self.held.push(h),
            }
        }
        self.settle_treats(seen, last);
        let decided = self.treats.ready(seen, last);
        out.extend(decided.rows.into_iter().map(treated));
        for machine in decided.dropped {
            self.stats.entry(machine).or_default().dropped += 1;
        }
        out
    }

    /// Hands on the treatments whose men are known by now.
    fn settle_treats(&mut self, seen: i64, last: bool) {
        for h in std::mem::take(&mut self.held_treats) {
            if let Some(told) = self.told(&h) {
                self.treats.told(told);
            } else if last || seen >= h.arrived + HOLD_MS {
                self.stats.entry(h.machine).or_default().dropped += 1;
            } else {
                self.held_treats.push(h);
            }
        }
    }

    /// What became of each client's rows so far.
    #[must_use]
    pub const fn stats(&self) -> &BTreeMap<u32, Stats> {
        &self.stats
    }

    /// The row's man, once he is known, his owner round its time was the sender and the sender
    /// recorded then.
    fn man(&self, h: &Held) -> Option<u32> {
        let u = *self.ids.get(&h.man)?;
        let owners = self.owners.get(&u)?;
        let owned = owners.iter().enumerate().any(|(i, (from, machine))| {
            let to = owners.get(i + 1).map_or(i64::MAX, |next| next.0);
            *machine == h.machine && *from <= h.t + OWNER_SLACK_MS && to >= h.t - OWNER_SLACK_MS
        });
        (owned && self.recorded(h.machine, h.t)).then_some(u)
    }

    /// Whether a machine recorded at a time.
    fn recorded(&self, machine: u32, t: i64) -> bool {
        self.windows.get(&machine).is_some_and(|windows| {
            windows
                .iter()
                .any(|w| w.from <= t && w.until.is_none_or(|until| t < until))
        })
    }

    /// The treatment, once both men are known and if the sender recorded then. He need not own the
    /// medic: a person may control another machine's man.
    fn told(&self, h: &HeldTreat) -> Option<Told> {
        let treat = &h.treat;
        let unit = *self.ids.get(&treat.patient)?;
        let medic = *self.ids.get(&treat.medic)?;
        self.recorded(h.machine, treat.end).then(|| Told {
            machine: h.machine,
            arrived: h.arrived,
            start: treat.start.min(treat.end),
            end: treat.end,
            unit,
            medic,
            what: treat.what,
            item: treat.item.clone(),
            part: treat.part.clone(),
            done: treat.done,
        })
    }
}

/// A `netId`; none for nobody (`""`, `0:0`, nil).
fn net(v: &Sqf) -> Result<Option<String>, String> {
    if matches!(v, Sqf::Null) {
        return Ok(None);
    }
    let s = text(v)?;
    Ok((!s.is_empty() && s != "0:0").then(|| s.to_owned()))
}

/// A text; none for nil and `""`.
fn some_text(v: &Sqf) -> Result<Option<String>, String> {
    if matches!(v, Sqf::Null) {
        return Ok(None);
    }
    let s = text(v)?;
    Ok((!s.is_empty()).then(|| s.to_owned()))
}

/// A kind of treatment by its name.
fn what(v: &Sqf) -> Result<What, String> {
    let name = text(v)?;
    What::parse(name).ok_or_else(|| format!("no treatment {name:?}"))
}

/// What the server saw: `[t, unit, medic or nil, what, item or nil, part or nil]`, the last ones
/// may be missing.
pub(crate) fn seen(items: &[Sqf]) -> Result<Seen, String> {
    let ([t, unit, medic, kind], rest) = items
        .split_first_chunk::<4>()
        .ok_or("not [t, unit, medic, what, ...]")?;
    if rest.len() > 2 {
        return Err(format!("{} values", items.len()));
    }
    let medic = match medic {
        Sqf::Null => None,
        medic => Some(u32_of(medic)?).filter(|u| *u != 0),
    };
    Ok(Seen {
        t: time(t)?,
        unit: u32_of(unit)?,
        medic,
        what: what(kind)?,
        item: some_text(rest.first().unwrap_or(&Sqf::Null))?,
        part: some_text(rest.get(1).unwrap_or(&Sqf::Null))?,
    })
}

/// `[start, end, patient's netId, medic's netId, what, item, part, done]`.
fn treat(items: &[Sqf]) -> Result<Treat, String> {
    let [start, end, patient, medic, kind, item, part, Sqf::Bool(done)] = items else {
        return Err("treat not [start, end, patient, medic, what, item, part, done]".into());
    };
    Ok(Treat {
        start: time(start)?,
        end: time(end)?,
        patient: net(patient)?.ok_or("treatment of nobody")?,
        medic: net(medic)?.ok_or("treatment by nobody")?,
        what: what(kind)?,
        item: some_text(item)?,
        part: some_text(part)?,
        done: *done,
    })
}

/// `[kind, t, netId, ...]`, or a treatment.
fn record(v: Sqf) -> Result<Record, String> {
    let Sqf::Array(items) = v else {
        return Err("record not an array".into());
    };
    if let [Sqf::String(kind), rest @ ..] = items.as_slice() {
        if kind == "treat" {
            return treat(rest).map(Record::Treat);
        }
    }
    let mut items = items.into_iter();
    let (Some(kind), Some(t), Some(man)) = (items.next(), items.next(), items.next()) else {
        return Err("record not [kind, t, netId, ...]".into());
    };
    let kind = text(&kind)?;
    let t = time(&t)?;
    let man = net(&man)?.ok_or("record of nobody")?;
    let mut rest: Vec<Sqf> = items.collect();
    let event = match (kind, rest.len()) {
        ("shot", 7 | 10) => {
            rest.resize(10, Sqf::Null);
            Event::Shot(rest)
        }
        ("hit", 3) => {
            let by = net(&rest.remove(0))?;
            Event::Hit(by, rest)
        }
        ("wound", 3 | 5) => {
            rest.resize(5, Sqf::Null);
            let ammo = rest.remove(4);
            let by = net(&rest.remove(3))?;
            Event::Wound(rest, by, ammo)
        }
        (_, n) => return Err(format!("record {kind:?} with {n} values")),
    };
    Ok(Record::Row(t, man, event))
}

fn row(h: Held, man: u32, by: Option<u32>) -> ClientRow {
    let id = |u: u32| Sqf::Number(f64::from(u));
    let mut values = vec![Sqf::String(h.t.to_string()), id(man)];
    let table = match h.event {
        Event::Shot(rest) => {
            values.extend(rest);
            "core.shot"
        }
        Event::Hit(_, damages) => {
            values.push(id(by.unwrap_or(0)));
            values.extend(damages);
            "core.hit"
        }
        Event::Wound(wound, _, ammo) => {
            values.extend(wound);
            values.push(by.map_or(Sqf::Null, id));
            values.push(ammo);
            "ace.wound"
        }
    };
    values.push(id(h.machine));
    values.push(Sqf::String(h.arrived.to_string()));
    ClientRow {
        table,
        machine: Some(h.machine),
        values,
    }
}

/// The row of `ace.treat`.
fn treated(t: Treated) -> ClientRow {
    let id = |u: u32| Sqf::Number(f64::from(u));
    let text = |s: Option<String>| s.map_or(Sqf::Null, Sqf::String);
    ClientRow {
        table: "ace.treat",
        machine: t.from.map(|(machine, _)| machine),
        values: vec![
            Sqf::String(t.t.to_string()),
            id(t.unit),
            t.medic.map_or(Sqf::Null, id),
            Sqf::String(t.what.as_str().to_owned()),
            text(t.item),
            text(t.part),
            Sqf::Bool(t.done),
            t.from.map_or(Sqf::Null, |(machine, _)| id(machine)),
            t.from
                .map_or(Sqf::Null, |(_, arrived)| Sqf::String(arrived.to_string())),
        ],
    }
}
