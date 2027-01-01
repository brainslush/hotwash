//! The tables of the recorder's ACE plugin.

use hotwash_format::{Column, TableDef, Ty, Version};

type Columns = &'static [(&'static str, Ty, bool)];

/// Each table's columns besides the time, sender and arrival; true if one may be empty.
const TABLES: [(&str, Columns); 6] = [
    (
        "ace.wound",
        &[
            ("unit", Ty::U32, false),
            ("part", Ty::Str, false),
            ("type", Ty::Str, false),
            ("severity", Ty::Str, false),
            ("shooter", Ty::U32, true),
            ("ammo", Ty::Str, true),
        ],
    ),
    (
        "ace.uncon",
        &[("unit", Ty::U32, false), ("on", Ty::Bool, false)],
    ),
    (
        "ace.death",
        &[
            ("unit", Ty::U32, false),
            ("instigator", Ty::U32, true),
            ("cause", Ty::Str, false),
        ],
    ),
    (
        "ace.treat",
        &[
            ("unit", Ty::U32, false),
            ("medic", Ty::U32, true),
            ("what", Ty::Str, false),
            ("item", Ty::Str, true),
            ("part", Ty::Str, true),
            ("done", Ty::Bool, false),
        ],
    ),
    (
        "ace.body",
        &[
            ("unit", Ty::U32, false),
            ("bleeding", Ty::F32, false),
            ("arrest", Ty::Bool, false),
            ("tourniquets", Ty::U32, false),
            ("fractures", Ty::U32, false),
            ("splints", Ty::U32, false),
            ("open", Ty::U32, false),
        ],
    ),
    (
        "ace.vitals",
        &[
            ("unit", Ty::U32, false),
            ("blood", Ty::F32, false),
            ("pulse", Ty::F32, false),
            ("low", Ty::F32, false),
            ("high", Ty::F32, false),
            ("pain", Ty::F32, false),
            ("spo2", Ty::F32, true),
        ],
    ),
];

/// The tables as a recorder of today writes them.
#[must_use]
pub fn ace_tables() -> Vec<TableDef> {
    let first = [("t", Ty::I64, false)];
    let last = [("src", Ty::U32, true), ("arrived", Ty::I64, true)];
    let column = |(name, ty, nullable): &(&str, Ty, bool)| Column {
        name: (*name).into(),
        ty: *ty,
        nullable: *nullable,
    };
    let table = |(name, own): (&str, Columns)| TableDef {
        name: name.into(),
        plugin: "ace".into(),
        timed: true,
        version: Version { major: 1, minor: 1 },
        columns: first.iter().chain(own).chain(&last).map(column).collect(),
    };
    TABLES.into_iter().map(table).collect()
}
