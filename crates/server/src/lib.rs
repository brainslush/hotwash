//! The viewer's HTTP API: finished runs, their tables, and maps in pieces. The contract is `docs/api.md`.
//!
//! [`router`] is all there is. What may leave a run is decided in one place, `gate`.

mod gate;
mod keep;
mod map;
mod reply;
mod router;

pub use router::router;
