//! The writer thread around [`RunWriter`] (design 6.6, 7.1): the game thread only queues a batch (`try_send`, never waits; a
//! full queue drops the batch and counts it); one thread per run owns the writer, reads the
//! batches into rows (the men's states through [`Capture`]), calls `tick` every second of
//! mission time it has seen and at least once a second of wall time, and `finish` on `stop`.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use hotwash_format::{core_tables, TableDef};
use hotwash_writer::{EndReason, Row, RunMeta, RunWriter, TableId, WriterOpts};

use crate::batch::{self, Record};
use crate::capture::{Capture, Rule};
use crate::client::{self, Clients, Stats};
use crate::sqf::Value as Sqf;

/// Batches, clients' messages and registrations the queue holds: about four minutes of a server
/// and 60 clients, each sending once a second.
pub const QUEUE: usize = 16_384;
/// Places of the queue that clients' messages never take: a batch says who owns whom.
const BATCH_ROOM: usize = 256;
/// Bytes of clients' messages the queue holds.
const CLIENT_BYTES: usize = 64 * 1024 * 1024;
/// Wall time between ticks when no mission second passes.
const WALL_TICK: Duration = Duration::from_secs(1);
/// Problems printed to the server's output per run; the rest only counted.
const ERRORS_SHOWN: u64 = 10;

/// What became of a batch handed to [`Recorder::push`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Push {
    /// On the queue.
    Queued,
    /// The queue was full: dropped and counted.
    Full,
    /// The writer thread has stopped.
    Closed,
}

enum Msg {
    Batch(String),
    /// A client's message: its machine, the mission time it arrived, its text.
    Client(u32, i64, String),
    Register(TableDef, Sender<Result<u32, String>>),
    Stop(EndReason, Sender<Result<PathBuf, String>>),
}

/// Shared between the queue's ends.
#[derive(Debug, Default)]
struct Counts {
    batches: AtomicU64,
    rows: AtomicU64,
    dropped: AtomicU64,
    queued: AtomicU64,
    bad: AtomicU64,
    /// Of clients' messages in the queue.
    client_bytes: AtomicUsize,
    clients: Mutex<BTreeMap<u32, Stats>>,
}

/// What a run is started with.
#[derive(Debug, Clone)]
pub struct Start<'a> {
    /// The runs folder.
    pub runs: &'a Path,
    /// The run id (folder name).
    pub run_id: &'a str,
    /// The run record.
    pub meta: RunMeta,
    /// The movement rule.
    pub rule: Rule,
    /// Part span and late window.
    pub opts: WriterOpts,
    /// Mission time at the start, ms.
    pub t0: i64,
}

/// One open run: the queue's sending end and the writer thread.
#[derive(Debug)]
pub struct Recorder {
    run_id: String,
    dir: PathBuf,
    t0: i64,
    tx: SyncSender<Msg>,
    counts: Arc<Counts>,
    thread: JoinHandle<()>,
}

impl Recorder {
    /// Creates the run folder, registers every core table and starts the writer thread.
    ///
    /// # Errors
    /// The writer's (the folder exists or cannot be written), or the thread not starting.
    pub fn start(s: &Start<'_>) -> Result<Self, String> {
        let mut w =
            RunWriter::create(s.runs, s.run_id, &s.meta, s.opts).map_err(|e| e.to_string())?;
        let mut core = HashMap::new();
        for def in core_tables() {
            let id = w.register(def.clone()).map_err(|e| e.to_string())?;
            core.insert(def.name.clone(), (id, def));
        }
        let s_id = core.get("core.s").map(|(id, _)| *id).ok_or("no core.s")?;
        let dir = w.dir().to_path_buf();
        let (tx, rx) = mpsc::sync_channel(QUEUE);
        let counts = Arc::new(Counts::default());
        let writer = Writer {
            w,
            capture: Capture::new(&s.rule),
            clients: Clients::default(),
            core,
            plugins: Vec::new(),
            s_id,
            seen: s.t0,
            ticked_s: s.t0.div_euclid(1000),
            ticked_at: Instant::now(),
            counts: Arc::clone(&counts),
            run_id: s.run_id.to_owned(),
        };
        let thread = std::thread::Builder::new()
            .name(format!("hotwash-{}", s.run_id))
            .spawn(move || writer.run(&rx))
            .map_err(|e| format!("writer thread: {e}"))?;
        Ok(Self {
            run_id: s.run_id.to_owned(),
            dir,
            t0: s.t0,
            tx,
            counts,
            thread,
        })
    }

    /// The run id.
    #[must_use]
    pub fn run_id(&self) -> &str {
        &self.run_id
    }

    /// The run folder.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Mission time at the start, ms.
    #[must_use]
    pub const fn t0(&self) -> i64 {
        self.t0
    }

    /// Queues one batch (SQF text); never waits.
    #[must_use]
    pub fn push(&self, batch: String) -> Push {
        self.queue(Msg::Batch(batch))
    }

    /// Queues a client's message, in order with the batches; never waits.
    #[must_use]
    pub fn client(&self, machine: u32, arrived: i64, message: String) -> Push {
        let bytes = message.len();
        let waiting = self.counts.client_bytes.load(Ordering::Relaxed);
        if self.counts.queued.load(Ordering::Relaxed) >= (QUEUE - BATCH_ROOM) as u64
            || waiting + bytes > CLIENT_BYTES
        {
            self.counts.dropped.fetch_add(1, Ordering::Relaxed);
            return Push::Full;
        }
        self.counts.client_bytes.fetch_add(bytes, Ordering::Relaxed);
        let out = self.queue(Msg::Client(machine, arrived, message));
        if !matches!(out, Push::Queued) {
            self.counts.client_bytes.fetch_sub(bytes, Ordering::Relaxed);
        }
        out
    }

    fn queue(&self, msg: Msg) -> Push {
        // Counted before the send so the writer's decrement never runs first.
        self.counts.queued.fetch_add(1, Ordering::Relaxed);
        let out = match self.tx.try_send(msg) {
            Ok(()) => return Push::Queued,
            Err(TrySendError::Full(_)) => {
                self.counts.dropped.fetch_add(1, Ordering::Relaxed);
                Push::Full
            }
            Err(TrySendError::Disconnected(_)) => Push::Closed,
        };
        self.counts.queued.fetch_sub(1, Ordering::Relaxed);
        out
    }

    /// Registers a plugin table after what is queued: its id for the batches' records.
    ///
    /// # Errors
    /// A `core.*` or badly named table, one that has rows already, or the thread gone.
    pub fn register(&self, def: TableDef) -> Result<u32, String> {
        let (reply, rx) = mpsc::channel();
        self.tx
            .send(Msg::Register(def, reply))
            .map_err(|_| "the writer thread stopped".to_owned())?;
        rx.recv()
            .map_err(|_| "the writer thread stopped".to_owned())?
    }

    /// The run's counts as JSON.
    #[must_use]
    pub fn status(&self) -> serde_json::Value {
        let c = &self.counts;
        let clients: serde_json::Map<String, serde_json::Value> = c
            .clients
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(machine, s)| {
                let s = serde_json::json!({
                    "rows": s.rows,
                    "dropped": s.dropped,
                    "clamped": s.clamped,
                    "clamp_max_ms": s.clamp_max_ms,
                });
                (machine.to_string(), s)
            })
            .collect();
        serde_json::json!({
            "recording": true,
            "run": self.run_id,
            "dir": self.dir.display().to_string(),
            "t0": self.t0,
            "batches": c.batches.load(Ordering::Acquire),
            "rows": c.rows.load(Ordering::Relaxed),
            "dropped": c.dropped.load(Ordering::Relaxed),
            "queued": c.queued.load(Ordering::Relaxed),
            "bad": c.bad.load(Ordering::Relaxed),
            "clients": clients,
        })
    }

    /// Ends the run after what is queued and waits for `finish`: the merged run's folder.
    ///
    /// # Errors
    /// `finish`'s error, or the thread gone.
    pub fn stop(self, reason: EndReason) -> Result<PathBuf, String> {
        let (reply, rx) = mpsc::channel();
        // The one send that waits: the stop must not be dropped.
        let sent = self.tx.send(Msg::Stop(reason, reply));
        drop(self.tx);
        let out = rx.recv();
        let joined = self.thread.join();
        if joined.is_err() {
            return Err("the writer thread panicked".into());
        }
        sent.map_err(|_| "the writer thread stopped".to_owned())?;
        out.map_err(|_| "the writer thread stopped".to_owned())?
    }
}

/// The thread's side.
struct Writer {
    w: RunWriter,
    capture: Capture,
    clients: Clients,
    /// The core tables by name.
    core: HashMap<String, (TableId, TableDef)>,
    /// Plugin tables; the id SQF uses is the index plus one.
    plugins: Vec<(TableId, TableDef)>,
    s_id: TableId,
    /// The latest batch `t`.
    seen: i64,
    /// The mission second of the last tick.
    ticked_s: i64,
    ticked_at: Instant,
    counts: Arc<Counts>,
    run_id: String,
}

impl Writer {
    fn run(mut self, rx: &Receiver<Msg>) {
        loop {
            let wait = WALL_TICK.saturating_sub(self.ticked_at.elapsed());
            match rx.recv_timeout(wait) {
                Ok(Msg::Batch(text)) => {
                    self.counts.queued.fetch_sub(1, Ordering::Relaxed);
                    self.batch(&text);
                    self.client_rows(false);
                    // After its rows: who reads this count sees what the batch did.
                    self.counts.batches.fetch_add(1, Ordering::Release);
                }
                Ok(Msg::Client(machine, arrived, text)) => {
                    self.counts.queued.fetch_sub(1, Ordering::Relaxed);
                    self.counts
                        .client_bytes
                        .fetch_sub(text.len(), Ordering::Relaxed);
                    // Its rows are written with the next batch, at most a second later.
                    for why in self.clients.take(machine, arrived, &text) {
                        self.bad(&why);
                    }
                }
                Ok(Msg::Register(def, reply)) => {
                    let _ = reply.send(self.register(def));
                }
                Ok(Msg::Stop(reason, reply)) => {
                    self.client_rows(true);
                    // The last parts' line before the merge, as for the parts closed by ticks.
                    let ended = self.w.end(reason);
                    self.log_parts();
                    let out = ended.and_then(|()| self.w.finish(reason));
                    let _ = reply.send(out.map_err(|e| e.to_string()));
                    return;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    // Dropped without a stop (the extension unloads): end it as a crash.
                    self.client_rows(true);
                    if let Err(e) = self.w.finish(EndReason::Crash) {
                        eprintln!("[hotwash] {}: finish: {e}", self.run_id);
                    }
                    return;
                }
            }
            if self.seen.div_euclid(1000) > self.ticked_s || self.ticked_at.elapsed() >= WALL_TICK {
                self.tick();
            }
        }
    }

    fn tick(&mut self) {
        self.ticked_s = self.seen.div_euclid(1000);
        self.ticked_at = Instant::now();
        // A part that could not be written stays in memory for the next tick.
        if let Err(e) = self.w.tick(self.seen) {
            self.bad(&format!("tick: {e}"));
        }
        self.log_parts();
    }

    /// The writer's own line per part span closed: files, rows, the time of all of them and of
    /// the slowest (design 7.3: a part under 200 ms on this thread).
    fn log_parts(&mut self) {
        let parts = self.w.take_part_writes();
        if let Some(slow) = parts.iter().max_by(|a, b| a.ms.total_cmp(&b.ms)) {
            let rows: usize = parts.iter().map(|p| p.rows).sum();
            let ms: f64 = parts.iter().map(|p| p.ms).sum();
            eprintln!(
                "[hotwash] {}: part {} written: {} files, {rows} rows, {ms:.1} ms, slowest {} {:.1} ms ({} rows)",
                self.run_id,
                slow.part,
                parts.len(),
                slow.table,
                slow.ms,
                slow.rows
            );
        }
    }

    fn bad(&self, why: &str) {
        let n = self.counts.bad.fetch_add(1, Ordering::Relaxed);
        if n < ERRORS_SHOWN {
            eprintln!("[hotwash] {}: {why}", self.run_id);
        }
    }

    fn register(&mut self, def: TableDef) -> Result<u32, String> {
        def.validate_name().map_err(|e| e.to_string())?;
        let prefix = def.name.split_once('.').map_or("", |(p, _)| p);
        if prefix == "core" || def.plugin == "core" {
            return Err(format!("{}: core tables are the extension's", def.name));
        }
        if prefix != def.plugin {
            return Err(format!("{}: not under plugin {:?}", def.name, def.plugin));
        }
        let id = self.w.register(def.clone()).map_err(|e| e.to_string())?;
        let k = if let Some(k) = self.plugins.iter().position(|(i, _)| *i == id) {
            self.plugins[k].1 = def;
            k
        } else {
            self.plugins.push((id, def));
            self.plugins.len() - 1
        };
        u32::try_from(k + 1).map_err(|_| "too many tables".to_owned())
    }

    fn write(&mut self, id: TableId, row: Row) {
        match self.w.push(id, row) {
            Ok(()) => {
                self.counts.rows.fetch_add(1, Ordering::Relaxed);
            }
            Err(e) => self.bad(&e.to_string()),
        }
    }

    fn batch(&mut self, text: &str) {
        let parsed = match batch::parse(text) {
            Ok(p) => p,
            Err(e) => return self.bad(&e.to_string()),
        };
        self.seen = self.seen.max(parsed.t);
        for why in &parsed.bad {
            self.bad(why);
        }
        for r in parsed.records {
            if let Record::Core { kind, items } = &r {
                match self.note(kind, items) {
                    Ok(true) => continue,
                    Ok(false) => {}
                    Err(why) => {
                        self.bad(&format!("{kind}: {why}"));
                        continue;
                    }
                }
            }
            match self.rows(r) {
                Ok((id, rows)) => {
                    for row in rows {
                        self.write(id, row);
                    }
                }
                Err(why) => self.bad(&why),
            }
        }
        let mut samples = Vec::new();
        for f in parsed.frames {
            self.capture.frame(f, &mut samples);
            for s in samples.drain(..) {
                self.write(self.s_id, s.row());
            }
        }
    }

    /// Keeps what a record says about clients, owners and treatments; whether that is all it is
    /// for (`net`, `until`, `treat`: no row of its own).
    fn note(&mut self, kind: &str, items: &[Sqf]) -> Result<bool, String> {
        match (kind, items) {
            ("net", [u, net]) => {
                let net = batch::text(net)?.to_owned();
                self.clients.name(net, batch::u32_of(u)?);
                Ok(true)
            }
            ("until", [machine, t]) => {
                self.clients.until(batch::u32_of(machine)?, batch::time(t)?);
                Ok(true)
            }
            ("treat", items) => {
                self.clients.seen(client::seen(items)?);
                Ok(true)
            }
            ("net" | "until", _) => Err("not two values".into()),
            ("owner", [t, u, machine]) => {
                self.clients
                    .owner(batch::u32_of(u)?, batch::time(t)?, batch::u32_of(machine)?);
                Ok(false)
            }
            ("client", [t, machine, _, _, Sqf::String(op)]) if op == "on" => {
                self.clients.on(batch::u32_of(machine)?, batch::time(t)?);
                Ok(false)
            }
            _ => Ok(false),
        }
    }

    /// Writes the clients' rows that are complete by now; all that can be with `last`.
    fn client_rows(&mut self, last: bool) {
        for r in self.clients.ready(self.seen, last) {
            let machine = r.machine;
            let table = self
                .core
                .get(r.table)
                .or_else(|| self.plugins.iter().find(|(_, def)| def.name == r.table));
            let row = table
                .ok_or_else(|| format!("no table {} for a client's row", r.table))
                .and_then(|(id, def)| Ok((*id, batch::row(def, r.values)?)));
            if let Some(machine) = machine {
                self.clients.count(machine, row.is_ok());
            }
            match row {
                Ok((id, row)) => self.write(id, row),
                Err(why) => self.bad(&why),
            }
        }
        self.counts
            .clients
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone_from(self.clients.stats());
    }

    /// A record's table and rows.
    fn rows(&self, r: Record) -> Result<(TableId, Vec<Row>), String> {
        match r {
            Record::Core { kind, items } => {
                let (id, def) = batch::core_table(&kind)
                    .and_then(|name| self.core.get(&name))
                    .ok_or_else(|| format!("unknown record kind {kind:?}"))?;
                let rows =
                    batch::core_rows(&kind, items, def).map_err(|e| format!("{kind}: {e}"))?;
                Ok((*id, rows))
            }
            Record::Plugin { id, values } => {
                let (tid, def) = usize::try_from(id)
                    .ok()
                    .and_then(|k| k.checked_sub(1))
                    .and_then(|k| self.plugins.get(k))
                    .ok_or_else(|| format!("unknown table id {id}"))?;
                Ok((*tid, vec![batch::row(def, values)?]))
            }
        }
    }
}
