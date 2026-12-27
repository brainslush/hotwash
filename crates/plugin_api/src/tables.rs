//! The rows a scene is made of, read by table and column name.

use std::collections::BTreeMap;

use arrow_array::cast::AsArray;
use arrow_array::{
    Array, ArrowPrimitiveType, BooleanArray, ListArray, PrimitiveArray, RecordBatch, StringArray,
};

/// A table or column that is not as a plugin expects it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TableError {
    /// The table was not loaded.
    #[error("table {table} is not there")]
    Missing {
        /// The table.
        table: String,
    },
    /// The column is missing or has another type.
    #[error("table {table}: column {column} is missing or has another type")]
    Column {
        /// The table.
        table: String,
        /// The column.
        column: String,
    },
}

/// The loaded tables by name.
#[derive(Debug, Clone, Default)]
pub struct Tables(BTreeMap<String, Vec<RecordBatch>>);

impl Tables {
    /// Adds a table, in place of one with the same name.
    pub fn insert(&mut self, name: String, batches: Vec<RecordBatch>) {
        self.0.insert(name, batches);
    }

    /// A loaded table; one without rows is there too.
    ///
    /// # Errors
    /// [`TableError::Missing`] when it was not loaded.
    pub fn table(&self, name: &str) -> Result<Table<'_>, TableError> {
        match self.0.get_key_value(name) {
            Some((name, batches)) => Ok(Table { name, batches }),
            None => Err(TableError::Missing {
                table: name.to_owned(),
            }),
        }
    }
}

/// One loaded table.
#[derive(Debug, Clone, Copy)]
pub struct Table<'a> {
    name: &'a str,
    batches: &'a [RecordBatch],
}

impl<'a> Table<'a> {
    /// Its rows, in batches, in the table's order.
    pub fn batches(self) -> impl Iterator<Item = Batch<'a>> {
        self.batches.iter().map(move |rows| Batch {
            table: self.name,
            rows,
        })
    }
}

/// Some rows of a table.
#[derive(Debug, Clone, Copy)]
pub struct Batch<'a> {
    table: &'a str,
    rows: &'a RecordBatch,
}

impl<'a> Batch<'a> {
    /// How many rows.
    #[must_use]
    pub fn rows(self) -> usize {
        self.rows.num_rows()
    }

    /// A column of numbers.
    ///
    /// # Errors
    /// [`TableError::Column`] when it is missing or has another type.
    pub fn numbers<T: ArrowPrimitiveType>(
        self,
        column: &str,
    ) -> Result<&'a PrimitiveArray<T>, TableError> {
        self.column(column, |a| a.as_primitive_opt())
    }

    /// A column of true and false.
    ///
    /// # Errors
    /// [`TableError::Column`] when it is missing or has another type.
    pub fn flags(self, column: &str) -> Result<&'a BooleanArray, TableError> {
        self.column(column, |a| a.as_boolean_opt())
    }

    /// A column of lists; each value is an array of its own.
    ///
    /// # Errors
    /// [`TableError::Column`] when it is missing or has another type.
    pub fn lists(self, column: &str) -> Result<&'a ListArray, TableError> {
        self.column(column, |a| a.as_list_opt())
    }

    /// A column of text; one of JSON is text too.
    ///
    /// # Errors
    /// [`TableError::Column`] when it is missing or has another type.
    pub fn texts(self, column: &str) -> Result<&'a StringArray, TableError> {
        self.column(column, |a| a.as_string_opt())
    }

    fn column<A>(
        self,
        column: &str,
        typed: impl FnOnce(&'a dyn Array) -> Option<&'a A>,
    ) -> Result<&'a A, TableError> {
        self.rows
            .column_by_name(column)
            .and_then(|a| typed(a.as_ref()))
            .ok_or_else(|| TableError::Column {
                table: self.table.to_owned(),
                column: column.to_owned(),
            })
    }
}
