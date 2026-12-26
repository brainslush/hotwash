//! The recorder's format: table definitions, versions and the contract (`docs/format.md`).

mod core;
mod plugin;
mod schema;
mod version;

#[cfg(test)]
mod tests;

pub use core::core_tables;
pub use plugin::Registry;
pub use schema::{Column, FormatError, TableDef, Ty};
pub use version::{migrate, Migrated, Version, FORMAT_VERSION};
