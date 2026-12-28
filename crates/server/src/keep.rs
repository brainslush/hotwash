//! Finished replies, derived tables and heights, kept in memory.
//!
//! A run never changes, so neither do they: their key holds the `rev`, which is another one when
//! the files of the run or map or the build are. What was read while the files changed is never kept.

use std::hash::Hash;
use std::sync::Arc;

use arrow_array::RecordBatch;
use arrow_ipc::writer::StreamWriter;
use axum::body::Bytes;
use hotwash_store::{Checksum, Map, RunId, TableName, TerrainName};
use moka::sync::Cache;

use crate::gate::{Part, Refused, Served};
use crate::map::{ground, Ground, Opened, Piece};

/// How much is kept of each kind, in bytes: 384 MB together. The heights of the largest terrains
/// (8192 samples a side) just fit.
const MAX_KEPT: u64 = 128 << 20;

/// Run, `rev` and table.
type Name = (RunId, String, TableName);

/// Terrain, version and `rev`.
type MapName = (TerrainName, Checksum, String);

/// What of a map a piece holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Layer {
    Heights,
    Shapes,
    /// Only in level 0.
    Rocks,
}

/// A finished reply.
#[derive(PartialEq, Eq, Hash)]
enum Reply {
    Rows(Name, Part),
    Map(MapName, Layer, Piece),
}

/// A reply's bytes: rows as an Arrow IPC stream, or heights.
pub(crate) struct Stream {
    pub(crate) bytes: Bytes,
    /// Whether the files of the run or map were the same all along, so that it may be kept.
    pub(crate) lasting: bool,
}

/// Why a value is not kept.
enum Not<V> {
    Made(Refused),
    /// It was made, but the files of the run or map are not what they were.
    Lasting(V),
}

/// What is kept.
pub(crate) struct Keep {
    replies: Cache<Reply, Bytes>,
    derived: Cache<Name, RecordBatch>,
    grounds: Cache<MapName, Option<Arc<Ground>>>,
}

impl Keep {
    pub(crate) fn new() -> Self {
        Self {
            replies: cache(Bytes::len),
            derived: cache(RecordBatch::get_array_memory_size),
            grounds: cache(|ground| ground.as_ref().map_or(0, |ground| ground.bytes())),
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
        let unchanged = || served.run().unchanged();
        let made = if served.is_derived(table) {
            Some(
                kept(&self.derived, name.clone(), unchanged, || {
                    served.derive(table)
                })?
                .0,
            )
        } else {
            None
        };
        let (bytes, lasting) = kept(&self.replies, Reply::Rows(name, part), unchanged, || {
            encode(&served.rows(table, part, made.as_ref())?)
        })?;
        Ok(Stream { bytes, lasting })
    }

    /// A map with its heights, kept or read now.
    pub(crate) fn open(&self, map: Map, rev: &str) -> Result<Opened, Refused> {
        let read = || ground(&map).map_err(Refused::internal);
        let ground = kept(&self.grounds, map_name(&map, rev), || map.unchanged(), read)?.0;
        Ok(Opened::new(map, ground))
    }

    /// A piece, kept or cut now.
    pub(crate) fn piece(
        &self,
        opened: &Opened,
        rev: &str,
        layer: Layer,
        piece: Piece,
    ) -> Result<Stream, Refused> {
        let unchanged = || opened.map.unchanged();
        let cut = || {
            if !opened.grid.has(piece) {
                return Err(Refused::UnknownPiece);
            }
            let rows = match layer {
                Layer::Heights => {
                    let bytes = opened.heights(piece).ok_or(Refused::UnknownPiece)?;
                    return Ok(bytes.into());
                }
                Layer::Shapes => opened.shapes(piece),
                Layer::Rocks => opened.rocks(piece),
            };
            encode(&[rows.map_err(Refused::internal)?])
        };
        let reply = Reply::Map(map_name(&opened.map, rev), layer, piece);
        let (bytes, lasting) = kept(&self.replies, reply, unchanged, cut)?;
        Ok(Stream { bytes, lasting })
    }
}

fn map_name(map: &Map, rev: &str) -> MapName {
    let terrain = map.terrain();
    (terrain.name().clone(), terrain.version(), rev.to_owned())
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
    unchanged: impl FnOnce() -> bool,
    make: impl FnOnce() -> Result<V, Refused>,
) -> Result<(V, bool), Refused>
where
    K: Hash + Eq + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    let value = cache.try_get_with(key, || {
        let value = make().map_err(Not::Made)?;
        if unchanged() {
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
