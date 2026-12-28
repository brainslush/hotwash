//! Reading the rows of a table.

use std::fs::File;
use std::ops::Range;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::Arc;

use arrow_array::cast::AsArray;
use arrow_array::types::Int64Type;
use arrow_array::{BooleanArray, RecordBatch, RecordBatchOptions};
use arrow_schema::{DataType, Field, Schema, SchemaRef};
use parquet::arrow::arrow_reader::{
    ArrowPredicateFn, ArrowReaderOptions, ParquetRecordBatchReaderBuilder, RowFilter,
};
use parquet::arrow::ProjectionMask;
use parquet::file::metadata::{PageIndexPolicy, RowGroupMetaData};
use parquet::file::statistics::Statistics;

use crate::StoreError;

/// Rows per batch.
const BATCH: usize = 8192;

/// Which rows and columns of a table to read.
#[derive(Clone)]
pub struct Cut<'a> {
    /// Only rows whose `t` is in it (its end is not); all rows without.
    pub time: Option<Range<i64>>,
    /// Whether to read the column of this name.
    pub keep: &'a dyn Fn(&str) -> bool,
    /// Refuse more than this many bytes of rows in memory.
    pub max_bytes: usize,
}

impl std::fmt::Debug for Cut<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cut")
            .field("time", &self.time)
            .field("max_bytes", &self.max_bytes)
            .finish_non_exhaustive()
    }
}

/// Reads a Parquet file. The library panics on some damaged ones; that is an error here, so one
/// file cannot take the other runs with it.
pub(crate) fn guarded<T>(read: impl FnOnce() -> Result<T, StoreError>) -> Result<T, StoreError> {
    // What `read` made so far is dropped with the panic, so nothing half done is seen.
    catch_unwind(AssertUnwindSafe(read)).unwrap_or(Err(StoreError::Damaged))
}

/// The rows of a file. There is at least one batch, so the columns are known without rows too.
pub(crate) fn read(path: &Path, cut: &Cut) -> Result<Vec<RecordBatch>, StoreError> {
    let options = ArrowReaderOptions::new().with_page_index_policy(PageIndexPolicy::Optional);
    let mut builder =
        ParquetRecordBatchReaderBuilder::try_new_with_options(File::open(path)?, options)?
            .with_batch_size(BATCH);
    let file_schema = builder.schema().clone();
    let columns = file_schema.fields().iter().enumerate();
    let kept: Vec<usize> = columns
        .filter(|(_, f)| (cut.keep)(f.name()))
        .map(|(i, _)| i)
        .collect();
    let schema = plain(&file_schema, &kept);
    let mask = ProjectionMask::roots(builder.parquet_schema(), kept);

    if let Some(time) = &cut.time {
        let t = file_schema.index_of("t").map_err(|_| StoreError::NoTime)?;
        if file_schema.field(t).data_type() != &DataType::Int64 {
            return Err(StoreError::NoTime);
        }
        let only_t = ProjectionMask::roots(builder.parquet_schema(), [t]);
        let leaf = (0..builder.parquet_schema().num_columns())
            .find(|&leaf| only_t.leaf_included(leaf))
            .ok_or(StoreError::NoTime)?;
        let groups = builder.metadata().row_groups().iter().enumerate();
        let groups = groups
            .filter(|(_, group)| may_hold(group, leaf, time))
            .map(|(i, _)| i)
            .collect();
        let wanted = time.clone();
        let in_time = ArrowPredicateFn::new(only_t, move |batch| {
            let t = batch.column(0).as_primitive::<Int64Type>();
            Ok(BooleanArray::from_iter(
                t.iter()
                    .map(|t| Some(t.is_some_and(|t| wanted.contains(&t)))),
            ))
        });
        builder = builder
            .with_row_groups(groups)
            .with_row_filter(RowFilter::new(vec![Box::new(in_time)]));
    }

    let mut batches = Vec::new();
    let mut bytes = 0;
    for batch in builder.with_projection(mask).build()? {
        let batch = batch?;
        bytes += batch.get_array_memory_size();
        if bytes > cut.max_bytes {
            return Err(StoreError::TooLarge);
        }
        let options = RecordBatchOptions::new().with_row_count(Some(batch.num_rows()));
        let columns = batch.columns().to_vec();
        batches.push(RecordBatch::try_new_with_options(
            schema.clone(),
            columns,
            &options,
        )?);
    }
    if batches.is_empty() {
        batches.push(RecordBatch::new_empty(schema));
    }
    Ok(batches)
}

/// These columns of the schema, without what the file says beside them.
fn plain(schema: &Schema, columns: &[usize]) -> SchemaRef {
    let field = |&i: &usize| {
        let field = schema.field(i);
        Field::new(field.name(), field.data_type().clone(), field.is_nullable())
    };
    Arc::new(Schema::new(columns.iter().map(field).collect::<Vec<_>>()))
}

/// Whether a row group can have rows of the time, going by its statistics.
fn may_hold(group: &RowGroupMetaData, t: usize, time: &Range<i64>) -> bool {
    match group.column(t).statistics() {
        Some(Statistics::Int64(s)) => match (s.min_opt(), s.max_opt()) {
            (Some(min), Some(max)) => *min < time.end && *max >= time.start,
            _ => true,
        },
        _ => true,
    }
}
