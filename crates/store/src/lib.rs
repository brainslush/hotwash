//! Finished runs on disk: which there are, and the rows of their tables. It knows no rule about
//! who may see what; that is the server's part.

mod name;
mod read;
mod run;
mod runs;

pub use name::{NameError, RunId, TableName};
pub use read::Cut;
pub use run::{Run, RunInfo, Stamp};
pub use runs::Runs;

/// Runs or rows that could not be read.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// The file system.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// A Parquet file.
    #[error(transparent)]
    Parquet(#[from] parquet::errors::ParquetError),
    /// Arrow.
    #[error(transparent)]
    Arrow(#[from] arrow_schema::ArrowError),
    /// A Parquet file so damaged that its library gave up.
    #[error("the file is damaged")]
    Damaged,
    /// The run has no file for the table.
    #[error("the run has no such table")]
    NoTable,
    /// The table is asked for by time and has no times `t`.
    #[error("the table has no column t of times")]
    NoTime,
    /// More rows than allowed.
    #[error("the rows are larger than allowed")]
    TooLarge,
}
