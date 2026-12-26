# Move the recorder in (hotwash #1): short design

Date: 2026-12-26. Approved in conversation. Issue: hotwash #1. Parent design: `2026-12-26-hotwash-design.md` §6.1, §9.

## Intent
The recorder (CBA server addon, arma-rs extension, format and writer crates, probes, load test, synthetic-run tool) lives in a private repo. It moves into hotwash so that hotwash builds and records exactly like the private repo does today, under the hotwash name, with no mention of the private companion tool, and with the full gate on.

## Goals, non-goals, anti-goals
- Goals: same behaviour; new names; strict gate green; the private-names check clean.
- Non-goals: CI (#3), `test:changed` (#2), any change to the recorded data.
- Anti-goals: the private repo's history or its old names reaching hotwash; a format change that would make the existing real run unreadable.

## Approaches
- **Fresh copy of the tree, renamed and cleaned in the same change (picked).** One move, nothing old published.
- Copy as is, rename in public afterwards: rejected, the old names would be published.
- Rename in the private repo first, then copy: same result with extra work in a repo that gets archived.

## Decisions
- Source: the private repo's `main` at 410122b, copied without history.
- Layout: `crates/format` (`hotwash_format`), `crates/writer` (`hotwash_writer`), `crates/extension` (crate `hotwash`, builds `hotwash_x64.so` / `hotwash_x64.dll`), `tools/synth`, `tools/loadtest`, `tools/probes`, `tools/dev`; addons `addons/main` and `addons/ace` (HEMTT, PBO prefix hotwash); docs `docs/format.md`, `docs/plugins.md`, `docs/recorder.md` (the recorder design), `docs/results/`, `docs/data/`. The finished M1 plan is not moved.
- Renames: SQF `aar_` → `hotwash_` (functions, CBA settings, globals, the `[aar]` log tag); the extension call name `"aar"` → `"hotwash"`; env `AAR_RUNS` → `HOTWASH_RUNS`, `AAR_MOD` → `HOTWASH_MOD` (`@hotwash`); default runs folder `aar-runs` → `hotwash-runs`. Table names, columns and versions do not change.
- The double-recording check against the companion tool's own recorder is deleted, not generalised (owner: the companion tool's recorder is not used until hotwash is usable; afterwards it writes through hotwash).
- Every mention of the companion tool goes: comments that say where code was ported from, docs, tests (the companion tool's plugin table name becomes a neutral one), probe missions.
- Gate: hotwash's `mise.toml` merged with the recorder's tasks (build-ext, build-ext-windows, build-mod, deploy, get-cba, get-ace, get-duckdb); the Rust check tasks (fmt, clippy pedantic `-D warnings`, nextest, deny, machete, arch) added; workspace lints as in AGENTS.md (`unsafe_code` forbid except the extension's FFI boundary, `unwrap_used`/`expect_used` denied outside tests). Toolchain 1.100.0 (from 1.99.1).
- All lint findings fixed (86 outside tests today: 54 unwrap/expect, of them 36 in the synth tool; casts; two functions of about 290 lines split).
- The arch check (xtask) starts with the recorder rules only: `format`, `writer`, `extension`, `synth` and their allowed links.

## Done when
- `mise run check` exits 0 and `check:private` with a filled `.private-words` finds nothing.
- `mise run build-mod`, `build-ext` and `build-ext-windows` succeed.
- `tools/probes/rec_check.sh` records correctly on the local dev server.
- A list of the CBA settings the game server must rename is in the PR.

## Left to the builder
How to split the long functions; how to fix each cast (checked conversion or `#[expect]` with a reason); the order of commits.
