//! Merging a table's parts into `<run>/<table>.parquet`: a k-way merge of the parts (each is
//! sorted by `t` when written), so only one batch per part is in memory at a time.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::fs::File;
use std::path::{Path, PathBuf};

use arrow_array::{Array, Int64Array, RecordBatch};
use arrow_schema::SchemaRef;
use arrow_select::interleave::interleave_record_batch;
use parquet::arrow::arrow_reader::{ParquetRecordBatchReader, ParquetRecordBatchReaderBuilder};
use parquet::file::statistics::Statistics;

use crate::part::{arrow_writer, t_column, tmp_path, FileMeta};
use crate::WriteError;

/// Rows per batch written to the merged file.
const CHUNK: usize = 8192;

/// Rows per batch read from a part. Small, because a batch of every part is in memory at once
/// (about 180 parts for a 3 h run).
const READ_CHUNK: usize = 512;

/// What a merge found: the table's metadata and its last `t`.
#[derive(Debug, Clone)]
pub(crate) struct Merged {
    pub meta: FileMeta,
    pub last_t: Option<i64>,
}

/// The part number of a `part-NNNN.parquet` file name.
fn part_number(name: &str) -> Option<u32> {
    name.strip_prefix("part-")
        .and_then(|n| n.strip_suffix(".parquet"))
        .and_then(|n| n.parse::<u32>().ok())
}

/// Whether a file name is the writer's: a part or a part's temp file.
fn is_writers(name: &str) -> bool {
    part_number(name.strip_suffix(".tmp").unwrap_or(name)).is_some()
}

/// The part files of a table's folder, by part number. Touches nothing.
pub(crate) fn list_parts(dir: &Path) -> Result<Vec<(u32, PathBuf)>, WriteError> {
    let mut parts = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        if !e.file_type()?.is_file() {
            continue;
        }
        let p = e.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        if let Some(k) = part_number(name) {
            parts.push((k, p));
        }
    }
    parts.sort_by_key(|&(k, _)| k);
    Ok(parts)
}

/// Removes the writer's leftover part temp files (`part-NNNN.parquet.tmp`) of a table's folder,
/// best effort (Windows refuses to delete a file still open).
fn remove_tmps(dir: &Path) -> Result<(), WriteError> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let name = e.file_name();
        let name = name.to_str().unwrap_or_default();
        if e.file_type()?.is_file()
            && Path::new(name).extension().is_some_and(|x| x == "tmp")
            && is_writers(name)
        {
            let _ = std::fs::remove_file(e.path());
        }
    }
    Ok(())
}

/// Whether a table folder's `.tmp` part files are removed: a crash's leftovers (the core's own
/// tables, recovery), or left alone (an attached plugin's tables at the core's finish: the
/// plugin may be writing them).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tmp {
    Remove,
    Keep,
}

/// Whether `dir` holds at least one part file (so is a table's folder).
pub(crate) fn is_table_dir(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|es| {
        es.flatten().any(|e| {
            e.file_type().is_ok_and(|t| t.is_file())
                && e.file_name().to_str().and_then(part_number).is_some()
        })
    })
}

/// Removes the parts a merge took (only those: a part renamed in meanwhile stays for the
/// next merge), then the folder if it is empty; anything else in it stays.
fn clear_table_dir(dir: &Path, taken: &[PathBuf]) -> Result<(), WriteError> {
    for p in taken {
        match std::fs::remove_file(p) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    if dir.is_dir() && std::fs::read_dir(dir)?.next().is_none() {
        std::fs::remove_dir(dir)?;
    }
    Ok(())
}

/// A part's reader, schema, metadata and smallest `t` (`i64::MIN` when the file has no
/// statistics for it, so that it is opened first).
fn open(path: &Path) -> Result<(ParquetRecordBatchReader, SchemaRef, FileMeta, i64), WriteError> {
    let b = ParquetRecordBatchReaderBuilder::try_new(File::open(path)?)?;
    let min_t = b
        .metadata()
        .row_groups()
        .iter()
        .map(|g| match g.column(0).statistics() {
            Some(Statistics::Int64(st)) => st.min_opt().copied().unwrap_or(i64::MIN),
            _ => i64::MIN,
        })
        .min()
        .unwrap_or(i64::MIN);
    let meta = FileMeta::from_key_values(path, b.metadata().file_metadata().key_value_metadata())?;
    let schema = b.schema().clone();
    Ok((b.with_batch_size(READ_CHUNK).build()?, schema, meta, min_t))
}

/// A part's metadata.
fn part_meta(path: &Path) -> Result<FileMeta, WriteError> {
    let b = ParquetRecordBatchReaderBuilder::try_new(File::open(path)?)?;
    FileMeta::from_key_values(path, b.metadata().file_metadata().key_value_metadata())
}

/// The last `t` and the metadata of an already merged file.
fn inspect(path: &Path) -> Result<Merged, WriteError> {
    let (reader, _, meta, _) = open(path)?;
    let mut last_t = None;
    for b in reader {
        let b = b?;
        if let Some(t) = t_column(&b).filter(|t| !t.is_empty()) {
            last_t = last_t.max(Some(t.value(t.len() - 1)));
        }
    }
    Ok(Merged { meta, last_t })
}

/// A part being read: its reader and its current batch with a cursor.
struct Src {
    reader: ParquetRecordBatchReader,
    /// (slot in the chunk's batches, the batch's `t`, position).
    cur: Option<(usize, Int64Array, usize)>,
}

impl Src {
    fn t(&self) -> Option<i64> {
        self.cur.as_ref().map(|(_, ts, i)| ts.value(*i))
    }

    /// Moves to the next row, loading the next non-empty batch into `batches` when needed.
    fn advance(&mut self, batches: &mut Vec<RecordBatch>, first: bool) -> Result<(), WriteError> {
        if !first {
            if let Some((_, ts, i)) = &mut self.cur {
                *i += 1;
                if *i < ts.len() {
                    return Ok(());
                }
            }
        }
        self.cur = None;
        for b in self.reader.by_ref() {
            let b = b?;
            if b.num_rows() == 0 {
                continue;
            }
            let ts = t_column(&b)
                .ok_or_else(|| WriteError::Row("first column is not an I64 t".into()))?
                .clone();
            batches.push(b);
            self.cur = Some((batches.len() - 1, ts, 0));
            break;
        }
        Ok(())
    }
}

/// Merges `<run>/<table>/` into `<run>/<table>.parquet` (rows stably sorted by `t`, parts
/// taken in span order) and removes the parts it took, the folder once empty. Returns `None`
/// when there is nothing.
pub(crate) fn merge_table(
    run_dir: &Path,
    table: &str,
    tmp: Tmp,
) -> Result<Option<Merged>, WriteError> {
    let dir = run_dir.join(table);
    let parts = if dir.is_dir() {
        if tmp == Tmp::Remove {
            remove_tmps(&dir)?;
        }
        list_parts(&dir)?
    } else {
        Vec::new()
    };
    merge_listed(run_dir, table, parts)
}

/// [`merge_table`] of the parts listed (a part written after the listing is not touched).
fn merge_listed(
    run_dir: &Path,
    table: &str,
    mut parts: Vec<(u32, PathBuf)>,
) -> Result<Option<Merged>, WriteError> {
    let dir = run_dir.join(table);
    let out = run_dir.join(format!("{table}.parquet"));
    let taken: Vec<PathBuf> = parts.iter().map(|(_, p)| p.clone()).collect();
    if out.exists() {
        // Parts beside a merged file: those inside its span were merged into it before a crash
        // (the rename is atomic, so the file is whole); those from its end on are an attached
        // plugin's, written after the core's finish (docs/plugins.md), and merged into it now.
        let had = inspect(&out)?;
        let mut late = Vec::new();
        for (k, p) in parts {
            if part_meta(&p)?.span.0 >= had.meta.span.1 {
                late.push((k, p));
            }
        }
        if late.is_empty() {
            clear_table_dir(&dir, &taken)?;
            return Ok(Some(had));
        }
        late.insert(0, (0, out.clone()));
        parts = late;
    }
    if parts.is_empty() {
        clear_table_dir(&dir, &taken)?;
        return Ok(None);
    }
    let mut batches: Vec<RecordBatch> = Vec::new();
    let mut schema = None;
    let mut meta: Option<FileMeta> = None;
    // (smallest t, part index): a part is opened only when the merge reaches its smallest t, so
    // only the parts that overlap in time are open at once (a part overlaps the next one only by
    // its late rows), not all 180 of a 3 h run.
    let mut pending: Vec<(i64, usize)> = Vec::with_capacity(parts.len());
    for (i, (_, p)) in parts.iter().enumerate() {
        let (_, s, m, min_t) = open(p)?;
        schema.get_or_insert(s);
        meta = Some(match meta {
            None => m,
            Some(mut a) => {
                a.span = (a.span.0.min(m.span.0), a.span.1.max(m.span.1));
                a
            }
        });
        pending.push((min_t, i));
    }
    let (Some(schema), Some(meta)) = (schema, meta) else {
        return Ok(None);
    };
    pending.sort_unstable();
    let mut next = 0;
    let mut srcs: Vec<Option<Src>> = (0..parts.len()).map(|_| None).collect();
    let mut heap: BinaryHeap<Reverse<(i64, usize)>> = BinaryHeap::new();
    let mut last_t = None;
    let mut idx: Vec<(usize, usize)> = Vec::with_capacity(CHUNK);
    let mut writer = MergedWriter::new(&out, schema.clone(), &meta)?;
    loop {
        // open every part whose smallest t is not above the next row to write
        while next < pending.len()
            && heap
                .peek()
                .is_none_or(|Reverse((t, _))| pending[next].0 <= *t)
        {
            let i = pending[next].1;
            next += 1;
            let (reader, ..) = open(&parts[i].1)?;
            let mut src = Src { reader, cur: None };
            src.advance(&mut batches, true)?;
            if let Some(t) = src.t() {
                heap.push(Reverse((t, i)));
                srcs[i] = Some(src);
            }
        }
        let Some(Reverse((t, i))) = heap.pop() else {
            break;
        };
        last_t = Some(t);
        #[expect(clippy::expect_used, reason = "the heap only holds open parts")]
        let src = srcs[i].as_mut().expect("a part in the heap is open");
        if let Some((slot, _, pos)) = &src.cur {
            idx.push((*slot, *pos));
        }
        src.advance(&mut batches, false)?;
        if let Some(t) = src.t() {
            heap.push(Reverse((t, i)));
        } else {
            srcs[i] = None;
        }
        let done = heap.is_empty() && next == pending.len();
        if idx.len() >= CHUNK || done {
            let refs: Vec<&RecordBatch> = batches.iter().collect();
            writer.write(&interleave_record_batch(&refs, &idx)?)?;
            idx.clear();
            // keep only the batches the parts still read from
            let mut kept = Vec::new();
            for s in srcs.iter_mut().flatten() {
                if let Some((slot, _, _)) = &mut s.cur {
                    kept.push(batches[*slot].clone());
                    *slot = kept.len() - 1;
                }
            }
            batches = kept;
        }
    }
    // Every part's reader closed before its file is removed (Windows refuses to delete an open
    // file); the exhausted ones are `None` already, this makes it hold for all.
    drop(srcs);
    writer.close()?;
    clear_table_dir(&dir, &taken)?;
    Ok(Some(Merged { meta, last_t }))
}

/// The merged file, written to `.tmp` and renamed when closed.
struct MergedWriter {
    w: parquet::arrow::ArrowWriter<File>,
    tmp: PathBuf,
    out: PathBuf,
}

impl MergedWriter {
    fn new(out: &Path, schema: SchemaRef, meta: &FileMeta) -> Result<Self, WriteError> {
        let tmp = tmp_path(out);
        let w = arrow_writer(&tmp, schema, meta)?;
        Ok(Self {
            w,
            tmp,
            out: out.to_owned(),
        })
    }

    fn write(&mut self, b: &RecordBatch) -> Result<(), WriteError> {
        Ok(self.w.write(b)?)
    }

    fn close(self) -> Result<(), WriteError> {
        self.w.close()?;
        std::fs::rename(&self.tmp, &self.out)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EndReason, RunMeta, RunWriter, Value, WriterOpts};
    use hotwash_format::{Column, TableDef, Ty, Version};

    #[test]
    fn a_part_renamed_in_during_a_merge_is_kept_for_the_next() {
        let tmp = tempfile::tempdir().unwrap();
        let meta = RunMeta {
            mission: "m".into(),
            world: "VR".into(),
            world_version: None,
            started_utc: "2026-11-28T00:00:00Z".into(),
            t0: 0,
            tags: serde_json::json!({}),
            settings: serde_json::json!({}),
        };
        let core = RunWriter::create(tmp.path(), "r", &meta, WriterOpts::default()).unwrap();
        let dir = core.dir().to_owned();
        let v = Version { major: 1, minor: 0 };
        let mut d = RunWriter::attach(&dir, "demo", v).unwrap();
        let p = d
            .register(TableDef {
                name: "demo.ping".into(),
                plugin: "demo".into(),
                version: v,
                columns: vec![Column {
                    name: "t".into(),
                    ty: Ty::I64,
                    nullable: false,
                }],
                timed: true,
            })
            .unwrap();
        d.push(p, vec![Value::I64(1_000)]).unwrap();
        d.tick(80_000).unwrap();
        let listed = list_parts(&dir.join("demo.ping")).unwrap();
        // the plugin's next part lands after the listing, before the merge removes the parts
        d.push(p, vec![Value::I64(90_000)]).unwrap();
        d.finish(EndReason::Stop).unwrap();
        merge_listed(&dir, "demo.ping", listed).unwrap();
        assert!(dir.join("demo.ping/part-0002.parquet").exists());
        assert!(!dir.join("demo.ping/part-0001.parquet").exists());
        let m = merge_table(&dir, "demo.ping", Tmp::Remove)
            .unwrap()
            .unwrap();
        assert_eq!(m.last_t, Some(90_000));
        assert!(!dir.join("demo.ping").exists());
    }
}
