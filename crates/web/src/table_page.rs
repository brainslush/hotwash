//! Rows of any table as texts.

use arrow_array::cast::AsArray;
use arrow_array::types::{Float32Type, Float64Type, Int64Type, UInt32Type};
use arrow_array::{Array, RecordBatch};
use arrow_schema::DataType;

/// Rows of a page.
const ROWS: usize = 100;

/// One page of a table's rows, as texts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TablePage {
    columns: Vec<String>,
    rows: Vec<Vec<Option<String>>>,
    page: usize,
    all_rows: usize,
}

impl TablePage {
    /// A page, counted from 0. One past the end is the last one.
    #[must_use]
    pub fn new(batches: &[RecordBatch], page: usize) -> Self {
        let all_rows = batches.iter().map(RecordBatch::num_rows).sum();
        let page = page.min(pages(all_rows) - 1);
        let schema = batches.first().map(RecordBatch::schema);
        let fields = schema.iter().flat_map(|schema| schema.fields());
        let columns = fields.map(|field| field.name().clone()).collect();
        let places = batches
            .iter()
            .flat_map(|batch| (0..batch.num_rows()).map(move |row| (batch, row)));
        let texts = |(batch, row): (&RecordBatch, usize)| {
            let columns = batch.columns().iter();
            columns.map(|column| text(column, row)).collect()
        };
        Self {
            columns,
            rows: places.skip(page * ROWS).take(ROWS).map(texts).collect(),
            page,
            all_rows,
        }
    }

    /// The names of the columns.
    #[must_use]
    pub fn columns(&self) -> &[String] {
        &self.columns
    }

    /// The page's rows; no text for a null.
    #[must_use]
    pub fn rows(&self) -> &[Vec<Option<String>>] {
        &self.rows
    }

    /// Which page it is, from 0.
    #[must_use]
    pub fn page(&self) -> usize {
        self.page
    }

    /// How many pages there are, at least 1.
    #[must_use]
    pub fn pages(&self) -> usize {
        pages(self.all_rows)
    }

    /// The rows of all pages.
    #[must_use]
    pub fn all_rows(&self) -> usize {
        self.all_rows
    }
}

fn pages(rows: usize) -> usize {
    rows.div_ceil(ROWS).max(1)
}

fn text(column: &dyn Array, row: usize) -> Option<String> {
    if column.is_null(row) {
        return None;
    }
    Some(match column.data_type() {
        DataType::Int64 => column.as_primitive::<Int64Type>().value(row).to_string(),
        DataType::UInt32 => column.as_primitive::<UInt32Type>().value(row).to_string(),
        DataType::Float32 => column.as_primitive::<Float32Type>().value(row).to_string(),
        DataType::Float64 => column.as_primitive::<Float64Type>().value(row).to_string(),
        DataType::Boolean => column.as_boolean().value(row).to_string(),
        DataType::Utf8 => column.as_string::<i32>().value(row).to_owned(),
        DataType::List(_) => {
            let entries = column.as_list::<i32>().value(row);
            let entries = (0..entries.len()).map(|i| text(&entries, i).unwrap_or_default());
            entries.collect::<Vec<_>>().join(", ")
        }
        // The format has no other types; a table a plugin derives may.
        other => format!("({other})"),
    })
}
