//! Rows from clients with the mod (`docs/format.md`, "Client message"): held until what they
//! name is known, checked against who owned the man and when the client recorded, then handed on
//! as rows of `core.shot`, `core.hit` and `ace.wound`.

use std::collections::{BTreeMap, HashMap};

use crate::batch::{text, time};
use crate::sqf::{self, Value as Sqf};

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
    /// The sender.
    pub machine: u32,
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
        let mut held = self.held.iter().filter(|h| h.machine == machine).count();
        for r in records {
            match record(r) {
                Ok(_) if held >= MAX_HELD => stats.dropped += 1,
                Ok((t, man, event)) => {
                    held += 1;
                    if t > arrived {
                        stats.clamped += 1;
                        stats.clamp_max_ms = stats.clamp_max_ms.max(t - arrived);
                    }
                    self.held.push(Held {
                        machine,
                        arrived,
                        t: t.min(arrived),
                        man,
                        event,
                    });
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
        out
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
        let recorded = self
            .windows
            .get(&h.machine)?
            .iter()
            .any(|w| w.from <= h.t && w.until.is_none_or(|until| h.t < until));
        (owned && recorded).then_some(u)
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

/// `[kind, t, netId, ...]`: its time, its man and the rest.
fn record(v: Sqf) -> Result<(i64, String, Event), String> {
    let Sqf::Array(items) = v else {
        return Err("record not an array".into());
    };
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
    Ok((t, man, event))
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
        machine: h.machine,
        values,
    }
}
