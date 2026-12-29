# Hotwash: guide for humans and coding agents

Arma 3 after-action recording and replay: a CBA server addon with an arma-rs extension that records missions as Parquet runs, a web viewer with plugins, and a baker that turns terrains into map packs. One Rust workspace (monorepo). Design (local, not in git): `docs/superpowers/specs/2026-12-26-hotwash-design.md`.

Status: the recorder is in (`crates/format`, `crates/writer`, `crates/extension`, `addons/`, `tools/`) and so is the baker (`crates/baker`). Of the viewer, `view_core`, `plugin_api`, `store` (reading), `server`, the plugins `plugin_core` and `plugin_ace`, the drawing, the table inspector and the page in `web`, and the program `app` are in; uploads come with their issue.

## Vocabulary
- **Run**: one recorded mission, a folder of Parquet tables in format v1 (`docs/format.md` once moved in).
- **Table**: `<namespace>.<name>`, for example `core.unit`. `core` belongs to hotwash; plugins own their namespaces.
- **Plugin**: on the recorder side an SQF plugin or a native writer; on the viewer side a Rust crate compiled into a build.
- **Map pack**: baked terrain data, shared with other tools. The format is defined in `arma-terrain` (`docs/mappack.md` there).
- **Companion tool**: a private project that uses hotwash crates and has its own viewer build. Never named here.

## Crate layout
`hotwash_sheet` (`crates/web/tests/sheet`) is the test page of the drawing, not an example: nothing is copied from it.
| Crate | Owns |
|---|---|
| `format` | run format v1: tables, columns, versions |
| `writer` | writing runs: parts, merge, crash recovery; used by native plugins |
| `extension` | `hotwash_x64` (arma-rs), the SQF-facing commands |
| `baker` | `hotwash-bake`: bakes one terrain into a map pack, using `arma-terrain` |
| `view_core` | playback model: time, interpolation, what exists at time t; no I/O, no UI |
| `store` | finished runs and map packs on disk; later uploads |
| `server` | axum: run list, run details, tables by the minute as Arrow IPC, what may leave a run, and maps in pieces; later uploads |
| `web` | the front end: which pieces of a map a view needs, the ground, `web::render` as the only bridge to deck.gl, the table inspector, and the page with its loop, timeline and links (Leptos) |
| `plugin_api` | the traits a viewer plugin implements |
| `plugin_core` | the `core.*` tables as a plugin |
| `plugin_ace` | the `ace.*` tables as a plugin: who is unconscious; later wounds and causes of death |
| `app` | `hotwash-view`, the public viewer: its plugin list, config, serving the page's files; server and page are one program built twice |
| `hotwash_sheet` | the picture sheet: every kind of layer on a made-up map, and a made-up run with the plugins, for `check:browser` and for looking at |
| `xtask` | repository tooling: the architecture check, `test:changed` |

The SQF addon lives in `addons/` (HEMTT).

## Interfaces
| Interface | State | Issue |
|---|---|---|
| Playback: `view_core` | settled | #12 |
| Viewer plugins: `plugin_api`, `docs/plugins.md` | settled | #12 |
| Finished runs on disk: `store` | settled | #14 |
| Map packs on disk, reading: `store` | settled | #16 |
| Uploads: `store`, `server` | not designed yet | #13 |
| HTTP API: `server`, `docs/api.md` | settled | #14, maps #16 |
| Layers and the map: `plugin_api` (`Layer`, `Tone`), `web::render`, `web::Ground` | settled | #16 |
| Page, timeline, URL: `web`; program and builds of one's own: `app`, `docs/viewer.md` | settled | #15 |
| Core plugin: `plugin_core`; table inspector: `web::Inspector` | settled | #17 |
| What a plugin adds: own symbols, changes to other things, options, marks, facts | settled | #17 |
| Layers a plugin adds to the map itself | approved, not built yet | with its first user |
| ACE plugin: `plugin_ace`, who is unconscious | settled | #17 |
| ACE plugin: `plugin_ace`, all else | not designed yet | #18 |

- **Not designed yet:** propose the interface to the owner and wait for approval before writing code. Do not attach to whatever is there because it is there, and do not add an empty crate for later. With the code, set the row to settled.
- **Approved, not built yet:** the design is there, but only on the owner's machine. Ask the owner for it before writing code, and set the row to settled with the code.
- **Settled:** a change needs the owner's approval too, and changes its doc and tests with it.
- A reviewer checks both.

## Dependency rules (enforced by `mise run check:arch`)
- Recorder crates (`format`, `writer`, `extension`) never depend on viewer crates.
- `view_core` has no I/O and no UI framework.
- Plugins depend only on `plugin_api` and `format`, on `serde_json` for Json columns, and on `leptos` directly if they have a panel (its `view!` macro needs that), for `wasm32` only.
- Only `web::render` touches deck.gl. The check looks in every other Rust, JavaScript, TypeScript and HTML file for its package names and for Rust that binds JavaScript.
- Outside libraries are checked as well: `view_core`, `plugin_api` and the plugins may use only the listed ones, `store`, `server` and `web` not some others.
- Only `baker` depends on the `arma-terrain` readers; `store` and `server` read map packs through its `arma_terrain_pack` crate.
- The rules table already has a row for every planned crate. Adding any other workspace crate requires adding it to the rules table in xtask and to this file.

## Contracts
`docs/format.md`, `docs/api.md` and `docs/plugins.md` are contracts with tests. A change to a contract changes its doc and its tests in the same PR.

## Parse, don't validate
Parse every input once at the boundary into a domain type. Domain types have private fields and a parser returning `Result`; there is no other way to construct them.

```rust
pub struct MissionTime(u64); // milliseconds since mission start

impl TryFrom<i64> for MissionTime {
    type Error = MissionTimeError;
    fn try_from(ms: i64) -> Result<Self, Self::Error> {
        u64::try_from(ms).map(Self).map_err(|_| MissionTimeError::Negative(ms))
    }
}
```

Use enums and typestate for states, so invalid states cannot be represented. Every parser gets `proptest` tests.

Parse Parquet rows, uploads, map pack files, URLs and config this way.

## Tests
- **What to test:** our own decisions only: parsers, rules, format contracts, the playback model. Do not test what a dependency already does (serde, parquet, arrow, axum, Leptos, std). A round trip is tested only for our own formats.
- **How many:** one test per rule, named after the rule. Before adding a test, search the tests for that rule; add a case to an existing table test or proptest instead of writing a near-copy. Test through the crate's public API, not private helpers. A test that repeats another one at a different layer is deleted.
- **When to run:** while working, `mise run test:changed` (the crates changed since `main`, committed or not, and the crates that depend on them; extra arguments go to nextest). `mise run check` runs once, before handing work back or committing. Subagents run only `test:changed`; the agent that coordinates runs the full gate, once. hk runs the fast checks, not the tests.
- **Review:** a reviewer checks new tests against these rules. `cargo-mutants` may be run by hand on one crate to find code no test catches; it is not part of the gate.

## The gate and workflow
- **Definition of done: `mise run check` exits 0.** It runs `check:fmt`, `check:clippy` (pedantic, `-D warnings`), `check:test` (nextest), `check:deny`, `check:machete`, `check:arch` (xtask), `check:typos`, `check:gitleaks` and `check:private`, `check:clippy-wasm` for the code built only for the browser, `check:bundle` (the JavaScript bundle in git is what its source gives) and `check:browser` (Playwright on the picture sheet and the page, with the page's budgets).
- Run cargo only through `mise run ...` or `mise exec -- ...`. The toolchain is pinned in `mise.toml` and `rust-toolchain.toml`.
- Git hooks run through `hk` (fmt, clippy, typos, gitleaks, private names before commit). Do not bypass them.
- Commits: short imperative subject, then a blank line and the trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` when an agent wrote the change. Never push unless asked.
- Designs and implementation plans (`docs/superpowers/`) are working notes: git-ignored, never committed. What others need to know goes into the docs, the contracts and the issues.
- Lints (workspace-wide): `clippy::pedantic` warn, `unsafe_code` forbid, `unwrap_used` and `expect_used` denied outside tests.
- Builds: Windows DLL (extension, cargo-xwin), Windows exe and Linux program (baker), Linux server, wasm (web). Each check task runs only where it applies.
- Releases by prefixed tags: `recorder-vX.Y.Z` (PBO plus DLL), `viewer-vX.Y.Z` (container image), `bake-vX.Y.Z` (both programs).
- Performance budgets of the viewer are browser tests (Altis-sized data); a change that breaks a budget is not done.

## Public repo rules
This repo is public. Nothing may enter it, in files, commit messages, issues or PRs, that:
- names the private companion tool, its repo, its viewer or its map cache. Write "a private companion tool";
- is game-derived data (map packs, models, textures, terrain files) or a real recorded run. Fixtures are synthetic or from the VR world;
- names host names, IPs, passwords, players or Steam IDs.

Public texts are English. `check:private` reads a git-ignored `.private-words` file (one word per line, `#` comments) and fails when a word appears in a file or a commit message. Without the file it is skipped; keep a copy in every working copy.

## Rust guidelines
We follow the [Microsoft Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines). Rules we apply, and how each is checked ("clippy" = the gate catches it, "review" = a reviewer checks it):

| Rule | Checked by |
|---|---|
| M-UNSAFE, M-UNSOUND: no unsafe code, except at the extension's FFI boundary, each block with a `// SAFETY:` comment | clippy (`unsafe_code = "forbid"` everywhere else) |
| M-STATIC-VERIFICATION: use the compiler and lints | clippy (pedantic, `-D warnings`) |
| M-PANIC-ON-BUG: bugs panic, expected failures are errors; no `unwrap`/`expect` in production code | clippy (`unwrap_used`, `expect_used`) |
| M-LINT-OVERRIDE-EXPECT: use `#[expect]`, not `#[allow]` | review |
| M-STRONG-TYPES, M-STRONG-TYPES-GUARD: proper type family, newtypes guard invariants | review |
| M-ERRORS-CANONICAL-STRUCTS: errors are canonical structs or typed enums | review |
| M-DI-HIERARCHY: prefer types over generics, generics over `dyn` | review |
| M-AVOID-STATICS: no global state; wire dependencies in the binary | review |
| M-DONT-LEAK-TYPES: do not leak external types in public APIs | review |
| M-PUBLIC-DEBUG: public types implement `Debug` | review |
| M-LOG-NOT-PRINT: production code uses telemetry, not `println!` | review |
| M-FIRST-DOC-SENTENCE: doc comments start with one short sentence | review |
| M-CARGO-WORKSPACE: shared settings come from the workspace `Cargo.toml` | review |
| M-TAUTOLOGICAL-TESTS: tests must not restate the implementation | review |

Each crate gets its own `AGENTS.md` with its boundaries. Read it before editing the crate.
