# Move the recorder in (hotwash #1) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** hotwash builds and records exactly like the private recorder repo at 410122b, under the hotwash names, with no private names and the full gate green.

**Architecture:** A fresh copy of the private repo's tree (no history) on branch `move-recorder`, moved into hotwash's layout, then renamed and cleaned, then put under the strict gate. Behaviour and recorded data stay the same; the 85 existing tests are the safety net throughout.

**Tech Stack:** Rust 1.100.0 (arma-rs 1.13, arrow/parquet 60), SQF with CBA (HEMTT 1.23.1), mise, hk, nextest, cargo-deny, cargo-machete, DuckDB for the probe checks.

**Spec:** `docs/superpowers/specs/2026-12-26-move-recorder-design.md` (parent: `docs/superpowers/specs/2026-12-26-hotwash-design.md` §6.1, §9).

## Global Constraints

- Source: the private recorder repo's `main` at `410122b`; a local clone exists at `/tmp/claude-1000/s/188665224674/scratchpad/m1move`. Copy files, never history (`git archive 410122b | tar -x`).
- Not copied: `docs/plans/` (the finished M1 plan), `.github/` (CI is #3), `Cargo.lock` is copied (same dependency versions).
- No private name in any file, commit message or PR text. `.private-words` (git-ignored) lists them; hk runs `scripts/check-private.sh --staged` before each commit. Never bypass hk.
- Table names, columns, versions and file names inside a run do not change. `docs/format.md` content changes only in names of code (crate, extension, SQF functions, env vars).
- Rename map, exact: SQF prefix and globals `aar_` → `hotwash_` (in `addons/ace`: `aar_ace_` → `hotwash_ace_`); HEMTT `prefix = "hotwash"`, `name = "hotwash"`, `author = "brainslush"`; addon folders `addons/aar` → `addons/main`, `addons/aar_ace` → `addons/ace`; PBOs `hotwash_main.pbo`, `hotwash_ace.pbo`; extension crate and lib `aar` → `hotwash`, files `hotwash_x64.so` / `hotwash_x64.dll`, SQF call `"hotwash" callExtension`; crates `aar_format` → `hotwash_format` (dir `crates/format`), `aar_writer` → `hotwash_writer` (dir `crates/writer`), `aar-synth` → `hotwash-synth` (dir `tools/synth`); extension dir `extension` → `crates/extension`; env `AAR_RUNS` → `HOTWASH_RUNS`, `AAR_MOD` → `HOTWASH_MOD` (default `@hotwash`), build env `AAR_GIT`/`AAR_DIRTY` → `HOTWASH_GIT`/`HOTWASH_DIRTY`; default runs folder `aar-runs` → `hotwash-runs`; log tag `[aar]` → `[hotwash]`; `docs/design.md` → `docs/recorder.md`.
- The double-recording check against the companion tool's recorder is deleted (in `fnc_start.sqf` and the probe mission's mode for it), not generalised.
- Toolchain 1.100.0 (`rust-toolchain.toml` already pins it, plus `x86_64-pc-windows-msvc`). Edition stays 2021.
- Lints in the workspace `Cargo.toml`: `[workspace.lints.rust] unsafe_code = "forbid"`; `[workspace.lints.clippy] pedantic = { level = "warn", priority = -1 }`, `unwrap_used = "deny"`, `expect_used = "deny"`; `clippy.toml`: `allow-unwrap-in-tests = true`, `allow-expect-in-tests = true`. Every crate has `[lints] workspace = true`. The extension may override `unsafe_code` only if arma-rs's macros need it, with a reason comment.
- Commits: short imperative subject, trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` and `Claude-Session: https://claude.ai/code/session_01548BUd9PfqVoa4ZsTPM4vb`.
- Cargo only through `mise exec --` or `mise run`.

## Review Focus

1. A renamed SQF function still called by its old name somewhere (a string in `format`, `call compile`, CBA settings, `XEH_PREP.hpp`): Task 2 greps the whole tree for `\baar` (case-insensitive) after the rename and every hit is either gone or listed in the ledger as intended.
2. A probe or test still expecting the old file names (`libaar.so`, `aar_x64`, `aar_aar.pbo`, `aar-runs`): the same grep, plus the test run.
3. Lint fixes that change behaviour (a cast replaced by a checked conversion that now errors, an `unwrap` replaced by a silent default): each such fix returns an error or keeps the old value, and the 85 tests stay green.
4. `deploy.sh` deploying the old DLL under the new name or skipping a rename: Task 4 checks the mod folder's file list.
5. The existing real run (recorded with 410122b): readable by the renamed crates, because only code names changed. Task 1 adds no test for it (the run never enters the repo); Task 4's probe run produces a run whose `run.json` and table names match the format doc unchanged.

---

### Task 1: Copy the tree into the hotwash layout

**Files:** all source files of the private repo at 410122b, moved to: `crates/format/`, `crates/writer/`, `crates/extension/`, `tools/{synth,loadtest,probes,dev}/`, `addons/aar/`, `addons/aar_ace/` (renamed in Task 2), `docs/{format.md,plugins.md,design.md,results/,data/}`, `.hemtt/`, `mod.cpp`, `Cargo.toml`, `Cargo.lock`, `tools/README.md`. Merge, do not overwrite: `.gitignore`, `mise.toml`, `rust-toolchain.toml`, `README.md` (hotwash's stay; the private ones' entries are added).

- [ ] **Step 1:** `git -C /tmp/claude-1000/s/188665224674/scratchpad/m1move archive 410122b | tar -x -C <tmpdir>`; move the parts into the layout above; drop `docs/plans/`, `.github/`.
- [ ] **Step 2:** Fix the path dependencies and workspace members for the new dirs (`crates/format`, `crates/writer`, `crates/extension`, `tools/synth`; `exclude = ["tools/loadtest/ext"]`). Merge the private `mise.toml` tasks (build-ext, build-ext-windows, build-mod, get-cba, get-ace, get-duckdb, deploy) and its `[env]` into hotwash's, paths adjusted.
- [ ] **Step 3:** Run `mise exec -- cargo nextest run --workspace --no-tests=pass`. Expected: 85 passed.
- [ ] **Step 4:** Commit `Copy the recorder into the hotwash layout` with `--no-verify` NOT allowed: the private-words hook will fail on this commit. So Steps 1–3 stay uncommitted and Task 2 follows directly; the first commit is at the end of Task 2. (Ruling in advance: Tasks 1 and 2 share one commit.)

### Task 2: Rename and remove the private names

**Files:** every file from Task 1.

- [ ] **Step 1:** Apply the rename map of Global Constraints (folders, crate names, `use` paths, SQF `PREFIX`, `$PBOPREFIX$` files `z\hotwash\addons\main` and `z\hotwash\addons\ace`, CBA setting names, `callExtension` name, env vars, docs). In tests, the companion tool's plugin table name becomes `example.pick`.
- [ ] **Step 2:** Delete the double-recording check in `addons/main/functions/fnc_start.sqf` and its probe mode (`rec_check.VR/functions/fn_preInit.sqf`, `initServer.sqf`, `rec_check.sh`); docs drop it.
- [ ] **Step 3:** Rewrite every comment and doc line that names the companion tool or says code was ported from it: state what the code does, not where it came from.
- [ ] **Step 4:** Run `scripts/check-private.sh`. Expected: `no private words`. Run `grep -r -n -i -I -E '\baar|aar_|_aar|libaar' --exclude-dir=.git --exclude-dir=target .`. Expected: no output, or only lines recorded in the ledger as intended (for example none).
- [ ] **Step 5:** Run `mise exec -- cargo nextest run --workspace`. Expected: 85 passed. Run `mise run get-cba` (headers only if no server: `tools/dev/get_cba.sh --headers-only`) and `mise run build-mod`. Expected: `.hemttout/build/addons/hotwash_main.pbo` and `hotwash_ace.pbo` exist.
- [ ] **Step 6:** Commit `Move the recorder in from the private repo`. Expected: hk passes (typos, gitleaks, private).

### Task 3: The strict gate

**Files:** `Cargo.toml` (workspace lints, `[workspace.package]` edition and licence `MIT OR Apache-2.0`), every crate's `Cargo.toml` (`[lints] workspace = true`, `license.workspace = true`), `clippy.toml`, `deny.toml`, `mise.toml` (tasks `check:fmt`, `check:clippy`, `check:test`, `check:deny`, `check:machete`, `check:arch`, values as tss-page's but without wasm and e2e), `hk.pkl` (pre-commit adds `cargo_fmt` and clippy through `mise exec`, as tss-page), `xtask/` (new crate), the files with lint findings.

**Interfaces:** Produces `cargo run -q --locked -p xtask -- arch-check`, exit 0 when every workspace crate's normal and build dependencies on workspace crates are allowed, exit 1 with one line per violation `<crate> may not depend on <dep>`.

Arch rules for now: `hotwash_format` → none; `hotwash_writer` → `hotwash_format`; `hotwash` (extension) → `hotwash_format`, `hotwash_writer`; `hotwash-synth` → `hotwash_format`, `hotwash_writer`; `xtask` → none. An unknown workspace crate is a violation (`<crate> is not in the rules table`).

- [ ] **Step 1: Write the failing tests** in `xtask/src/arch.rs`: `allowed_links_pass` (the table above, a graph of exactly those links → no violations), `forbidden_link_is_reported` (`hotwash_format` → `hotwash_writer` → `["hotwash_format may not depend on hotwash_writer"]`), `unknown_crate_is_reported` (`viewer` → `["viewer is not in the rules table"]`). The check function: `pub fn violations(links: &BTreeMap<String, BTreeSet<String>>) -> Vec<String>`; `main` builds the map from `cargo metadata --format-version 1 --no-deps`.
- [ ] **Step 2:** Run `mise exec -- cargo nextest run -p xtask`. Expected: FAIL (not implemented).
- [ ] **Step 3:** Implement `violations` and `main`.
- [ ] **Step 4:** Run it again. Expected: 3 passed. `mise run check:arch`. Expected: exit 0.
- [ ] **Step 5:** Turn on the lints; run `mise run check:clippy`. Expected: the 86 findings (54 unwrap/expect, casts, two functions of about 290 lines, small ones). Fix each: `unwrap`/`expect` → `?` with a typed error, or, where a failure is a bug, `#[expect(clippy::expect_used, reason = "...")]`; casts → `try_from` with an error, or `#[expect]` with the reason the value fits; the long functions split into named steps.
- [ ] **Step 6:** `mise run check`. Expected: exit 0 (fmt, clippy, test 88 passed = 85 + 3, deny, typos, machete, arch, gitleaks, private).
- [ ] **Step 7:** Commit `Turn on the strict gate`.

### Task 4: Prove it records, and hand over

- [ ] **Step 1:** `mise run build-ext`, `mise run build-ext-windows`. Expected: `target/release/libhotwash.so`, `target/x86_64-pc-windows-msvc/release/hotwash.dll`.
- [ ] **Step 2:** Dev server: `ARMA_SERVER_DIR` must point to a Linux Arma 3 dedicated server with CBA (none exists on this machine today). **Stop and ask the owner** whether to install one through SteamCMD (anonymous, app 233780, several GB) or to skip the probe run here and test on the Windows game server after merge. If installed: `mise run get-cba && mise run deploy && tools/probes/rec_check.sh 12`. Expected: the script's checks all pass; the mod folder holds `addons/hotwash_main.pbo`, `addons/hotwash_ace.pbo`, `hotwash_x64.so`, `hotwash_x64.dll`, `mod.cpp`; the run's tables are named `core.*` as in `docs/format.md`.
- [ ] **Step 3:** Write the list of CBA settings the game server must rename (old → new, from `addons/main/XEH_preInit.sqf` and `addons/ace`), plus the mod folder rename `@aar` → `@hotwash` and `AAR_RUNS` → `HOTWASH_RUNS`, into the PR text.
- [ ] **Step 4 (confirm first):** push `move-recorder` and open a PR "Move the recorder in" that closes #1, with the list from Step 3.
