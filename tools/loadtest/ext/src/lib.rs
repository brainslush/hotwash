//! Throwaway: the return-path load test's extension (design 6.4). One library for both sides.
//!
//! Server side: `ingest` (paths 1 and 2) and a UDP receiver on `listen`'s port (path 3) stamp
//! each batch's arrival with the wall clock and hand it, unparsed, to a worker thread. The worker
//! turns arrival into server time (through `clock`'s offset), and per window counts the records,
//! their delay (arrival minus the record's `serverTime`), the records out of order per source
//! and globally, and those later than 10 s. `stats` returns a window's numbers and drops it.
//! `cpu` returns the process's and the main thread's CPU seconds (from /proc).
//!
//! Client side: `connect` opens a UDP socket to the server; `send` queues one batch string,
//! which a sender thread cuts at record boundaries into datagrams of at most 16 KB.
//! `sendstats` returns and resets the sender's counters.
//!
//! A batch is `[[t, src, seq, w, ...], ...]`: `t` is the record's `serverTime` (a number or a
//! quoted decimal), `src` the source machine, `seq` its sequence number, `w` the window.

use std::collections::{BTreeMap, HashMap};
use std::net::UdpSocket;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use arma_rs::{arma, Extension, FromArma, FromArmaError};

/// An argument as the game gives it (a string arrives in quotes with `""` inside; an array
/// as its text), not unquoted in the call: that work goes to the worker thread.
struct Raw(String);

impl FromArma for Raw {
    fn from_arma(s: String) -> Result<Self, FromArmaError> {
        Ok(Raw(s))
    }
}

fn wall() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn unquote(s: &str) -> String {
    match s.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        Some(inner) => inner.replace("\"\"", "\""),
        None => s.to_string(),
    }
}

/// The top-level elements of an SQF array text, as slices (strings with `""` respected).
fn elements(s: &str) -> Vec<&str> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut start = 0usize;
    let mut i = 0usize;
    while i < b.len() {
        let c = b[i];
        if in_str {
            if c == b'"' {
                if i + 1 < b.len() && b[i + 1] == b'"' {
                    i += 1;
                } else {
                    in_str = false;
                }
            }
        } else {
            match c {
                b'"' => in_str = true,
                b'[' => {
                    depth += 1;
                    if depth == 1 {
                        start = i + 1;
                    }
                }
                b']' => {
                    if depth == 1 && i > start {
                        out.push(s[start..i].trim());
                    }
                    depth -= 1;
                }
                b',' if depth == 1 => {
                    out.push(s[start..i].trim());
                    start = i + 1;
                }
                _ => {}
            }
        }
        i += 1;
    }
    out
}

fn num(s: &str) -> Option<f64> {
    s.trim().trim_matches('"').parse().ok()
}

#[derive(Default)]
struct Src {
    n: u64,
    last_seq: f64,
    ooo: u64,
}

#[derive(Default)]
struct Win {
    delays: Vec<f32>,
    src: BTreeMap<i64, Src>,
    max_t: f64,
    ooo_glob: u64,
    late10: u64,
    bad: u64,
    batches: [u64; 2],
}

enum Msg {
    Batch {
        arrival: f64,
        via: usize,
        body: String,
    },
    Stats {
        w: u32,
        reply: Sender<String>,
    },
}

struct Server {
    tx: Mutex<Sender<Msg>>,
}

/// wall minus serverTime, as f64 bits (0 = not set yet)
static OFFSET: AtomicU64 = AtomicU64::new(0);
static SERVER: OnceLock<Server> = OnceLock::new();
static LISTENING: OnceLock<u16> = OnceLock::new();

fn server() -> &'static Server {
    SERVER.get_or_init(|| {
        let (tx, rx) = channel::<Msg>();
        std::thread::spawn(move || {
            let mut wins: HashMap<u32, Win> = HashMap::new();
            for m in rx {
                match m {
                    Msg::Batch { arrival, via, body } => {
                        let off = f64::from_bits(OFFSET.load(Ordering::Relaxed));
                        let at = arrival - off;
                        let body = unquote(&body);
                        let mut counted: Vec<u32> = Vec::new();
                        for rec in elements(&body) {
                            let f = elements_rec(rec);
                            let (Some(t), Some(src), Some(seq), Some(w)) = (
                                f.first().and_then(|x| num(x)),
                                f.get(1).and_then(|x| num(x)),
                                f.get(2).and_then(|x| num(x)),
                                f.get(3).and_then(|x| num(x)),
                            ) else {
                                wins.entry(0).or_default().bad += 1;
                                continue;
                            };
                            let w = w as u32;
                            let win = wins.entry(w).or_default();
                            if !counted.contains(&w) {
                                win.batches[via] += 1;
                                counted.push(w);
                            }
                            let d = at - t;
                            win.delays.push(d as f32);
                            if d > 10.0 {
                                win.late10 += 1;
                            }
                            if t < win.max_t {
                                win.ooo_glob += 1;
                            } else {
                                win.max_t = t;
                            }
                            let s = win.src.entry(src as i64).or_insert(Src {
                                n: 0,
                                last_seq: -1.0,
                                ooo: 0,
                            });
                            s.n += 1;
                            if seq < s.last_seq {
                                s.ooo += 1;
                            } else {
                                s.last_seq = seq;
                            }
                        }
                    }
                    Msg::Stats { w, reply } => {
                        let win = wins.remove(&w).unwrap_or_default();
                        let _ = reply.send(report(w, win));
                    }
                }
            }
        });
        Server { tx: Mutex::new(tx) }
    })
}

/// A record's first four fields (`t, src, seq, w`); the record text with its brackets.
fn elements_rec(rec: &str) -> Vec<&str> {
    let rec = rec
        .strip_prefix('[')
        .and_then(|r| r.strip_suffix(']'))
        .unwrap_or(rec);
    let b = rec.as_bytes();
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut start = 0usize;
    for (i, &c) in b.iter().enumerate() {
        if in_str {
            if c == b'"' {
                in_str = false; // a `""` pair toggles twice, which is the same
            }
            continue;
        }
        match c {
            b'"' => in_str = true,
            b'[' => depth += 1,
            b']' => depth -= 1,
            b',' if depth == 0 => {
                out.push(&rec[start..i]);
                start = i + 1;
                if out.len() == 4 {
                    return out;
                }
            }
            _ => {}
        }
    }
    out.push(&rec[start..]);
    out
}

fn pct(sorted: &[f32], p: f64) -> f32 {
    if sorted.is_empty() {
        return f32::NAN;
    }
    let i = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[i]
}

fn report(w: u32, mut win: Win) -> String {
    win.delays.sort_by(|a, b| a.total_cmp(b));
    let n = win.delays.len();
    let ooo_src: u64 = win.src.values().map(|s| s.ooo).sum();
    let srcs: Vec<String> = win
        .src
        .iter()
        .map(|(k, s)| format!("{k}:{}", s.n))
        .collect();
    format!(
        "w={w} n={n} batches_ingest={} batches_udp={} min={:.3} p50={:.3} p95={:.3} max={:.3} ooo_src={ooo_src} ooo_glob={} late10={} bad={} src={}",
        win.batches[0],
        win.batches[1],
        win.delays.first().copied().unwrap_or(f32::NAN),
        pct(&win.delays, 0.5),
        pct(&win.delays, 0.95),
        win.delays.last().copied().unwrap_or(f32::NAN),
        win.ooo_glob,
        win.late10,
        win.bad,
        srcs.join(";")
    )
}

fn push(via: usize, body: String, arrival: f64) {
    let s = server();
    let tx = s.tx.lock().unwrap_or_else(|e| e.into_inner());
    let _ = tx.send(Msg::Batch { arrival, via, body });
}

fn ingest(b: Raw) -> &'static str {
    push(0, b.0, wall());
    ""
}

fn clock(t: Raw) -> String {
    match num(&t.0) {
        Some(t) => {
            OFFSET.store((wall() - t).to_bits(), Ordering::Relaxed);
            String::new()
        }
        None => format!("bad time {}", t.0),
    }
}

fn listen(port: u16) -> String {
    if let Some(p) = LISTENING.get() {
        return format!("already {p}");
    }
    let sock = match UdpSocket::bind(("0.0.0.0", port)) {
        Ok(s) => s,
        Err(e) => return format!("error {e}"),
    };
    let _ = LISTENING.set(port);
    server();
    std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        loop {
            match sock.recv(&mut buf) {
                Ok(n) => {
                    let at = wall();
                    push(1, String::from_utf8_lossy(&buf[..n]).into_owned(), at);
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(1)),
            }
        }
    });
    format!("listening {port}")
}

fn stats(w: u32) -> String {
    let (rtx, rrx) = channel();
    {
        let s = server();
        let tx = s.tx.lock().unwrap_or_else(|e| e.into_inner());
        if tx.send(Msg::Stats { w, reply: rtx }).is_err() {
            return "error worker gone".into();
        }
    }
    rrx.recv().unwrap_or_else(|_| "error no reply".into())
}

fn cpu() -> String {
    let tick = 100.0; // USER_HZ on Linux
    let read = |p: &str| -> Option<f64> {
        let s = std::fs::read_to_string(p).ok()?;
        let rest = &s[s.rfind(')')? + 2..];
        let f: Vec<&str> = rest.split_whitespace().collect();
        // fields after the name: state is index 0, utime 11, stime 12
        Some((f.get(11)?.parse::<f64>().ok()? + f.get(12)?.parse::<f64>().ok()?) / tick)
    };
    let pid = std::process::id();
    format!(
        "{:.2},{:.2}",
        read("/proc/self/stat").unwrap_or(-1.0),
        read(&format!("/proc/self/task/{pid}/stat")).unwrap_or(-1.0)
    )
}

// ---- client side

#[derive(Default)]
struct SendStats {
    n: u64,
    us: u64,
    us_max: u64,
    datagrams: u64,
    bytes: u64,
    errors: u64,
}

static SENDER: OnceLock<Mutex<Sender<String>>> = OnceLock::new();
static SEND_STATS: Mutex<SendStats> = Mutex::new(SendStats {
    n: 0,
    us: 0,
    us_max: 0,
    datagrams: 0,
    bytes: 0,
    errors: 0,
});
const DGRAM: usize = 16 * 1024;

fn connect(addr: Raw) -> String {
    if SENDER.get().is_some() {
        return "already".into();
    }
    let addr = unquote(&addr.0);
    let sock = match UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect(&addr).map(|()| s)) {
        Ok(s) => s,
        Err(e) => return format!("error {e}"),
    };
    let (tx, rx) = channel::<String>();
    std::thread::spawn(move || {
        for body in rx {
            let t0 = Instant::now();
            let body = unquote(&body);
            let (mut dg, mut by, mut er) = (0u64, 0u64, 0u64);
            let mut chunk = String::with_capacity(DGRAM);
            let mut flush = |chunk: &mut String| {
                if chunk.len() > 1 {
                    chunk.push(']');
                    match sock.send(chunk.as_bytes()) {
                        Ok(n) => {
                            dg += 1;
                            by += n as u64;
                        }
                        Err(_) => er += 1,
                    }
                }
                chunk.clear();
                chunk.push('[');
            };
            chunk.push('[');
            for rec in elements(&body) {
                if chunk.len() + rec.len() + 4 > DGRAM {
                    flush(&mut chunk);
                }
                if chunk.len() > 1 {
                    chunk.push(',');
                }
                chunk.push_str(rec);
            }
            flush(&mut chunk);
            let us = t0.elapsed().as_micros() as u64;
            let mut s = SEND_STATS.lock().unwrap_or_else(|e| e.into_inner());
            s.n += 1;
            s.us += us;
            s.us_max = s.us_max.max(us);
            s.datagrams += dg;
            s.bytes += by;
            s.errors += er;
        }
    });
    let _ = SENDER.set(Mutex::new(tx));
    format!("connected {addr}")
}

fn send(b: Raw) -> &'static str {
    if let Some(tx) = SENDER.get() {
        let _ = tx.lock().unwrap_or_else(|e| e.into_inner()).send(b.0);
        ""
    } else {
        "not connected"
    }
}

fn sendstats() -> String {
    let mut s = SEND_STATS.lock().unwrap_or_else(|e| e.into_inner());
    let out = format!(
        "{},{},{},{},{},{}",
        s.n, s.us, s.us_max, s.datagrams, s.bytes, s.errors
    );
    *s = SendStats::default();
    out
}

#[arma]
fn init() -> Extension {
    Extension::build()
        .command("version", || "hotwash_lt 0.1.0")
        .command("ingest", ingest)
        .command("clock", clock)
        .command("listen", listen)
        .command("stats", stats)
        .command("cpu", cpu)
        .command("connect", connect)
        .command("send", send)
        .command("sendstats", sendstats)
        .finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_records_and_fields() {
        let b = r#"[["12.345",3,0,7,"hc3_u1","arifle_MX_F","B_65",[1.5,2.5,3]],["12.5",3,1,7,"a,""b","w","a",[0,0,0]]]"#;
        let recs = elements(b);
        assert_eq!(recs.len(), 2);
        let f = elements_rec(recs[1]);
        assert_eq!(f.len(), 4);
        assert_eq!(num(f[0]), Some(12.5));
        assert_eq!(num(f[3]), Some(7.0));
    }

    #[test]
    fn unquotes_a_string_argument() {
        assert_eq!(unquote(r#""[[""1"",2]]""#), r#"[["1",2]]"#);
        assert_eq!(unquote("[1]"), "[1]");
    }

    #[test]
    fn counts_a_window() {
        OFFSET.store(0f64.to_bits(), Ordering::Relaxed);
        let now = wall();
        let b = format!("[[{now},3,0,99,\"x\"],[{now},3,2,99,\"x\"],[{now},3,1,99,\"x\"]]");
        push(0, format!("\"{}\"", b.replace('"', "\"\"")), now + 0.5);
        let r = stats(99);
        assert!(r.starts_with("w=99 n=3 batches_ingest=1"), "{r}");
        assert!(r.contains("ooo_src=1"), "{r}");
        assert!(r.contains("p50=0.500"), "{r}");
    }
}
