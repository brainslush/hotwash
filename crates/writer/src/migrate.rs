//! One-time conversions of runs written before a change of the file layout.

use std::fs::File;
use std::path::{Path, PathBuf};

use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::arrow::ArrowWriter;
use parquet::basic::{Compression, ZstdLevel};
use parquet::file::metadata::KeyValue;
use parquet::file::properties::WriterProperties;

use crate::part::{tmp_path, ROW_GROUP};
use crate::WriteError;

/// The prefix of the metadata keys before the rename to `hotwash.*`.
const LEGACY: &str = "aar.";

/// Renames the metadata keys `aar.*` to `hotwash.*` in every Parquet file under `run_dir`.
///
/// Rows and schemas stay as they are. Returns how many files were rewritten; files that
/// already carry the new keys are left alone, so a second call returns 0.
///
/// # Errors
/// A file that cannot be read or written.
pub fn rename_legacy_keys(run_dir: &Path) -> Result<usize, WriteError> {
    let mut n = 0;
    for path in parquet_files(run_dir)? {
        if rewrite(&path)? {
            n += 1;
        }
    }
    Ok(n)
}

fn parquet_files(dir: &Path) -> Result<Vec<PathBuf>, WriteError> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            out.extend(parquet_files(&path)?);
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("parquet"))
        {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

/// Rewrites one file with the keys renamed; `false` when it has no legacy key.
fn rewrite(path: &Path) -> Result<bool, WriteError> {
    let builder = ParquetRecordBatchReaderBuilder::try_new(File::open(path)?)?;
    let old = builder
        .metadata()
        .file_metadata()
        .key_value_metadata()
        .cloned()
        .unwrap_or_default();
    if !old.iter().any(|kv| kv.key.starts_with(LEGACY)) {
        return Ok(false);
    }
    let kv: Vec<KeyValue> = old
        .into_iter()
        .filter(|kv| !kv.key.starts_with("ARROW:"))
        .map(|kv| match kv.key.strip_prefix(LEGACY) {
            Some(rest) => KeyValue {
                key: format!("hotwash.{rest}"),
                value: kv.value,
            },
            None => kv,
        })
        .collect();
    let schema = builder.schema().clone();
    let props = WriterProperties::builder()
        .set_compression(Compression::ZSTD(ZstdLevel::default()))
        .set_key_value_metadata(Some(kv))
        .set_max_row_group_row_count(Some(ROW_GROUP))
        .build();
    let tmp = tmp_path(path);
    let mut w = ArrowWriter::try_new(File::create(&tmp)?, schema, Some(props))?;
    for batch in builder.build()? {
        w.write(&batch?)?;
    }
    w.close()?;
    std::fs::rename(&tmp, path)?;
    Ok(true)
}
