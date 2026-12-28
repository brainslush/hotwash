//! Which crates a change can affect: the crates holding the changed files and every crate
//! depending on them.

use std::collections::{BTreeMap, BTreeSet};

/// The crates whose tests a change selects.
#[derive(Debug, PartialEq, Eq)]
pub enum Selection {
    /// Every crate: a file all crates build from changed.
    All,
    /// These crates; empty when no crate changed.
    Crates(BTreeSet<String>),
}

/// The selection for `changed` paths (relative to the workspace root, `/`-separated).
///
/// `dirs` maps each crate to its folder, `deps` each crate to the workspace crates it depends
/// on (normal, build and dev).
#[must_use]
pub fn select(
    changed: &[&str],
    dirs: &BTreeMap<String, String>,
    deps: &BTreeMap<String, BTreeSet<String>>,
) -> Selection {
    let mut hit = BTreeSet::new();
    for path in changed {
        if BUILD_FILES.contains(path) {
            return Selection::All;
        }
        if let Some((_, krate)) = OUTSIDE.iter().find(|(p, _)| p == path) {
            if dirs.contains_key(*krate) {
                hit.insert((*krate).to_owned());
            }
            continue;
        }
        if let Some(krate) = dirs
            .iter()
            .find(|(_, dir)| path.starts_with(&format!("{dir}/")))
            .map(|(k, _)| k)
        {
            hit.insert(krate.clone());
        }
    }
    // The reverse closure: add every crate depending on one already selected.
    loop {
        let more: Vec<String> = deps
            .iter()
            .filter(|(k, d)| !hit.contains(*k) && d.iter().any(|x| hit.contains(x)))
            .map(|(k, _)| k.clone())
            .collect();
        if more.is_empty() {
            return Selection::Crates(hit);
        }
        hit.extend(more);
    }
}

/// Files every crate builds or tests from.
const BUILD_FILES: &[&str] = &[
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "clippy.toml",
    ".config/nextest.toml",
];

/// Files outside the crate folders that a crate's tests read, and that crate.
const OUTSIDE: &[(&str, &str)] = &[
    ("docs/format.md", FORMAT),
    ("docs/plugins.md", "hotwash_plugin_api"),
    ("docs/api.md", "hotwash_server"),
];

/// The format crate: its contract test reads `docs/format.md`.
const FORMAT: &str = "hotwash_format";

#[cfg(test)]
mod tests {
    use super::*;

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    #[test]
    fn selection_follows_the_rules() {
        let dirs: BTreeMap<String, String> = [
            ("hotwash_format", "crates/format"),
            ("writer", "crates/writer"),
            ("extension", "crates/extension"),
            ("synth", "tools/synth"),
            ("probe", "tools/probe"),
        ]
        .into_iter()
        .map(|(n, d)| (n.to_owned(), d.to_owned()))
        .collect();
        let deps: BTreeMap<String, BTreeSet<String>> = [
            ("hotwash_format", set(&[])),
            ("writer", set(&["hotwash_format"])),
            ("extension", set(&["hotwash_format", "writer"])),
            ("synth", set(&["hotwash_format", "writer"])),
            // `probe` reaches `format` only through a dev dependency.
            ("probe", set(&["hotwash_format"])),
        ]
        .into_iter()
        .map(|(n, d)| (n.to_owned(), d))
        .collect();
        let format_up = Selection::Crates(set(&[
            "extension",
            "hotwash_format",
            "probe",
            "synth",
            "writer",
        ]));
        let none = Selection::Crates(set(&[]));
        let cases: &[(&[&str], Selection)] = &[
            (
                &["crates/extension/src/lib.rs"],
                Selection::Crates(set(&["extension"])),
            ),
            (&["crates/format/src/core.rs"], format_up),
            (
                &["docs/format.md"],
                Selection::Crates(set(&[
                    "extension",
                    "hotwash_format",
                    "probe",
                    "synth",
                    "writer",
                ])),
            ),
            (&["Cargo.lock"], Selection::All),
            (&["Cargo.toml"], Selection::All),
            (&["rust-toolchain.toml"], Selection::All),
            (&["clippy.toml"], Selection::All),
            (&[".config/nextest.toml"], Selection::All),
            (
                &["crates/extension/src/lib.rs", "Cargo.lock"],
                Selection::All,
            ),
            (&["crates/formatx/a.rs"], Selection::Crates(set(&[]))),
            (&["addons/main/x.sqf"], Selection::Crates(set(&[]))),
            (
                &["tools/loadtest/ext/src/lib.rs"],
                Selection::Crates(set(&[])),
            ),
            (&[], none),
        ];
        for (changed, want) in cases {
            assert_eq!(&select(changed, &dirs, &deps), want, "{changed:?}");
        }
    }
}
