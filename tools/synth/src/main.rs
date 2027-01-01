//! Check 1 of design 7.3: feeds `RunWriter` a synthetic run (units moving and fighting, ACE
//! wounds) as fast as it can and prints size per hour, part write time, memory, merge time.
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::many_single_char_names,
    reason = "a synthetic data generator: its values are small and approximate by design, its names short like the columns they fill"
)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use hotwash_format::core_tables;
use hotwash_synth::{ace_tables, write_fight, write_map, write_meetings, MapPlan};
use hotwash_writer::{EndReason, Row, RunMeta, RunWriter, TableId, Value, WriterOpts};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// splitmix64: tiny, deterministic.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn status_kb(key: &str) -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with(key))
                .and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
        })
        .unwrap_or(0)
}

fn dir_size(p: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(p) else {
        return 0;
    };
    rd.flatten()
        .filter_map(|e| Some((e.path(), e.metadata().ok()?)))
        .map(|(path, m)| if m.is_dir() { dir_size(&path) } else { m.len() })
        .sum()
}

/// Rows and whether `t` is non-decreasing in the merged file.
fn verify(path: &Path) -> Res<String> {
    use arrow_array::Int64Array;
    use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
    let r = ParquetRecordBatchReaderBuilder::try_new(std::fs::File::open(path)?)?.build()?;
    let (mut n, mut prev, mut sorted) = (0usize, i64::MIN, true);
    for b in r {
        let b = b?;
        let t = b
            .column(0)
            .as_any()
            .downcast_ref::<Int64Array>()
            .ok_or("column t is not i64")?;
        for &v in t.values() {
            sorted &= v >= prev;
            prev = v;
        }
        n += t.len();
    }
    Ok(format!("{n} rows, sorted by t: {sorted}"))
}

fn s(x: &str) -> Value {
    Value::Str(x.into())
}

struct Gen {
    rng: Rng,
    late: Vec<(i64, TableId, Row)>,
    late_n: u64,
    rows: u64,
}

impl Gen {
    /// Pushes now, or (1 %) holds the row back 2-15 s with `arrived` set.
    fn emit(&mut self, w: &mut RunWriter, tab: TableId, mut row: Row, now_ms: i64) -> Res<()> {
        self.rows += 1;
        if self.rng.below(100) == 0 {
            let due = now_ms + 2000 + self.rng.below(13_000) as i64;
            let n = row.len();
            row[n - 1] = Value::I64(due);
            self.late_n += 1;
            self.late.push((due, tab, row));
        } else {
            w.push(tab, row)?;
        }
        Ok(())
    }

    /// Pushes the held-back rows that are due at `now`.
    fn flush_late(&mut self, w: &mut RunWriter, now: i64) -> Res<()> {
        let mut i = 0;
        while i < self.late.len() {
            if self.late[i].0 <= now {
                let (_, tab, row) = self.late.swap_remove(i);
                w.push(tab, row)?;
            } else {
                i += 1;
            }
        }
        Ok(())
    }
}

fn arg<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> T {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1)?.parse().ok())
        .unwrap_or(default)
}

fn pct(v: &[f64], p: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    v[(((v.len() - 1) as f64) * p).round() as usize]
}

/// The command line.
struct Opts {
    hours: f64,
    units: u32,
    players: u32,
    seed: u64,
    vehicles: u32,
    /// Every which hit kills.
    hits_per_kill: u32,
    out: PathBuf,
    run_id: String,
}

impl Opts {
    fn parse() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let units: u32 = arg(&args, "--units", 150);
        let seed: u64 = arg(&args, "--seed", 1);
        Self {
            hours: arg(&args, "--hours", 3.0),
            units,
            players: arg(&args, "--players", 40).min(units),
            seed,
            vehicles: arg(&args, "--vehicles", 0),
            hits_per_kill: arg(&args, "--hits-per-kill", 5),
            out: arg(&args, "--out", PathBuf::from("/tmp/synth")),
            run_id: arg(&args, "--run", format!("synth-{seed}")),
        }
    }
}

/// The ids of the tables the generator writes.
struct Tables {
    unit: TableId,
    vehicle: TableId,
    group: TableId,
    s: TableId,
    vs: TableId,
    shot: TableId,
    hit: TableId,
    kill: TableId,
    marker: TableId,
    server: TableId,
    env: TableId,
    wound: TableId,
    body: TableId,
}

/// Creates the run and registers the core tables and those of ACE.
fn open(o: &Opts) -> Res<(RunWriter, Tables)> {
    let _ = std::fs::remove_dir_all(o.out.join(&o.run_id));
    let meta = RunMeta {
        mission: "synthetic".into(),
        world: "Stratis".into(),
        world_version: None,
        started_utc: "2026-11-26T00:00:00Z".into(),
        t0: 0,
        tags: serde_json::json!({"synthetic": true, "seed": o.seed}),
        settings: serde_json::json!({}),
    };
    let mut w = RunWriter::create(&o.out, &o.run_id, &meta, WriterOpts::default())?;
    let mut ids = HashMap::new();
    for d in core_tables().into_iter().chain(ace_tables()) {
        let name = d.name.clone();
        ids.insert(name, w.register(d)?);
    }
    let id = |n: &str| ids.get(n).copied().ok_or_else(|| format!("no table {n}"));
    let t = Tables {
        unit: id("core.unit")?,
        vehicle: id("core.vehicle")?,
        vs: id("core.vs")?,
        group: id("core.group")?,
        s: id("core.s")?,
        shot: id("core.shot")?,
        hit: id("core.hit")?,
        kill: id("core.kill")?,
        marker: id("core.marker")?,
        server: id("core.server")?,
        env: id("core.env")?,
        wound: id("ace.wound")?,
        body: id("ace.body")?,
    };
    Ok((w, t))
}

/// The generator's state between seconds.
struct Sim {
    g: Gen,
    units: u32,
    groups: u32,
    /// Per unit: position and heading.
    pos: Vec<(f32, f32, f32)>,
    /// Per unit: the sample-time accumulator.
    acc: Vec<f32>,
    /// Per vehicle: position and heading.
    vehicles: Vec<(f32, f32, f32)>,
    hits_per_kill: u32,
    hits_since_kill: u32,
}

impl Sim {
    fn new(o: &Opts) -> Self {
        let mut g = Gen {
            rng: Rng(o.seed),
            late: Vec::new(),
            late_n: 0,
            rows: 0,
        };
        let mut place = |_| {
            (
                g.rng.f() * 4000.0 + 1000.0,
                g.rng.f() * 4000.0 + 1000.0,
                g.rng.f() * std::f32::consts::TAU,
            )
        };
        let pos = (0..o.units).map(&mut place).collect();
        let vehicles = (0..o.vehicles).map(&mut place).collect();
        Self {
            g,
            units: o.units,
            groups: (o.units / 6).max(1),
            pos,
            acc: vec![0f32; o.units as usize],
            vehicles,
            hits_per_kill: o.hits_per_kill,
            hits_since_kill: 0,
        }
    }

    /// The units and groups at time 0.
    fn roster(&self, w: &mut RunWriter, t: &Tables, players: u32) -> Res<()> {
        for u in 1..=self.units {
            let row = vec![
                Value::I64(0),
                Value::U32(u),
                Value::U32((u - 1) % self.groups + 1),
                s("WEST"),
                s("B_Soldier_F"),
                s("rifleman"),
                s(&format!("U{u}")),
                Value::Bool(u <= players),
                Value::Null,
                Value::Null,
            ];
            w.push(t.unit, row)?;
        }
        for veh in (self.units + 1..).take(self.vehicles.len()) {
            let row = vec![
                Value::I64(0),
                Value::U32(veh),
                s("B_Truck_01_transport_F"),
                s("WEST"),
                Value::Null,
                Value::Null,
            ];
            w.push(t.vehicle, row)?;
        }
        for gi in 1..=self.groups {
            w.push(
                t.group,
                vec![
                    Value::I64(0),
                    Value::U32(gi),
                    s(&format!("G{gi}")),
                    s("WEST"),
                    s(&format!("Alpha {gi}")),
                    Value::Null,
                    Value::Null,
                ],
            )?;
        }
        Ok(())
    }

    /// One second of mission time: samples, fights, and the periodic rows.
    fn second(&mut self, w: &mut RunWriter, t: &Tables, sec: i64) -> Res<()> {
        let now = sec * 1000;
        let fight = (sec / 60) % 30 < 10;
        self.g.flush_late(w, now)?;
        let rate = if fight { 28.0 / 60.0 } else { 13.0 / 60.0 };
        for u in 0..self.units as usize {
            self.move_man(w, t, u, now, rate, fight)?;
            if fight {
                for _ in 0..2 {
                    self.shoot(w, t, u, now)?;
                }
            }
        }
        if sec % 2 == 0 {
            self.drive(w, t, now)?;
        }
        self.hurt(w, t, sec)?;
        self.periodic(w, t, sec, now)
    }

    /// The vehicles go on, with nobody recorded in them.
    fn drive(&mut self, w: &mut RunWriter, t: &Tables, now: i64) -> Res<()> {
        for (veh, (x, y, h)) in (self.units + 1..).zip(&mut self.vehicles) {
            *h += (self.g.rng.f() - 0.5) * 0.2;
            let (vx, vy) = (h.cos() * 10.0, h.sin() * 10.0);
            (*x, *y) = (*x + vx * 2.0, *y + vy * 2.0);
            let row = vec![
                Value::I64(now),
                Value::U32(veh),
                Value::F32(*x),
                Value::F32(*y),
                Value::F32(0.0),
                Value::U32((90.0 - h.to_degrees()).rem_euclid(360.0) as u32),
                Value::F32(0.0),
                Value::F32(vx),
                Value::F32(vy),
                Value::Json("[]".into()),
                Value::Null,
                Value::Null,
            ];
            self.g.emit(w, t.vs, row, now)?;
        }
        Ok(())
    }

    /// The man's samples due this second.
    fn move_man(
        &mut self,
        w: &mut RunWriter,
        t: &Tables,
        u: usize,
        now: i64,
        rate: f32,
        fight: bool,
    ) -> Res<()> {
        self.acc[u] += rate;
        while self.acc[u] >= 1.0 {
            self.acc[u] -= 1.0;
            let (x, y, h) = self.pos[u];
            let step = if fight { 1.5 } else { 3.0 };
            let h2 = h + (self.g.rng.f() - 0.5) * 0.4;
            let (nx, ny) = (x + h2.cos() * step, y + h2.sin() * step);
            self.pos[u] = (nx, ny, h2);
            let ts = now + self.g.rng.below(1000) as i64;
            let row = vec![
                Value::I64(ts),
                Value::U32(u as u32 + 1),
                Value::F32(nx),
                Value::F32(ny),
                Value::F32(5.0 + self.g.rng.f()),
                Value::U32((h2.to_degrees().rem_euclid(360.0)) as u32),
                Value::U32(0),
                Value::U32(0),
                Value::U32(0),
                Value::F32(0.0),
                Value::U32(0),
                Value::F32(h2.cos() * step),
                Value::F32(h2.sin() * step),
                Value::Null,
                Value::Null,
            ];
            self.g.emit(w, t.s, row, now)?;
        }
        Ok(())
    }

    /// Every 12 s somebody is wounded and bleeds for 2 minutes: 10 men at any time, and 900 wounds in 3
    /// hours. Far fewer than hits, of which there are so many only to measure.
    fn hurt(&self, w: &mut RunWriter, t: &Tables, sec: i64) -> Res<()> {
        const EVERY_S: i64 = 12;
        const BLEEDS_S: i64 = 120;
        if sec % EVERY_S != 0 {
            return Ok(());
        }
        let man = |sec: i64| Value::U32((sec / EVERY_S * 7) as u32 % self.units + 1);
        let bleeds = |man: Value, rate: f32| {
            let mut row = vec![Value::I64(sec * 1000), man, Value::F32(rate)];
            row.push(Value::Bool(false));
            row.extend([0, 0, 0, u32::from(rate > 0.0)].map(Value::U32));
            row.extend([Value::Null, Value::Null]);
            row
        };
        if sec >= BLEEDS_S {
            w.push(t.body, bleeds(man(sec - BLEEDS_S), 0.0))?;
        }
        let wound = vec![
            Value::I64(sec * 1000),
            man(sec),
            s("head"),
            s("VelocityWound"),
            s(["minor", "medium", "large"][(sec / EVERY_S % 3) as usize]),
            man(sec + EVERY_S),
            s("B_65x39_Caseless"),
            Value::Null,
            Value::Null,
        ];
        w.push(t.wound, wound)?;
        w.push(t.body, bleeds(man(sec), 0.1))?;
        Ok(())
    }

    /// One shot of the man, and one time in ten a hit and now and then a kill.
    fn shoot(&mut self, w: &mut RunWriter, t: &Tables, u: usize, now: i64) -> Res<()> {
        let ts = now + self.g.rng.below(1000) as i64;
        let (x, y, h) = self.pos[u];
        let row = vec![
            Value::I64(ts),
            Value::U32(u as u32 + 1),
            s("arifle_MX_F"),
            s("B_65x39_Caseless"),
            Value::F32(x),
            Value::F32(y),
            Value::F32(6.5),
            Value::F32(h.to_degrees()),
            Value::F32(self.g.rng.f() * 5.0),
            Value::F32(x + 80.0 * h.cos()),
            Value::F32(y + 80.0 * h.sin()),
            Value::F32(1.0),
            Value::Null,
            Value::Null,
        ];
        self.g.emit(w, t.shot, row, now)?;
        if self.g.rng.below(10) != 0 {
            return Ok(());
        }
        let victim = self.g.rng.below(u64::from(self.units)) as u32 + 1;
        let by = u as u32 + 1;
        let row = vec![
            Value::I64(ts + 100),
            Value::U32(victim),
            Value::U32(by),
            Value::F32(self.g.rng.f()),
            Value::F32(self.g.rng.f() * 300.0),
            Value::Null,
            Value::Null,
        ];
        self.g.emit(w, t.hit, row, now)?;
        self.hits_since_kill += 1;
        if self.hits_since_kill == self.hits_per_kill {
            self.hits_since_kill = 0;
            let row = vec![
                Value::I64(ts + 100),
                Value::U32(victim),
                Value::U32(by),
                Value::U32(by),
                Value::Null,
                Value::Null,
            ];
            self.g.emit(w, t.kill, row, now)?;
        }
        Ok(())
    }

    /// A marker each minute, server rows every 5 s, environment rows each minute.
    fn periodic(&mut self, w: &mut RunWriter, t: &Tables, sec: i64, now: i64) -> Res<()> {
        if sec % 60 == 30 {
            let row = vec![
                Value::I64(now),
                s(&format!("mk{sec}")),
                s("create"),
                Value::Null,
                s("global"),
                s("mil_dot"),
                s("ColorRed"),
                s("contact"),
                s("ICON"),
                Value::F32(1.0),
                Value::F32(1.0),
                Value::F32(0.0),
                Value::F32(self.pos[0].0),
                Value::F32(self.pos[0].1),
                Value::F32(1.0),
                s("Solid"),
                Value::Null,
                Value::Null,
                Value::Null,
            ];
            self.g.emit(w, t.marker, row, now)?;
        }
        if sec % 5 == 0 {
            let row = vec![
                Value::I64(now),
                Value::F32(48.0),
                Value::F32(40.0),
                Value::U32(self.units),
                Value::U32(self.groups),
                Value::F32(3.0),
                Value::Null,
                Value::Null,
            ];
            self.g.emit(w, t.server, row, now)?;
        }
        if sec % 60 == 0 {
            let row = vec![
                Value::I64(now),
                Value::F32(0.3),
                Value::F32(0.0),
                Value::F32(0.0),
                Value::F32(1.0),
                Value::F32(1.0),
                Value::F32(1.0),
                Value::F32(12.0),
                Value::Null,
                Value::Null,
            ];
            self.g.emit(w, t.env, row, now)?;
        }
        Ok(())
    }
}

/// Tick times: every tick, and the ticks that closed a part.
#[derive(Default)]
struct Ticks {
    all: Vec<f64>,
    closes: Vec<f64>,
}

/// `map <packs> <name> <samples> <spacing>`: writes a made-up map pack.
fn map(args: &[String]) -> Res<()> {
    let [packs, name, samples, spacing_m] = args else {
        return Err("usage: hotwash-synth map <packs> <name> <samples> <spacing in m>".into());
    };
    let plan = MapPlan {
        samples: samples.parse()?,
        spacing_m: spacing_m.parse()?,
        ..MapPlan::round(name)
    };
    let packs = Path::new(packs);
    let terrain = write_map(packs, &plan)?;
    println!("{}", terrain.folder(packs).display());
    Ok(())
}

/// `fight <runs>`: writes the made-up fight.
fn fight(args: &[String]) -> Res<()> {
    let [runs] = args else {
        return Err("usage: hotwash-synth fight <runs>".into());
    };
    std::fs::create_dir_all(runs)?;
    println!("{}", write_fight(Path::new(runs))?.display());
    Ok(())
}

/// `meet <runs>`: writes the made-up mission of meetings.
fn meet(args: &[String]) -> Res<()> {
    let [runs] = args else {
        return Err("usage: hotwash-synth meet <runs>".into());
    };
    std::fs::create_dir_all(runs)?;
    println!("{}", write_meetings(Path::new(runs))?.display());
    Ok(())
}

fn run() -> Res<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "fight") {
        return fight(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "meet") {
        return meet(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "map") {
        return map(&args[1..]);
    }
    let o = Opts::parse();
    let (mut w, t) = open(&o)?;
    let mut sim = Sim::new(&o);
    sim.roster(&mut w, &t, o.players)?;
    let secs = (o.hours * 3600.0) as i64;
    let mut ticks = Ticks::default();
    let t0 = Instant::now();
    for sec in 0..secs {
        sim.second(&mut w, &t, sec)?;
        let now = sec * 1000;
        let tt = Instant::now();
        w.tick(now + 1000)?;
        let ms = tt.elapsed().as_secs_f64() * 1000.0;
        ticks.all.push(ms);
        // A part closes when (now - late window) crosses a minute: tick time 60k*k + 10k.
        if (now + 1000) % 60_000 == 10_000 {
            ticks.closes.push(ms);
        }
    }
    let gen_s = t0.elapsed().as_secs_f64();
    report(w, &sim.g, &ticks, gen_s, o.hours)
}

/// Finishes the run and prints the numbers.
fn report(w: RunWriter, g: &Gen, ticks: &Ticks, gen_s: f64, hours: f64) -> Res<()> {
    let rss_before = status_kb("VmRSS:");
    let hwm_before = status_kb("VmHWM:");
    let tf = Instant::now();
    let dir = w.finish(EndReason::Stop)?;
    let merge_s = tf.elapsed().as_secs_f64();
    let hwm_after = status_kb("VmHWM:");
    let bytes = dir_size(&dir);
    println!("rows pushed: {} (late: {})", g.rows, g.late_n);
    println!("generate+write time (excl. merge): {gen_s:.1} s");
    println!(
        "output: {bytes} bytes, {:.1} MB per hour",
        bytes as f64 / hours / 1e6
    );
    println!(
        "part closes: n={} p50={:.1} ms p95={:.1} ms max={:.1} ms",
        ticks.closes.len(),
        pct(&ticks.closes, 0.5),
        pct(&ticks.closes, 0.95),
        pct(&ticks.closes, 1.0)
    );
    println!(
        "all ticks: p50={:.3} ms p99={:.3} ms",
        pct(&ticks.all, 0.5),
        pct(&ticks.all, 0.99)
    );
    println!(
        "RSS before finish: {:.1} MB, VmHWM before finish: {:.1} MB",
        rss_before as f64 / 1024.0,
        hwm_before as f64 / 1024.0
    );
    println!("VmHWM after finish: {:.1} MB", hwm_after as f64 / 1024.0);
    println!("merge (finish): {merge_s:.2} s");
    println!("dir: {}", dir.display());
    for name in ["core.s", "core.shot", "ace.wound"] {
        println!(
            "verify {name}: {}",
            verify(&dir.join(format!("{name}.parquet")))?
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("hotwash-synth: {e}");
            ExitCode::FAILURE
        }
    }
}
