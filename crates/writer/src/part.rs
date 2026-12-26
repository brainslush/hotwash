//! One open part of one table, and writing Parquet files.

use std::fs::File;
use std::path::{Path, PathBuf};

use arrow_array::{Int64Array, RecordBatch, UInt32Array};
use arrow_schema::SchemaRef;
use arrow_select::concat::concat_batches;
use arrow_select::take::take_record_batch;
use hotwash_format::{TableDef, FORMAT_VERSION};
use parquet::arrow::ArrowWriter;
use parquet::basic::{Compression, ZstdLevel};
use parquet::file::metadata::KeyValue;
use parquet::file::properties::WriterProperties;

use crate::value::{ColBuilder, Value};
use crate::WriteError;

/// The metadata every file carries (`hotwash.*` keys).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileMeta {
    pub plugin: String,
    pub plugin_version: String,
    /// `[from, to)` in ms.
    pub span: (i64, i64),
}

impl FileMeta {
    fn key_values(&self) -> Vec<KeyValue> {
        vec![
            KeyValue::new("hotwash.format".to_owned(), FORMAT_VERSION.to_string()),
            KeyValue::new("hotwash.plugin".to_owned(), self.plugin.clone()),
            KeyValue::new(
                "hotwash.plugin_version".to_owned(),
                self.plugin_version.clone(),
            ),
            KeyValue::new(
                "hotwash.span".to_owned(),
                format!("{}-{}", self.span.0, self.span.1),
            ),
        ]
    }

    /// Reads the keys back from a file's key-value metadata.
    pub(crate) fn from_key_values(
        path: &Path,
        kv: Option<&Vec<KeyValue>>,
    ) -> Result<Self, WriteError> {
        let get = |k: &str| {
            kv.and_then(|kv| kv.iter().find(|e| e.key == k))
                .and_then(|e| e.value.clone())
                .ok_or_else(|| WriteError::Corrupt(path.to_owned(), format!("no {k}")))
        };
        let span = get("hotwash.span")?;
        let bad = || WriteError::Corrupt(path.to_owned(), format!("hotwash.span {span:?}"));
        // the span's numbers may be negative, so split at the '-' after the first character
        let cut = span
            .char_indices()
            .skip(1)
            .find(|&(_, c)| c == '-')
            .map(|(i, _)| i)
            .ok_or_else(bad)?;
        let from = span[..cut].parse().map_err(|_| bad())?;
        let to = span[cut + 1..].parse().map_err(|_| bad())?;
        Ok(Self {
            plugin: get("hotwash.plugin")?,
            plugin_version: get("hotwash.plugin_version")?,
            span: (from, to),
        })
    }
}

/// The path of part `k` of a table.
pub(crate) fn part_path(run_dir: &Path, table: &str, k: u32) -> PathBuf {
    run_dir.join(table).join(format!("part-{k:04}.parquet"))
}

/// Rows per row group. The merged file is flushed a group at a time, so the writer holds at
/// most one group of a table in memory.
pub(crate) const ROW_GROUP: usize = 131_072;

/// Writes batches to `path` (through a `.tmp` file renamed at the end, so a reader or a
/// recovery never sees half a file).
pub(crate) fn write_file<I>(
    path: &Path,
    schema: SchemaRef,
    meta: &FileMeta,
    batches: I,
) -> Result<(), WriteError>
where
    I: IntoIterator<Item = Result<RecordBatch, WriteError>>,
{
    let tmp = tmp_path(path);
    let mut w = arrow_writer(&tmp, schema, meta)?;
    for b in batches {
        w.write(&b?)?;
    }
    w.close()?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// A zstd Parquet writer with the `hotwash.*` metadata.
pub(crate) fn arrow_writer(
    path: &Path,
    schema: SchemaRef,
    meta: &FileMeta,
) -> Result<ArrowWriter<File>, WriteError> {
    let props = WriterProperties::builder()
        .set_compression(Compression::ZSTD(ZstdLevel::default()))
        .set_max_row_group_row_count(Some(ROW_GROUP))
        .set_key_value_metadata(Some(meta.key_values()))
        .build();
    Ok(ArrowWriter::try_new(
        File::create(path)?,
        schema,
        Some(props),
    )?)
}

pub(crate) fn tmp_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".tmp");
    PathBuf::from(s)
}

/// The rows of one table in one part, in Arrow builders.
pub(crate) struct Part {
    cols: Vec<ColBuilder>,
    /// The `t` of every row, `done`'s rows first.
    ts: Vec<i64>,
    /// Rows already taken out of the builders by a write that failed, kept for the retry.
    done: Option<RecordBatch>,
}

impl Part {
    pub(crate) fn new(def: &TableDef) -> Self {
        Self {
            cols: def.columns.iter().map(|c| ColBuilder::new(c.ty)).collect(),
            ts: Vec::new(),
            done: None,
        }
    }

    /// Appends a checked row; `t` is its first value.
    pub(crate) fn push(&mut self, t: i64, row: Vec<Value>) {
        self.ts.push(t);
        for (b, v) in self.cols.iter_mut().zip(row) {
            b.append(v);
        }
    }

    /// The rows as one batch, stably sorted by `t`. The part keeps them, so it can be written
    /// again when the write fails; drop it only once the write succeeded.
    pub(crate) fn batch(&mut self, schema: &SchemaRef) -> Result<RecordBatch, WriteError> {
        let cols = self.cols.iter_mut().map(ColBuilder::finish).collect();
        let new = RecordBatch::try_new(schema.clone(), cols)?;
        let all = match self.done.take() {
            Some(old) => concat_batches(schema, [&old, &new])?,
            None => new,
        };
        self.done = Some(all.clone());
        if self.ts.is_sorted() {
            return Ok(all);
        }
        let mut idx: Vec<u32> = (0..u32::try_from(self.ts.len()).unwrap_or(u32::MAX)).collect();
        idx.sort_by_key(|&i| self.ts[i as usize]); // stable
        Ok(take_record_batch(&all, &UInt32Array::from(idx))?)
    }
}

/// The `t` column of a batch.
pub(crate) fn t_column(b: &RecordBatch) -> Option<&Int64Array> {
    b.column(0).as_any().downcast_ref::<Int64Array>()
}
