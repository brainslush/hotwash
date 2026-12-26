# test:changed Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `mise run test:changed` runs nextest for the changed workspace crates and every crate depending on them.

**Architecture:** A pure function in `xtask/src/changed.rs` turns changed paths, crate folders and the dependency graph into a selection; `xtask test-changed` gathers the inputs from git and `cargo metadata` and runs `cargo nextest run -p ...`.

**Tech Stack:** Rust (xtask, serde_json), git, cargo-nextest 0.9.152, mise.

**Spec:** `docs/superpowers/specs/2026-12-26-test-changed-design.md`

## Global Constraints

- Run cargo only through `mise exec --` or `mise run`.
- No new dependencies in xtask (serde_json only).
- Workspace lints: no `unwrap`/`expect` outside tests, pedantic clippy clean.
- One table test for the selection rule (AGENTS.md test rules); no test of git or nextest.

## Review Focus

1. A path that shares a prefix with a crate folder (`crates/formatx/a.rs` vs `crates/format`): must not select `format`. Case in the table test.
2. A crate reached only through a dev-dependency (a crate whose tests use `format`): counts as dependent for testing. Case in the table test.
3. A deleted file (in `git diff`, gone from disk): still maps to its crate. Covered by mapping paths without touching the disk.
4. No `main` branch (detached clone): `git merge-base` fails; select every crate and say why, never "nothing".
5. A file in the excluded `tools/loadtest/ext`: selects nothing. Case in the table test.

---

### Task 1: Selection and the task

**Files:**
- Create: `xtask/src/changed.rs`
- Modify: `xtask/src/main.rs` (subcommand `test-changed`; `workspace_links` gains a flag to include dev dependencies, and returns each crate's folder relative to the workspace root)
- Modify: `mise.toml` (task `test:changed`), `AGENTS.md` (Tests: drop "Until that task exists: ...")

**Interfaces:**
- Produces: `pub enum Selection { All, Crates(BTreeSet<String>) }` (an empty set means nothing to run) and
  `pub fn select(changed: &[&str], dirs: &BTreeMap<String, String>, deps: &BTreeMap<String, BTreeSet<String>>) -> Selection`
  where `dirs` maps crate name to folder (`crates/format`), `deps` maps crate to the workspace crates it depends on (normal, build and dev).

- [ ] **Step 1: Write the failing test** `changed::tests::selection_follows_the_rules` with a graph `format <- writer <- extension`, `synth -> {format, writer}`, `writer` dev-depends on nothing extra, `probe` dev-depends on `format`, folders `crates/format`, `crates/writer`, `crates/extension`, `tools/synth`, `tools/probe`. Cases:
  - `["crates/extension/src/lib.rs"]` → `Crates{extension}`
  - `["crates/format/src/core.rs"]` → `Crates{format, writer, extension, synth, probe}`
  - `["docs/format.md"]` → same as the line above
  - `["Cargo.lock"]`, `["Cargo.toml"]`, `["rust-toolchain.toml"]`, `["clippy.toml"]`, `[".config/nextest.toml"]` → `All`
  - `["crates/formatx/a.rs"]`, `["addons/main/x.sqf"]`, `["tools/loadtest/ext/src/lib.rs"]`, `[]` → `Crates{}`
- [ ] **Step 2: Run** `mise exec -- cargo nextest run -p xtask`. Expected: does not compile (no `changed` module) or FAIL.
- [ ] **Step 3: Implement `select`**: map each path to the crate whose folder is a path-component prefix (`dir + "/"`), plus the table above; then the reverse closure over `deps`.
- [ ] **Step 4: Run** `mise exec -- cargo nextest run -p xtask`. Expected: 4 tests pass.
- [ ] **Step 5: Wire `test-changed`**: changed paths from `git merge-base main HEAD`, `git diff --name-only <base>`, `git ls-files --others --exclude-standard`; if the merge base fails, print why and use `All`. Print the selection. `Crates{}`: print "no crate changed", exit 0. Otherwise run `$CARGO nextest run --locked --no-tests=pass` with `--workspace` or `-p <crate>` per crate, passing extra arguments through; exit with its code. mise task: `cargo run -q --locked -p xtask -- test-changed`.
- [ ] **Step 6: Check by hand**, on scratch edits reverted afterwards: a comment touched in `crates/extension/src/lib.rs` → output selects `hotwash` only; in `crates/format/src/lib.rs` → `hotwash_format`, `hotwash_writer`, `hotwash`, `hotwash-synth`; with no change → "no crate changed".
- [ ] **Step 7: Run** `mise run check`. Expected: exit 0.
- [ ] **Step 8: Commit** "Add test:changed".
