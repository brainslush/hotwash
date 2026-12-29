//! The core plugin on small made-up tables.
#![cfg(not(target_arch = "wasm32"))]
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]

mod about;
mod common;
mod fallen;
mod kills;
mod markers;
mod scene;
mod shots;
