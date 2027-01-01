//! What a viewer plugin is (`docs/plugins.md`): the tables it reads, the scenes it makes of
//! them, and on the browser's side a panel, on the server's side derived tables.

mod change;
mod layer;
mod men;
mod now;
mod options;
mod plugin;
mod reads;
mod symbol;
mod tables;
mod thing;
mod tone;
#[cfg(target_arch = "wasm32")]
mod view;

pub use arrow_array;
pub use hotwash_view_core as view_core;

pub use change::{Change, Fact, Mark, Stress};
pub use layer::{
    Area, AreaShape, Areas, Entries, Entry, Fill, Label, Labels, Layer, LayerError, Line, Lines,
    Point, Points, State, Symbol, SymbolKind, Symbols,
};
pub use men::Men;
pub use now::Now;
pub use options::{Control, Opt, Settings, Value};
#[cfg(not(target_arch = "wasm32"))]
pub use plugin::{DeriveError, RunRead};
pub use plugin::{Plugin, Scene};
pub use reads::{activate, Lead, Load, Need, Off, Read, RunTables};
pub use symbol::{Stroke, SymbolBook, SymbolError, SymbolName, SymbolShape};
pub use tables::{Batch, Table, TableError, Tables};
pub use thing::ThingId;
pub use tone::{MarkerColour, Share, Side, Tone};
#[cfg(target_arch = "wasm32")]
pub use view::View;
