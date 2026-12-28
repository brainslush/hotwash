//! What a viewer plugin is (`docs/plugins.md`): the tables it reads, the scenes it makes of
//! them, and on the browser's side a panel, on the server's side derived tables.

mod layer;
mod now;
mod plugin;
mod reads;
mod tables;
mod thing;
mod tone;

pub use arrow_array;
pub use hotwash_view_core as view_core;

pub use layer::{
    Area, AreaShape, Areas, Entries, Entry, Fill, Label, Labels, Layer, LayerError, Line, Lines,
    Point, Points, State, Symbol, SymbolKind, Symbols,
};
pub use now::Now;
#[cfg(not(target_arch = "wasm32"))]
pub use plugin::{DeriveError, RunRead};
pub use plugin::{Plugin, Scene};
pub use reads::{activate, Lead, Load, Need, Off, Read, RunTables};
pub use tables::{Batch, Table, TableError, Tables};
pub use thing::ThingId;
pub use tone::{MarkerColour, Share, Side, Tone};
