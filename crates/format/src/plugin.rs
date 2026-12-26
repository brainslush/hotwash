//! The registered table kinds: the core tables and what plugins add.

use std::collections::BTreeMap;

use crate::{core_tables, FormatError, TableDef};

/// Every table known to a recorder or reader.
#[derive(Debug, Default)]
pub struct Registry {
    tables: BTreeMap<String, TableDef>,
}

impl Registry {
    /// A registry holding the core tables.
    #[must_use]
    pub fn with_core() -> Self {
        let tables = core_tables()
            .into_iter()
            .map(|t| (t.name.clone(), t))
            .collect();
        Self { tables }
    }

    /// Adds a plugin's table.
    ///
    /// # Errors
    /// [`FormatError::BadName`], or [`FormatError::Registry`] when the name is not under the
    /// def's plugin, the plugin is `core`, or the table exists.
    pub fn register(&mut self, def: TableDef) -> Result<(), FormatError> {
        def.validate_name()?;
        let prefix = def.name.split_once('.').map_or("", |(p, _)| p);
        if prefix != def.plugin {
            return Err(FormatError::Registry(
                def.name,
                "not under its plugin's name",
            ));
        }
        if def.plugin == "core" {
            return Err(FormatError::Registry(def.name, "core is reserved"));
        }
        if self.tables.contains_key(&def.name) {
            return Err(FormatError::Registry(def.name, "already registered"));
        }
        self.tables.insert(def.name.clone(), def);
        Ok(())
    }

    /// The table of that name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&TableDef> {
        self.tables.get(name)
    }

    /// All tables, by name.
    pub fn iter(&self) -> impl Iterator<Item = &TableDef> {
        self.tables.values()
    }
}
