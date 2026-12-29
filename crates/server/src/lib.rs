//! The viewer's HTTP API: finished runs, their tables, and maps in pieces. The contract is `docs/api.md`.
//!
//! [`router`] is all there is, with [`Foreign`] for what it does with unknown plugins. What may leave a run is decided in one place, `gate`.

mod coding;
mod gate;
mod keep;
mod map;
mod reply;
mod router;

pub use gate::Foreign;
pub use router::router;
