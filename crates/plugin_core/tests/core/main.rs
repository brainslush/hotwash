//! The core plugin on small made-up tables.
#![cfg(not(target_arch = "wasm32"))]
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]

mod about;
mod cluster;
mod common;
mod driver;
mod fallen;
mod hits;
mod kills;
mod markers;
mod past;
mod scene;
mod shots;
mod together;
mod trails;
mod way;
