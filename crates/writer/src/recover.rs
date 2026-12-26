//! Recovering a run a crash left as parts: merge them, end it with `crash`.

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;
use std::sync::Arc;

use arrow_array::{new_null_array, ArrayRef, Int64Array, RecordBatch, StringArray};
use hotwash_format::{core_tables, FORMAT_VERSION};

use crate::merge::{is_table_dir, list_parts, merge_table, Merged, Tmp};
use crate::part::{part_path, write_file, FileMeta};
use crate::{set_plugins, WriteError, END};

/// The lock file of a run.
const LOCK: &str = "run.lock";

/// Opens (creates) `run_dir/run.lock` and locks it: `None` when another handle holds it. A
/// file system without locks counts as unlocked.
pub(crate) fn lock(run_dir: &Path) -> Result<Option<File>, WriteError> {
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(run_dir.join(LOCK))?;
    match f.try_lock() {
        Ok(()) | Err(TryLockError::Error(_)) => Ok(Some(f)),
        Err(TryLockError::WouldBlock) => Ok(None),
    }
}

/// Releases a run's lock and removes the file.
pub(crate) fn unlock(run_dir: &Path, lock: File) {
    drop(lock);
    let _ = std::fs::remove_file(run_dir.join(LOCK));
}

/// Whether a writer (of this process or another) holds `run_dir`'s `run.lock`: the run is
/// live, being written. A run without the file, or whose lock is free (its writer is gone),
/// is not.
#[must_use]
pub fn is_live(run_dir: &Path) -> bool {
    let Ok(f) = OpenOptions::new()
        .read(true)
        .write(true)
        .open(run_dir.join(LOCK))
    else {
        return false;
    };
    matches!(f.try_lock(), Err(TryLockError::WouldBlock))
}

/// Whether `run_dir` has a table folder with part files left (a crash, or a finish that
/// stopped before every merge).
#[must_use]
pub fn has_parts(run_dir: &Path) -> bool {
    std::fs::read_dir(run_dir).is_ok_and(|es| {
        es.flatten()
            .any(|e| e.file_type().is_ok_and(|t| t.is_dir()) && is_table_dir(&e.path()))
    })
}

/// Merges the leftover parts of `run_dir` and, unless the run has an end already, writes a
/// `core.end` row with reason `crash` at the last `t` seen. The schemas come from the part
/// files themselves. Only folders holding part files are tables; only the writer's own files
/// (parts and their temp files) are removed, a folder only once it is empty.
///
/// The run's `run.lock` is held while it works and removed at the end; a run whose lock
/// another writer holds is refused ([`WriteError::Live`]).
///
/// # Errors
/// [`WriteError::Live`] for a live run, [`WriteError`] on a file that cannot be read or
/// written.
pub fn recover(run_dir: &Path) -> Result<(), WriteError> {
    let lock = lock(run_dir)?.ok_or_else(|| WriteError::Live(run_dir.to_owned()))?;
    recover_locked(run_dir)?;
    unlock(run_dir, lock);
    Ok(())
}

fn recover_locked(run_dir: &Path) -> Result<(), WriteError> {
    let tables = table_dirs(run_dir)?;
    let mut plugins = BTreeMap::new();
    let mut last_t: Option<i64> = None;
    for t in tables.iter().filter(|t| *t != END) {
        if let Some(m) = merge_table(run_dir, t, Tmp::Remove)? {
            add(&mut plugins, &mut last_t, &m);
        }
    }
    let end_dir = run_dir.join(END);
    let has_end = run_dir.join(format!("{END}.parquet")).exists()
        || (end_dir.is_dir() && !list_parts(&end_dir)?.is_empty());
    if !has_end {
        write_crash_end(run_dir, last_t.unwrap_or(0))?;
    }
    if let Some(m) = merge_table(run_dir, END, Tmp::Remove)? {
        add(&mut plugins, &mut last_t, &m);
    }
    let plugins: Vec<(String, String)> = plugins.into_iter().collect();
    if run_dir.join("run.json").exists() {
        set_plugins(run_dir, &plugins, true)?;
    }
    Ok(())
}

/// The names of the run's table folders (those holding part files), sorted.
pub(crate) fn table_dirs(run_dir: &Path) -> Result<Vec<String>, WriteError> {
    let mut tables = Vec::new();
    for e in std::fs::read_dir(run_dir)? {
        let e = e?;
        if e.file_type()?.is_dir() && is_table_dir(&e.path()) {
            if let Some(name) = e.file_name().to_str() {
                tables.push(name.to_owned());
            }
        }
    }
    tables.sort();
    Ok(tables)
}

/// Notes a plugin's version, keeping the highest seen.
pub(crate) fn note_plugin(plugins: &mut BTreeMap<String, String>, plugin: &str, version: &str) {
    let v = plugins
        .entry(plugin.to_owned())
        .or_insert_with(|| version.to_owned());
    if version_key(version) > version_key(v) {
        version.clone_into(v);
    }
}

fn add(plugins: &mut BTreeMap<String, String>, last_t: &mut Option<i64>, m: &Merged) {
    note_plugin(plugins, &m.meta.plugin, &m.meta.plugin_version);
    *last_t = (*last_t).max(m.last_t);
}

fn version_key(v: &str) -> (u32, u32) {
    let (a, b) = v.split_once('.').unwrap_or((v, "0"));
    (a.parse().unwrap_or(0), b.parse().unwrap_or(0))
}

fn write_crash_end(run_dir: &Path, t: i64) -> Result<(), WriteError> {
    let def = core_tables()
        .into_iter()
        .find(|d| d.name == END)
        .ok_or_else(|| WriteError::Row("no core.end table".into()))?;
    let schema = def.arrow_schema();
    let cols: Vec<ArrayRef> = def
        .columns
        .iter()
        .map(|c| -> ArrayRef {
            match c.name.as_str() {
                "t" => Arc::new(Int64Array::from(vec![t])),
                "reason" => Arc::new(StringArray::from(vec!["crash"])),
                _ => new_null_array(&c.ty.data_type(), 1),
            }
        })
        .collect();
    let batch = RecordBatch::try_new(schema.clone(), cols)?;
    let path = part_path(run_dir, END, 1);
    std::fs::create_dir_all(run_dir.join(END))?;
    let meta = FileMeta {
        plugin: "core".into(),
        plugin_version: FORMAT_VERSION.to_string(),
        span: (t, t + 1),
    };
    write_file(&path, schema, &meta, [Ok(batch)])
}
