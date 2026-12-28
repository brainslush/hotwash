//! The traits a plugin implements.

#[cfg(not(target_arch = "wasm32"))]
use arrow_array::RecordBatch;
#[cfg(target_arch = "wasm32")]
use hotwash_view_core::MissionTime;
use hotwash_view_core::SampleGap;
#[cfg(target_arch = "wasm32")]
use leptos::prelude::{AnyView, ReadSignal};

use crate::{Layer, Now, Read, TableError, Tables};

/// A viewer plugin: one crate for the browser and the server, listed in a build's `main`.
pub trait Plugin: Send + Sync {
    /// Its name, which is the namespace of its tables.
    fn name(&self) -> &'static str;

    /// The tables it reads.
    fn reads(&self) -> &'static [Read];

    /// The tables it works out on the server, `<name>.<kind>`, none of them recorded.
    fn derived(&self) -> &'static [&'static str] {
        &[]
    }

    /// Makes the scene of one time window from the tables it reads. `tables` holds what
    /// [`crate::activate`] gave for the run; an optional table may be missing.
    ///
    /// # Errors
    /// [`TableError`] for a table or column that is not as expected.
    fn scene(&self, tables: &Tables, gap: SampleGap) -> Result<Box<dyn Scene>, TableError>;

    /// Its panel beside the map, following the time; `whole` holds the tables loaded whole.
    #[cfg(target_arch = "wasm32")]
    fn panel(&self, whole: &Tables, t: ReadSignal<MissionTime>) -> Option<AnyView> {
        let _ = (whole, t);
        None
    }

    /// Works out one of its [`Plugin::derived`] tables.
    ///
    /// # Errors
    /// [`DeriveError`] for a table it does not derive, or when that fails.
    #[cfg(not(target_arch = "wasm32"))]
    fn derive(&self, table: &str, run: &dyn RunRead) -> Result<RecordBatch, DeriveError> {
        let _ = run;
        Err(DeriveError::Unknown {
            table: table.to_owned(),
        })
    }
}

/// One time window of a run, ready to draw. It never changes: the next window is another scene.
pub trait Scene {
    /// What to draw now, the lowest layer first. Asked for every picture, so it must be cheap.
    fn layers(&self, now: &Now) -> Vec<Layer>;
}

/// A run's recorded tables, as the server hands them to [`Plugin::derive`].
#[cfg(not(target_arch = "wasm32"))]
pub trait RunRead {
    /// The whole table with these columns only; no batches for one without a file, which has no
    /// rows.
    ///
    /// # Errors
    /// [`DeriveError`] when it cannot be read.
    fn columns(&self, table: &str, columns: &[&str]) -> Result<Vec<RecordBatch>, DeriveError>;
}

/// A derived table that could not be made.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, thiserror::Error)]
pub enum DeriveError {
    /// The plugin does not derive it.
    #[error("table {table:?} is not derived by this plugin")]
    Unknown {
        /// The table asked for.
        table: String,
    },
    /// A table or column it needs is not as expected.
    #[error(transparent)]
    Table(#[from] TableError),
    /// Anything else, with its cause.
    #[error("table {table:?}")]
    Failed {
        /// The table read or made.
        table: String,
        /// Why.
        source: Box<dyn std::error::Error + Send + Sync>,
    },
}

#[cfg(not(target_arch = "wasm32"))]
impl DeriveError {
    /// [`DeriveError::Failed`] for a table and its cause.
    pub fn failed(
        table: &str,
        source: impl Into<Box<dyn std::error::Error + Send + Sync>>,
    ) -> Self {
        Self::Failed {
            table: table.to_owned(),
            source: source.into(),
        }
    }
}
