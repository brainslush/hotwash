//! Finished runs and map packs on disk: which there are, the rows of their tables and the parts
//! of the maps. It knows no rule about
//! who may see what; that is the server's part.

mod inbox;
mod maps;
mod name;
mod read;
mod run;
mod runs;

pub use inbox::{Held, Inbox, InboxError, Progress, Target};
pub use maps::{Map, Maps};
pub use name::{NameError, RunId, TableName};
pub use read::Cut;
pub use run::{Run, RunInfo, Stamp};
pub use runs::Runs;

pub use arma_terrain_pack::{
    Area, Building, Checksum, FlatPart, Forest, Heights, Place, PlaceKind, Road, RoadClass, Rock,
    RockArea, Shape, SharedPart, Terrain, TerrainName, Wall, Water,
};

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
    /// A map pack.
    #[error(transparent)]
    Pack(#[from] arma_terrain_pack::PackError),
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
