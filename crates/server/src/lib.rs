//! The viewer's HTTP API: finished runs and their tables. The contract is `docs/api.md`.
//!
//! [`router`] is all there is. What may leave a run is decided in one place, `gate`.

mod gate;
mod keep;
mod reply;
mod router;

pub use router::router;
