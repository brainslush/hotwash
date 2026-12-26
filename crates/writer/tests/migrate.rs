//! The one-time rename of the part metadata keys `aar.*` to `hotwash.*`.
#![expect(
    clippy::unwrap_used,
    reason = "test helpers: a failure fails the test; short names follow the rows they build"
)]

use std::fs::File;
use std::path::Path;
use std::sync::Arc;

use arrow_array::{Int64Array, RecordBatch};
use arrow_schema::{DataType, Field, Schema};
use hotwash_writer::rename_legacy_keys;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::arrow::ArrowWriter;
use parquet::file::metadata::KeyValue;
use parquet::file::properties::WriterProperties;

fn write_legacy(path: &Path) {
    let schema = Arc::new(Schema::new(vec![Field::new("t", DataType::Int64, false)]));
    let batch = RecordBatch::try_new(
        schema.clone(),
        vec![Arc::new(Int64Array::from_iter_values(0..ROWS))],
    )
    .unwrap();
    let kv = ["format", "plugin", "plugin_version", "span"]
        .into_iter()
        .zip(["1.0", "core", "1.0", "0-60000"])
        .map(|(k, v)| KeyValue::new(format!("aar.{k}"), v.to_owned()))
        .collect();
    let props = WriterProperties::builder()
        .set_key_value_metadata(Some(kv))
        .set_max_row_group_row_count(Some(131_072))
        .build();
    let mut w = ArrowWriter::try_new(File::create(path).unwrap(), schema, Some(props)).unwrap();
    w.write(&batch).unwrap();
    w.close().unwrap();
}

/// The recorder's files: rows enough for two row groups of the writer's size.
const ROWS: i64 = 200_000;

fn read(path: &Path) -> (Vec<i64>, Vec<(String, String)>, usize) {
    let b = ParquetRecordBatchReaderBuilder::try_new(File::open(path).unwrap()).unwrap();
    let groups = b.metadata().num_row_groups();
    let kv = b
        .metadata()
        .file_metadata()
        .key_value_metadata()
        .into_iter()
        .flatten()
        .filter(|e| !e.key.starts_with("ARROW"))
        .map(|e| (e.key.clone(), e.value.clone().unwrap_or_default()))
        .collect();
    let t = b
        .build()
        .unwrap()
        .flat_map(|r| {
            let r = r.unwrap();
            r.column(0)
                .as_any()
                .downcast_ref::<Int64Array>()
                .unwrap()
                .values()
                .to_vec()
        })
        .collect();
    (t, kv, groups)
}

#[test]
fn legacy_keys_are_renamed_and_the_rows_kept() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("core.s")).unwrap();
    write_legacy(&dir.path().join("core.kill.parquet"));
    write_legacy(&dir.path().join("core.s").join("part-0001.parquet"));

    assert_eq!(rename_legacy_keys(dir.path()).unwrap(), 2);

    for f in ["core.kill.parquet", "core.s/part-0001.parquet"] {
        let (t, kv, groups) = read(&dir.path().join(f));
        assert_eq!(t, (0..ROWS).collect::<Vec<_>>(), "{f}");
        assert_eq!(groups, 2, "{f}: the writer's row-group size is kept");
        assert_eq!(
            kv,
            vec![
                ("hotwash.format".to_owned(), "1.0".to_owned()),
                ("hotwash.plugin".to_owned(), "core".to_owned()),
                ("hotwash.plugin_version".to_owned(), "1.0".to_owned()),
                ("hotwash.span".to_owned(), "0-60000".to_owned()),
            ],
            "{f}"
        );
    }
    assert_eq!(
        rename_legacy_keys(dir.path()).unwrap(),
        0,
        "a second run changes nothing"
    );
}
