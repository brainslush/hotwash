# test:changed (issue #2)

**Intent.** Agents test while they work and run the full gate once at the end (AGENTS.md, Tests).
`mise run test:changed` runs only the tests a change can affect.

**Goal.** The tests of the crates changed since the fork point with `main`, and of every workspace
crate that depends on them. Done when a change in one leaf crate runs only that crate's tests and
a change in `format` runs every crate depending on it.

**Non-goals.** Test-level selection; caching results; CI use (CI runs `mise run check`).

**Approaches.**
- Chosen: `xtask` finds the changed crates and the crates that depend on them, and runs nextest
  on exactly those. The owner approved the short design.
- Not chosen: a shell script in `mise.toml`. The file-to-crate mapping and the dependency closure
  need `cargo metadata` parsing, which xtask already does for `arch-check`.

**Design.**
- Changed files: `git diff --name-only $(git merge-base main HEAD)` (commits, staged and unstaged)
  plus untracked files (`git ls-files --others --exclude-standard`).
- File to crate: the workspace crate whose folder holds the file (from `cargo metadata`).
- Outside the crates: `docs/format.md` belongs to `format` (its contract test reads it). The
  workspace `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `clippy.toml` and
  `.config/nextest.toml` select every crate. Any other file selects nothing.
- Nothing selected: say so, exit 0.
- One table test of the selection.
- AGENTS.md loses its "until that task exists" note.

**Left to the builder.** How the selection reaches nextest; names inside xtask.
