//! Finished replies and derived tables, kept in memory.
//!
//! A run never changes, so neither do they: their key holds the `rev`, which is another one when
//! the run's files or the build are. What was read while the files changed is never kept.

use std::hash::Hash;

use arrow_array::RecordBatch;
use arrow_ipc::writer::StreamWriter;
use axum::body::Bytes;
use hotwash_store::{RunId, TableName};
use moka::sync::Cache;

use crate::gate::{Part, Refused, Served};

/// How much is kept of each kind, in bytes: 256 MB together.
const MAX_KEPT: u64 = 128 << 20;

/// Run, `rev` and table.
type Name = (RunId, String, TableName);

/// Rows as an Arrow IPC stream.
pub(crate) struct Stream {
    pub(crate) bytes: Bytes,
    /// Whether the run's files were the same all along, so that it may be kept.
    pub(crate) lasting: bool,
}

/// Why a value is not kept.
enum Not<V> {
    Made(Refused),
    /// It was made, but the run's files are not what they were.
    Lasting(V),
}

/// What is kept.
pub(crate) struct Keep {
    streams: Cache<(Name, Part), Bytes>,
    derived: Cache<Name, RecordBatch>,
}

impl Keep {
    pub(crate) fn new() -> Self {
        Self {
            streams: cache(Bytes::len),
            derived: cache(RecordBatch::get_array_memory_size),
        }
    }

    /// Part of a table, kept or made now. Two that ask at once have it made once.
    pub(crate) fn stream(
        &self,
        served: &Served,
        rev: &str,
        table: &TableName,
        part: Part,
    ) -> Result<Stream, Refused> {
        let name: Name = (served.run().id().clone(), rev.to_owned(), table.clone());
        let made = if served.is_derived(table) {
            Some(kept(&self.derived, name.clone(), served, || served.derive(table))?.0)
        } else {
            None
        };
        let (bytes, lasting) = kept(&self.streams, (name, part), served, || {
            encode(&served.rows(table, part, made.as_ref())?)
        })?;
        Ok(Stream { bytes, lasting })
    }
}

fn cache<K, V>(size: fn(&V) -> usize) -> Cache<K, V>
where
    K: Hash + Eq + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    Cache::builder()
        .max_capacity(MAX_KEPT)
        .weigher(move |_, value| u32::try_from(size(value)).unwrap_or(u32::MAX))
        .build()
}

/// The value and whether it lasts.
fn kept<K, V>(
    cache: &Cache<K, V>,
    key: K,
    served: &Served,
    make: impl FnOnce() -> Result<V, Refused>,
) -> Result<(V, bool), Refused>
where
    K: Hash + Eq + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    let value = cache.try_get_with(key, || {
        let value = make().map_err(Not::Made)?;
        if served.run().unchanged() {
            Ok(value)
        } else {
            Err(Not::Lasting(value))
        }
    });
    match value {
        Ok(value) => Ok((value, true)),
        Err(not) => match &*not {
            Not::Lasting(value) => Ok((value.clone(), false)),
            Not::Made(refused) => Err(refused.clone()),
        },
    }
}

fn encode(rows: &[RecordBatch]) -> Result<Bytes, Refused> {
    let Some(first) = rows.first() else {
        return Err(Refused::internal("no batch to take the columns from"));
    };
    let mut out = StreamWriter::try_new(Vec::new(), &first.schema()).map_err(Refused::internal)?;
    for batch in rows {
        out.write(batch).map_err(Refused::internal)?;
    }
    let bytes = out.into_inner().map_err(Refused::internal)?;
    Ok(bytes.into())
}
