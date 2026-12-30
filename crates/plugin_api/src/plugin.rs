//! The traits a plugin implements.

#[cfg(not(target_arch = "wasm32"))]
use arrow_array::RecordBatch;
use hotwash_view_core::SampleGap;
#[cfg(target_arch = "wasm32")]
use leptos::prelude::AnyView;

#[cfg(target_arch = "wasm32")]
use crate::View;
use crate::{
    Change, Fact, Layer, LayerError, Mark, Now, Opt, Read, SymbolShape, TableError, Tables, ThingId,
};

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

    /// The symbols it brings along, for its layers and its changes. One that is not valid is left
    /// out ([`crate::SymbolBook`]).
    fn symbols(&self) -> &'static [SymbolShape] {
        &[]
    }

    /// What a person can choose about it, in the order shown; `whole` holds the tables loaded
    /// whole. A table that cannot be read gives the options without what comes from it.
    fn options(&self, whole: &Tables) -> Vec<Opt> {
        let _ = whole;
        Vec::new()
    }

    /// Makes the scene of one time window from the tables it reads. `tables` holds what
    /// [`crate::activate`] gave for the run; an optional table may be missing.
    ///
    /// # Errors
    /// [`TableError`] for a table or column that is not as expected.
    fn scene(&self, tables: &Tables, gap: SampleGap) -> Result<Box<dyn Scene>, TableError>;

    /// The moments it marks on the timeline; `whole` holds the tables loaded whole.
    ///
    /// # Errors
    /// [`TableError`] for a table or column that is not as expected.
    fn marks(&self, whole: &Tables) -> Result<Vec<Mark>, TableError> {
        let _ = whole;
        Ok(Vec::new())
    }

    /// Its panel beside the map; `whole` holds the tables loaded whole. None if it has no panel.
    ///
    /// # Errors
    /// [`TableError`] for a table or column that is not as expected.
    #[cfg(target_arch = "wasm32")]
    fn panel(&self, whole: &Tables, view: View) -> Result<Option<AnyView>, TableError> {
        let _ = (whole, view);
        Ok(None)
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
    ///
    /// # Errors
    /// [`LayerError`] for a layer that cannot be drawn: the page leaves the plugin out of the
    /// picture and says why.
    fn layers(&self, now: &Now<'_>) -> Result<Vec<Layer>, LayerError>;

    /// What it changes now about things that any plugin of the build draws. Asked for every
    /// picture.
    fn changes(&self, now: &Now<'_>) -> Vec<Change> {
        let _ = now;
        Vec::new()
    }

    /// What a click on a thing picks. Something that is only for now, such as men who happen to be
    /// near each other, stands for things that last. None if it does not know them now.
    fn picks(&self, now: &Now<'_>, thing: ThingId) -> Vec<ThingId> {
        let _ = now;
        vec![thing]
    }

    /// What it knows about all that is picked ([`Now::picked`]), also about things it does not draw. It
    /// is asked once: many things are best told of in a few lines.
    fn about(&self, now: &Now<'_>) -> Vec<Fact> {
        let _ = now;
        Vec::new()
    }

    /// What a short card says about a thing under the mouse, whether it is picked or not. Nothing if it
    /// does not know it.
    fn brief(&self, now: &Now<'_>, thing: ThingId) -> Vec<Fact> {
        let _ = (now, thing);
        Vec::new()
    }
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

    /// The run's longest sample gap, the same that [`Plugin::scene`] gets.
    fn gap(&self) -> SampleGap;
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
