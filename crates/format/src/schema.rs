//! Columns, types and table definitions.

use std::sync::Arc;

use arrow_array::{new_null_array, ArrayRef, RecordBatch};
use arrow_schema::{DataType, Field, Schema, SchemaRef};

use crate::Version;

/// Everything this crate refuses.
#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    /// A table name that is not `<plugin>.<kind>`, lowercase `[a-z0-9_]`.
    #[error("bad table name {0:?}: want <plugin>.<kind>, lowercase [a-z0-9_]")]
    BadName(String),
    /// A run written by a newer major version.
    #[error("run is format {found}, this reader knows {known}")]
    Newer {
        /// The run's version.
        found: Version,
        /// This reader's version.
        known: Version,
    },
    /// `run.json` is not usable.
    #[error("run.json: {0}")]
    Run(String),
    /// A plugin table clashes with another or breaks the namespace rules.
    #[error("table {0:?}: {1}")]
    Registry(String, &'static str),
    /// A column the old data lacks and that cannot be null.
    #[error("column {0:?} is new, not nullable and has no default")]
    NoDefault(String),
    /// Reading a file.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Arrow.
    #[error(transparent)]
    Arrow(#[from] arrow_schema::ArrowError),
}

/// A column's type in Arrow (and so in Parquet).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ty {
    /// `Int64`: times in ms.
    I64,
    /// `UInt32`: ids, counts, enums.
    U32,
    /// `Float32`: positions, velocities.
    F32,
    /// `Float64`.
    F64,
    /// `Boolean`.
    Bool,
    /// `Utf8`.
    Str,
    /// `List<Float32>`.
    ListF32,
    /// `List<UInt32>`.
    ListU32,
    /// `Utf8` holding JSON text.
    Json,
}

impl Ty {
    /// The Arrow type.
    #[must_use]
    pub fn data_type(self) -> DataType {
        match self {
            Self::I64 => DataType::Int64,
            Self::U32 => DataType::UInt32,
            Self::F32 => DataType::Float32,
            Self::F64 => DataType::Float64,
            Self::Bool => DataType::Boolean,
            Self::Str | Self::Json => DataType::Utf8,
            Self::ListF32 => DataType::new_list(DataType::Float32, true),
            Self::ListU32 => DataType::new_list(DataType::UInt32, true),
        }
    }
}

/// One column of a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    /// Its name.
    pub name: String,
    /// Its type.
    pub ty: Ty,
    /// Whether it can be null.
    pub nullable: bool,
}

/// A table: `<plugin>.<kind>`, its version and columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableDef {
    /// `<plugin>.<kind>`.
    pub name: String,
    /// The plugin that owns it (`core` for the core tables).
    pub plugin: String,
    /// The table's version (a core table's is the format's).
    pub version: Version,
    /// Its columns, in order.
    pub columns: Vec<Column>,
    /// Whether the first column is a time `t` its parts can be pruned by.
    pub timed: bool,
}

fn name_ok(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

impl TableDef {
    /// Checks the name is `<plugin>.<kind>` in lowercase `[a-z0-9_]`.
    ///
    /// # Errors
    /// [`FormatError::BadName`] when it is not.
    pub fn validate_name(&self) -> Result<(), FormatError> {
        match self.name.split_once('.') {
            Some((p, k)) if name_ok(p) && name_ok(k) => Ok(()),
            _ => Err(FormatError::BadName(self.name.clone())),
        }
    }

    /// The Arrow schema of the table's columns.
    #[must_use]
    pub fn arrow_schema(&self) -> SchemaRef {
        let fields: Vec<Field> = self
            .columns
            .iter()
            .map(|c| Field::new(&c.name, c.ty.data_type(), c.nullable))
            .collect();
        Arc::new(Schema::new(fields))
    }

    /// Reads a batch written under an older minor version of this table: columns it lacks
    /// are filled with nulls (design 7.2), the others are taken by name.
    ///
    /// # Errors
    /// [`FormatError::NoDefault`] for a missing column that is not nullable.
    pub fn read_batch(&self, old: &RecordBatch) -> Result<RecordBatch, FormatError> {
        let mut cols: Vec<ArrayRef> = Vec::with_capacity(self.columns.len());
        for c in &self.columns {
            match old.column_by_name(&c.name) {
                Some(a) => cols.push(a.clone()),
                None if c.nullable => cols.push(new_null_array(&c.ty.data_type(), old.num_rows())),
                None => return Err(FormatError::NoDefault(c.name.clone())),
            }
        }
        Ok(RecordBatch::try_new(self.arrow_schema(), cols)?)
    }
}
