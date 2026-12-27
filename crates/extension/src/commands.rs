//! The SQF-facing commands (`"hotwash" callExtension [cmd, args]`, the file `hotwash_x64`):
//! `start`, `register`, `push`, `client`, `run`, `stop`, `status`.
//! Each returns `[result, 0]`, or `[message, 9]` on an error (arma-rs's code for an `Err`);
//! nothing panics across the FFI boundary. `push` only queues the batch, so a mission's frame
//! never waits on the disk.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use arma_rs::{Context, ContextState};
use hotwash_format::{Column, TableDef, Ty, Version};
use hotwash_writer::{EndReason, RunMeta, WorldVersion, WriterOpts};
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::capture::Rule;
use crate::sink::{Push, Recorder, Start};

/// Where runs go when `start` names no folder.
pub const RUNS_ENV: &str = "HOTWASH_RUNS";

/// The extension's state: the run being recorded, if any.
pub type State = Mutex<Option<Recorder>>;

/// Runs `f`, turning a panic into an error so none crosses into the game.
fn guarded<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| Err("internal error (panic)".into()))
}

fn state(ctx: &Context) -> Result<MutexGuard<'_, Option<Recorder>>, String> {
    let m = ctx.global().get::<State>().ok_or("hotwash state missing")?;
    // A panic caught while the lock was held leaves it poisoned; the state is still whole.
    Ok(m.lock().unwrap_or_else(PoisonError::into_inner))
}

/// What the mission says about a run (`start`'s third argument, JSON).
#[derive(Debug, Deserialize)]
struct MetaRaw {
    mission: String,
    world: String,
    /// The terrain's version, any JSON: a bad one must not stop a run.
    #[serde(default)]
    world_version: Value,
    /// Mission time at the start, ms (a number or a decimal string).
    t: Value,
    #[serde(default)]
    settings: Map<String, Value>,
    #[serde(default)]
    tags: Option<Value>,
}

/// A run id is a folder name: letters, digits, `.`, `_`, `-`, not starting with `.`.
fn run_id_ok(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('.')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// The runs folder: `dir` when given, else [`RUNS_ENV`], else `hotwash-runs` in the server's
/// working directory; relative paths are taken from the working directory.
#[must_use]
pub fn runs_dir(dir: &str, env: Option<&str>) -> PathBuf {
    let chosen = [Some(dir.trim()), env.map(str::trim)]
        .into_iter()
        .flatten()
        .find(|d| !d.is_empty())
        .map_or_else(|| PathBuf::from("hotwash-runs"), PathBuf::from);
    if chosen.is_absolute() {
        chosen
    } else {
        std::env::current_dir().map_or_else(|_| chosen.clone(), |cwd| cwd.join(&chosen))
    }
}

/// Unix seconds as RFC 3339 UTC (`2026-10-31T14:03:07Z`), by the civil-from-days rule
/// (H. Hinnant), so the wall clock needs no date crate.
#[must_use]
pub fn utc(unix_s: i64) -> String {
    let days = unix_s.div_euclid(86_400);
    let secs = unix_s.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

fn now_utc() -> String {
    let s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0);
    utc(s)
}

/// Milliseconds as a JSON number or decimal string.
#[allow(clippy::cast_possible_truncation)]
fn ms(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| {
            n.as_f64()
                .filter(|f| f.is_finite())
                .map(|f| f.round() as i64)
        }),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// A setting as a number, written back with its default when missing.
#[allow(clippy::cast_possible_truncation)]
fn setting(s: &mut Map<String, Value>, key: &str, default: f64) -> Result<f64, String> {
    let v = s.entry(key).or_insert_with(|| default.into());
    v.as_f64()
        .filter(|f| f.is_finite() && *f > 0.0)
        .ok_or_else(|| format!("setting {key}: {v} is not a positive number"))
}

/// The terrain's version, if the mission sent a valid one.
fn world_version(value: &Value) -> Option<WorldVersion> {
    if value.is_null() {
        return None;
    }
    let version = value.as_str().and_then(|text| text.parse().ok());
    if version.is_none() {
        eprintln!("[hotwash] {value} is no terrain version, left out");
    }
    version
}

/// The run record, the movement rule, the part span and `t0` from the meta JSON.
#[allow(clippy::cast_possible_truncation)]
fn read_meta(text: &str) -> Result<(RunMeta, Rule, WriterOpts, i64), String> {
    let m: MetaRaw = serde_json::from_str(text).map_err(|e| format!("meta: {e}"))?;
    let t0 = ms(&m.t).ok_or_else(|| format!("meta: t {} is not ms", m.t))?;
    let mut s = m.settings;
    let d = Rule::default();
    let rule = Rule {
        dev_m: setting(&mut s, "dev_m", f64::from(d.dev_m))? as f32,
        turn_deg: setting(&mut s, "turn_deg", f64::from(d.turn_deg))? as f32,
        gap_s: setting(&mut s, "gap_s", f64::from(d.gap_s))? as f32,
        dmg_step: setting(&mut s, "dmg_step", f64::from(d.dmg_step))? as f32,
    };
    setting(&mut s, "tick_s", 0.25)?;
    let part_s = setting(&mut s, "part_s", 60.0)?;
    let opts = WriterOpts {
        part_ms: (part_s * 1000.0).round().max(1.0) as i64,
        late_ms: WriterOpts::default().late_ms,
    };
    let meta = RunMeta {
        mission: m.mission,
        world: m.world,
        world_version: world_version(&m.world_version),
        started_utc: now_utc(),
        t0,
        tags: m.tags.unwrap_or_else(|| Value::Object(Map::new())),
        settings: Value::Object(s),
    };
    Ok((meta, rule, opts, t0))
}

/// Whether `dir` is a run: a `run.json` object with a `format` key.
fn is_run(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("run.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .is_some_and(|j| j.get("format").is_some())
}

/// Recovers each run a crash (or a finish cut short) left: a run folder (see [`is_run`]) with
/// a table folder that still holds part files, whose `run.lock` no writer holds (a run of
/// another server sharing the runs folder is live, not a crash's). Anything else in the runs
/// folder is left alone. Errors are logged; the start goes on.
fn recover_leftovers(runs: &Path) {
    let Ok(entries) = std::fs::read_dir(runs) else {
        return;
    };
    for run in entries.flatten().map(|e| e.path()) {
        if !run.is_dir() || !is_run(&run) || !hotwash_writer::has_parts(&run) {
            continue;
        }
        if hotwash_writer::is_live(&run) {
            eprintln!(
                "[hotwash] {} is live (another writer), not recovered",
                run.display()
            );
            continue;
        }
        match hotwash_writer::recover(&run) {
            Ok(()) => eprintln!("[hotwash] recovered {}", run.display()),
            Err(e) => eprintln!("[hotwash] could not recover {}: {e}", run.display()),
        }
    }
}

/// Starts recording `<runs>/<run_id>/`: the run's folder. A run still open (its mission was
/// left without `Ended` or `MPEnded`: `#restart`, `#missions`, a vote) is ended first with the
/// reason `abandoned`, its parts merged.
///
/// # Errors
/// A bad run id or meta, a folder that exists or cannot be written.
pub fn start(
    slot: &mut Option<Recorder>,
    run_id: &str,
    runs: &Path,
    meta: &str,
) -> Result<String, String> {
    if let Some(old) = slot.take() {
        let id = old.run_id().to_owned();
        match old.stop(EndReason::Abandoned) {
            Ok(dir) => eprintln!(
                "[hotwash] {id}: abandoned (a new start), merged to {}",
                dir.display()
            ),
            Err(e) => eprintln!("[hotwash] {id}: abandoned (a new start), stop failed: {e}"),
        }
    }
    if !run_id_ok(run_id) {
        return Err(format!("run id {run_id:?} is not a folder name"));
    }
    let (meta, rule, opts, t0) = read_meta(meta)?;
    recover_leftovers(runs);
    let rec = Recorder::start(&Start {
        runs,
        run_id,
        meta,
        rule,
        opts,
        t0,
    })?;
    let dir = rec.dir().display().to_string();
    *slot = Some(rec);
    Ok(dir)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ColumnRaw {
    name: String,
    #[serde(rename = "type")]
    ty: String,
    #[serde(default)]
    nullable: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TableRaw {
    name: String,
    #[serde(default)]
    plugin: Option<String>,
    version: String,
    columns: Vec<ColumnRaw>,
    #[serde(default = "yes")]
    timed: bool,
}

const fn yes() -> bool {
    true
}

fn ty(name: &str) -> Result<Ty, String> {
    Ok(match name {
        "I64" => Ty::I64,
        "U32" => Ty::U32,
        "F32" => Ty::F32,
        "F64" => Ty::F64,
        "Bool" => Ty::Bool,
        "Str" => Ty::Str,
        "ListF32" => Ty::ListF32,
        "ListU32" => Ty::ListU32,
        "Json" => Ty::Json,
        other => return Err(format!("column type {other:?}")),
    })
}

/// A table definition from `register`'s JSON (`docs/format.md`, push batch section).
///
/// # Errors
/// JSON that is not a table definition.
pub fn table_def(text: &str) -> Result<TableDef, String> {
    let raw: TableRaw = serde_json::from_str(text).map_err(|e| format!("table: {e}"))?;
    let plugin = raw.plugin.unwrap_or_else(|| {
        raw.name
            .split_once('.')
            .map_or_else(String::new, |(p, _)| p.to_owned())
    });
    let version: Version = raw.version.parse().map_err(|e| format!("table: {e}"))?;
    let columns = raw
        .columns
        .into_iter()
        .map(|c| {
            Ok(Column {
                name: c.name,
                ty: ty(&c.ty)?,
                nullable: c.nullable,
            })
        })
        .collect::<Result<_, String>>()?;
    Ok(TableDef {
        name: raw.name,
        plugin,
        version,
        columns,
        timed: raw.timed,
    })
}

#[allow(clippy::needless_pass_by_value)]
fn cmd_start(ctx: Context, run_id: String, dir: String, meta: String) -> Result<String, String> {
    guarded(|| {
        let runs = runs_dir(&dir, std::env::var(RUNS_ENV).ok().as_deref());
        start(&mut *state(&ctx)?, &run_id, &runs, &meta)
    })
}

/// The table's id for the batches' plugin records.
#[allow(clippy::needless_pass_by_value)]
fn cmd_register(ctx: Context, def: String) -> Result<String, String> {
    guarded(|| {
        let def = table_def(&def)?;
        let guard = state(&ctx)?;
        let rec = guard.as_ref().ok_or("not recording")?;
        rec.register(def).map(|id| id.to_string())
    })
}

/// `""` queued, `"full"` dropped (counted).
#[allow(clippy::needless_pass_by_value)]
fn cmd_push(ctx: Context, batch: String) -> Result<String, String> {
    guarded(|| {
        let guard = state(&ctx)?;
        let rec = guard.as_ref().ok_or("not recording")?;
        queued(rec.push(batch))
    })
}

fn queued(push: Push) -> Result<String, String> {
    match push {
        Push::Queued => Ok(String::new()),
        Push::Full => Ok("full".into()),
        Push::Closed => Err("the writer stopped (see the server log)".into()),
    }
}

/// A client's message with its machine and the mission time it arrived; answers as `push`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "arma-rs hands a command its arguments by value"
)]
fn cmd_client(
    ctx: Context,
    machine: String,
    arrived: String,
    message: String,
) -> Result<String, String> {
    guarded(|| {
        let machine = machine
            .parse()
            .map_err(|_| format!("machine {machine:?} is not an id"))?;
        let arrived = arrived
            .parse()
            .map_err(|_| format!("time {arrived:?} is not ms"))?;
        let guard = state(&ctx)?;
        let rec = guard.as_ref().ok_or("not recording")?;
        queued(rec.client(machine, arrived, message))
    })
}

/// `{run, dir, t0}` of the run, for native plugins.
#[expect(
    clippy::needless_pass_by_value,
    reason = "arma-rs hands a command its Context by value"
)]
fn cmd_run(ctx: Context) -> Result<String, String> {
    guarded(|| {
        let guard = state(&ctx)?;
        let rec = guard.as_ref().ok_or("not recording")?;
        Ok(serde_json::json!({
            "run": rec.run_id(),
            "dir": rec.dir().display().to_string(),
            "t0": rec.t0(),
        })
        .to_string())
    })
}

/// Ends the run (`""` or `"stop"`, `"mission end"`) once `finish` is done: the run's folder,
/// `""` when nothing was recording.
#[allow(clippy::needless_pass_by_value)]
fn cmd_stop(ctx: Context, reason: String) -> Result<String, String> {
    guarded(|| {
        let reason = match reason.trim() {
            "" | "stop" => EndReason::Stop,
            "mission end" => EndReason::MissionEnd,
            other => return Err(format!("unknown end reason {other:?}")),
        };
        // Out of the lock first: the merge may take a while.
        let rec = state(&ctx)?.take();
        rec.map_or_else(
            || Ok(String::new()),
            |r| r.stop(reason).map(|p| p.display().to_string()),
        )
    })
}

/// The run's counts as JSON; `{"recording": false}` when idle.
#[expect(
    clippy::needless_pass_by_value,
    reason = "arma-rs hands a command its Context by value"
)]
fn cmd_status(ctx: Context) -> Result<String, String> {
    guarded(|| {
        let guard = state(&ctx)?;
        Ok(guard
            .as_ref()
            .map_or_else(|| serde_json::json!({"recording": false}), Recorder::status)
            .to_string())
    })
}

/// Adds the commands to an extension builder.
#[must_use]
pub fn add(b: arma_rs::ExtensionBuilder) -> arma_rs::ExtensionBuilder {
    b.state(State::new(None))
        .command("start", cmd_start)
        .command("register", cmd_register)
        .command("push", cmd_push)
        .command("client", cmd_client)
        .command("run", cmd_run)
        .command("stop", cmd_stop)
        .command("status", cmd_status)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_reads_unix_seconds_as_a_calendar_date() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(utc(1_793_455_387), "2026-10-31T14:03:07Z");
        assert_eq!(utc(4_107_542_399), "2100-02-28T23:59:59Z");
    }

    #[test]
    fn the_runs_folder_is_the_argument_then_the_environment_then_the_working_directory() {
        // Absolute on both systems ("/runs/a" has no drive on Windows, so it is relative there).
        let a = std::env::temp_dir().join("runs").join("a");
        let b = std::env::temp_dir().join("runs").join("b");
        let (a_s, b_s) = (a.to_str().unwrap(), b.to_str().unwrap());
        assert_eq!(runs_dir(a_s, Some(b_s)), a);
        assert_eq!(runs_dir("", Some(b_s)), b);
        let here = std::env::current_dir().unwrap().join("hotwash-runs");
        assert_eq!(runs_dir(" ", Some(" ")), here);
        assert_eq!(runs_dir("", None), here);
    }

    #[test]
    fn a_run_id_must_be_a_plain_folder_name() {
        assert!(run_id_ok("probe-2026_10.31"));
        for bad in ["", "..", ".hidden", "a/b", "a\\b", "a b"] {
            assert!(!run_id_ok(bad), "{bad:?}");
        }
    }

    #[test]
    fn the_meta_fills_the_rules_defaults_into_the_settings() {
        let (meta, rule, opts, t0) =
            read_meta(r#"{"mission":"m","world":"VR","t":"1234567","settings":{"gap_s":5}}"#)
                .unwrap();
        assert_eq!(t0, 1_234_567);
        assert_eq!(rule.gap_s, 5.0);
        assert_eq!(rule.dev_m, 1.0);
        assert_eq!(opts.part_ms, 60_000);
        assert_eq!(meta.settings["turn_deg"], 20.0);
        assert_eq!(meta.tags, serde_json::json!({}));
        assert!(
            read_meta(r#"{"mission":"m","world":"VR","t":1,"settings":{"dev_m":-1}}"#).is_err()
        );
        assert!(read_meta(r#"{"mission":"m","world":"VR","t":"soon"}"#).is_err());
    }

    #[test]
    fn a_malformed_world_version_does_not_stop_a_run() {
        let read = |more: &str| {
            let text = format!(r#"{{"mission":"m","world":"VR","t":1{more}}}"#);
            read_meta(&text).unwrap().0.world_version
        };
        let version = "0123456789".repeat(4);
        let known = read(&format!(r#","world_version":"{version}""#));
        assert_eq!(known.unwrap().to_string(), version);
        for more in [
            "",
            r#","world_version":"""#,
            r#","world_version":"x""#,
            r#","world_version":1"#,
        ] {
            assert_eq!(read(more), None, "{more}");
        }
    }

    #[test]
    fn a_table_definition_reads_from_json() {
        let d = table_def(
            r#"{"name":"ace.wound","version":"1.2","columns":[{"name":"t","type":"I64"},{"name":"part","type":"Str","nullable":true}]}"#,
        )
        .unwrap();
        assert_eq!(
            (d.plugin.as_str(), d.version.minor, d.timed),
            ("ace", 2, true)
        );
        assert_eq!(d.columns[1].ty, Ty::Str);
        assert!(d.columns[1].nullable && !d.columns[0].nullable);
        assert!(table_def(
            r#"{"name":"a.b","version":"1.0","columns":[{"name":"t","type":"Int"}]}"#
        )
        .is_err());
    }
}
