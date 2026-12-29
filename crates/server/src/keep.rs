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

use crate::coding::{Coding, Packed};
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
    Rows(Name, Part, Coding),
    Map(MapName, Layer, Piece, Coding),
}

/// A reply's bytes, packed: rows as an Arrow IPC stream, or heights.
pub(crate) struct Stream {
    pub(crate) packed: Packed,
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
    replies: Cache<Reply, Packed>,
    derived: Cache<Name, RecordBatch>,
    grounds: Cache<MapName, Option<Arc<Ground>>>,
}

impl Keep {
    pub(crate) fn new() -> Self {
        Self {
            replies: cache(|packed: &Packed| packed.bytes.len()),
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
        coding: Coding,
    ) -> Result<Stream, Refused> {
        let name = name(served, rev, table);
        let unchanged = || served.run().unchanged();
        let make = || {
            let made = if served.is_derived(table) {
                let derive = || served.derive(table);
                Some(kept(&self.derived, name.clone(), unchanged, derive)?.0)
            } else {
                None
            };
            pack(encode(&served.rows(table, part, made.as_ref())?)?, coding)
        };
        let reply = Reply::Rows(name.clone(), part, coding);
        let (packed, lasting) = kept(&self.replies, reply, unchanged, make)?;
        Ok(Stream { packed, lasting })
    }

    /// Whether [`Keep::stream`] would have a plugin derive the table, which may take long.
    pub(crate) fn must_derive(
        &self,
        served: &Served,
        rev: &str,
        table: &TableName,
        part: Part,
        coding: Coding,
    ) -> bool {
        let name = name(served, rev, table);
        let is_kept = || {
            self.derived.contains_key(&name)
                || (self.replies).contains_key(&Reply::Rows(name.clone(), part, coding))
        };
        served.is_derived(table) && !is_kept()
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
        coding: Coding,
    ) -> Result<Stream, Refused> {
        let unchanged = || opened.map.unchanged();
        let cut = || {
            if !opened.grid.has(piece) {
                return Err(Refused::UnknownPiece);
            }
            let rows = match layer {
                Layer::Heights => {
                    let bytes = opened.heights(piece).ok_or(Refused::UnknownPiece)?;
                    return pack(bytes.into(), coding);
                }
                Layer::Shapes => opened.shapes(piece),
                Layer::Rocks => opened.rocks(piece),
            };
            pack(encode(&[rows.map_err(Refused::internal)?])?, coding)
        };
        let reply = Reply::Map(map_name(&opened.map, rev), layer, piece, coding);
        let (packed, lasting) = kept(&self.replies, reply, unchanged, cut)?;
        Ok(Stream { packed, lasting })
    }
}

fn name(served: &Served, rev: &str, table: &TableName) -> Name {
    (served.run().id().clone(), rev.to_owned(), table.clone())
}

fn pack(bytes: Bytes, coding: Coding) -> Result<Packed, Refused> {
    coding.pack(bytes).map_err(Refused::internal)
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
