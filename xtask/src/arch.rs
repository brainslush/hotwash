//! The architecture check: what each workspace crate may depend on (AGENTS.md).

use std::collections::{BTreeMap, BTreeSet};

/// What one crate builds against, on any target, its tests left out.
#[derive(Debug, Default)]
pub struct Links {
    /// Other crates of this workspace.
    pub own: BTreeSet<String>,
    /// Libraries from elsewhere.
    pub outside: BTreeSet<String>,
    /// Those of them that are not only for the browser.
    pub native: BTreeSet<String>,
}

/// The libraries from elsewhere a crate may use.
enum Outside {
    Any,
    Only(&'static [&'static str]),
    /// Not these nor their families: `leptos` stands for `leptos_axum` too.
    Not(&'static [&'static str]),
}

impl Outside {
    fn allows(&self, library: &str) -> bool {
        match self {
            Self::Any => true,
            Self::Only(list) => list.contains(&library),
            Self::Not(list) => !list.iter().any(|name| {
                library
                    .strip_prefix(name)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with(['-', '_']))
            }),
        }
    }
}

struct Rule {
    krate: &'static str,
    own: &'static [&'static str],
    outside: Outside,
}

const fn rule(krate: &'static str, own: &'static [&'static str], outside: Outside) -> Rule {
    Rule {
        krate,
        own,
        outside,
    }
}

/// The rules table. The viewer crates have their rows before they exist, so a new one is
/// checked from its first commit.
const RULES: &[Rule] = &[
    rule("hotwash_format", &[], Outside::Any),
    rule("hotwash_writer", &["hotwash_format"], Outside::Any),
    rule(
        "hotwash",
        &["hotwash_format", "hotwash_writer"],
        Outside::Any,
    ),
    rule("hotwash-bake", &[], Outside::Any),
    rule(
        "hotwash-synth",
        &["hotwash_format", "hotwash_writer"],
        Outside::Any,
    ),
    rule("xtask", &[], Outside::Any),
    rule("hotwash_view_core", &[], Outside::Only(&["thiserror"])),
    rule(
        "hotwash_plugin_api",
        &["hotwash_format", "hotwash_view_core"],
        Outside::Only(&["arrow-array", "leptos", "thiserror"]),
    ),
    rule("hotwash_plugin_core", PLUGIN_OWN, PLUGIN_OUTSIDE),
    rule("hotwash_plugin_ace", PLUGIN_OWN, PLUGIN_OUTSIDE),
    rule(
        "hotwash_store",
        &["hotwash_format"],
        Outside::Not(&["leptos", "axum"]),
    ),
    rule(
        "hotwash_server",
        &[
            "hotwash_format",
            "hotwash_view_core",
            "hotwash_plugin_api",
            "hotwash_store",
        ],
        Outside::Not(&["leptos"]),
    ),
    rule(
        "hotwash_web",
        &["hotwash_format", "hotwash_view_core", "hotwash_plugin_api"],
        Outside::Not(&["axum", "parquet"]),
    ),
    rule(
        "hotwash_sheet",
        &[
            "hotwash_plugin_ace",
            "hotwash_plugin_api",
            "hotwash_plugin_core",
            "hotwash_server",
            "hotwash_store",
            "hotwash_web",
            "hotwash-synth",
        ],
        Outside::Any,
    ),
    rule(
        "hotwash-view",
        &[
            "hotwash_plugin_api",
            "hotwash_server",
            "hotwash_store",
            "hotwash_web",
            "hotwash_plugin_core",
            "hotwash_plugin_ace",
        ],
        Outside::Any,
    ),
];

const PLUGIN_OWN: &[&str] = &["hotwash_plugin_api", "hotwash_format"];
const PLUGIN_OUTSIDE: Outside = Outside::Only(&["leptos", "serde_json", "thiserror"]);

/// The terrain libraries and the only crates that may use each, whatever their row says.
const TERRAIN: &[(&str, &[&str])] = &[
    ("arma_terrain", &["hotwash-bake"]),
    ("arma_terrain_bake", &["hotwash-bake"]),
    (
        "arma_terrain_pack",
        &[
            "hotwash-bake",
            "hotwash_store",
            "hotwash_server",
            "hotwash-synth",
        ],
    ),
];

/// Every violation of the rules table, one line each, sorted.
pub fn violations(crates: &BTreeMap<String, Links>) -> Vec<String> {
    let mut out = Vec::new();
    for (krate, links) in crates {
        let Some(rule) = RULES.iter().find(|r| r.krate == krate) else {
            out.push(format!("{krate} is not in the rules table"));
            continue;
        };
        for dep in &links.own {
            if !rule.own.contains(&dep.as_str()) {
                out.push(format!("{krate} may not depend on {dep}"));
            }
        }
        for library in &links.outside {
            let terrain = TERRAIN.iter().find(|(name, _)| name == library);
            let allowed = terrain.is_none_or(|(_, users)| users.contains(&krate.as_str()));
            if !allowed || !rule.outside.allows(library) {
                out.push(format!("{krate} may not use {library}"));
            }
        }
        // A plugin's server side builds without the web framework.
        if krate.starts_with("hotwash_plugin_") && links.native.contains("leptos") {
            out.push(format!("{krate} may use leptos only for wasm32"));
        }
    }
    out.sort();
    out
}

/// The source files (path, text) outside web's renderer that name a deck.gl package or bind
/// JavaScript, which is how Rust would reach the renderer's bundle.
pub fn renderer_leaks(files: &[(String, String)]) -> Vec<String> {
    const WAYS: &[&str] = &[
        "@deck.gl/",
        "deck.gl/",
        "deck.gl@",
        "'deck.gl'",
        "\"deck.gl\"",
        "wasm_bindgen(module",
        "wasm_bindgen(raw_module",
        "wasm_bindgen(inline_js",
        "js_namespace",
    ];
    const HOME: &[&str] = &[
        "crates/web/js/",
        "crates/web/src/render.rs",
        "crates/web/src/render/",
    ];
    files
        .iter()
        .filter(|(path, _)| !HOME.iter().any(|h| path.starts_with(h)))
        .filter(|(_, text)| WAYS.iter().any(|w| text.contains(w)))
        .map(|(path, _)| {
            format!("{path} reaches for deck.gl or JavaScript; only web's renderer may")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|s| (*s).to_owned()).collect()
    }

    /// Crates with their own-crate and outside dependencies; `leptos` for the browser only.
    fn graph(crates: &[(&str, &[&str], &[&str])]) -> BTreeMap<String, Links> {
        crates
            .iter()
            .map(|(k, own, outside)| {
                let links = Links {
                    own: set(own),
                    outside: set(outside),
                    native: set(outside).into_iter().filter(|l| l != "leptos").collect(),
                };
                ((*k).to_owned(), links)
            })
            .collect()
    }

    #[test]
    fn allowed_links_pass() {
        let g = graph(&[
            ("hotwash_format", &[], &["serde_json"]),
            ("hotwash_writer", &["hotwash_format"], &["parquet"]),
            ("hotwash", &["hotwash_format", "hotwash_writer"], &[]),
            ("hotwash-bake", &[], &["arma_terrain", "arma_terrain_pack"]),
            ("hotwash-synth", &["hotwash_format", "hotwash_writer"], &[]),
            (
                "hotwash_plugin_core",
                &["hotwash_plugin_api"],
                &["leptos", "serde_json"],
            ),
            ("hotwash_server", &["hotwash_store"], &["arma_terrain_pack"]),
            ("xtask", &[], &[]),
        ]);
        assert_eq!(violations(&g), Vec::<String>::new());
    }

    #[test]
    fn forbidden_link_is_reported() {
        let g = graph(&[
            ("hotwash_format", &["hotwash_writer"], &[]),
            ("hotwash_writer", &[], &[]),
        ]);
        assert_eq!(
            violations(&g),
            vec!["hotwash_format may not depend on hotwash_writer"]
        );
    }

    #[test]
    fn a_forbidden_outside_library_is_reported() {
        for (krate, library) in [
            ("hotwash_view_core", "leptos"),
            ("hotwash_plugin_ace", "parquet"),
            ("hotwash_web", "parquet"),
            ("hotwash_web", "axum-core"),
            ("hotwash_server", "leptos_axum"),
            ("hotwash_writer", "arma_terrain"),
            ("hotwash-view", "arma_terrain_pack"),
        ] {
            assert_eq!(
                violations(&graph(&[(krate, &[], &[library])])),
                vec![format!("{krate} may not use {library}")]
            );
        }
    }

    #[test]
    fn a_plugins_leptos_is_for_the_browser_only() {
        let mut g = graph(&[("hotwash_plugin_core", &[], &["leptos"])]);
        if let Some(links) = g.get_mut("hotwash_plugin_core") {
            links.native = set(&["leptos"]);
        }
        assert_eq!(
            violations(&g),
            vec!["hotwash_plugin_core may use leptos only for wasm32"]
        );
    }

    #[test]
    fn unknown_crate_is_reported() {
        let g = graph(&[("viewer", &[], &[])]);
        assert_eq!(violations(&g), vec!["viewer is not in the rules table"]);
    }

    #[test]
    fn only_the_renderer_reaches_deck_gl() {
        let leaks = |path: &str, text: &str| renderer_leaks(&[(path.to_owned(), text.to_owned())]);
        let ways = [
            "import {Deck} from '@deck.gl/core';",
            "import {Deck} from 'deck.gl';",
            "import {Deck} from \"deck.gl/dist\";",
            "<script src=\"https://unpkg.com/deck.gl@latest/dist.min.js\">",
            "#[wasm_bindgen(module = \"/js/render.js\")]",
            "#[wasm_bindgen(js_namespace = deck)]",
        ];
        for text in ways {
            for path in ["crates/server/index.html", "crates/web/src/player.rs"] {
                assert_eq!(
                    leaks(path, text),
                    vec![format!(
                        "{path} reaches for deck.gl or JavaScript; only web's renderer may"
                    )],
                    "{text}"
                );
            }
            for home in [
                "crates/web/src/render.rs",
                "crates/web/src/render/layers.rs",
                "crates/web/js/src/render.js",
            ] {
                assert_eq!(leaks(home, text), Vec::<String>::new(), "{text}");
            }
        }
        let prose = leaks("crates/web/src/page.rs", "// the map is drawn by deck.gl");
        assert_eq!(prose, Vec::<String>::new());
    }
}
