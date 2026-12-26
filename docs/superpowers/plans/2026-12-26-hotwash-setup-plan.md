# Hotwash setup (repos, rules, mise, issues) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Three new public repos (`hotwash`, `arma-terrain`, `tss-ui`) holding only agent rules and mise setup, plus the issues of the design across all affected repos.

**Architecture:** No product code. Each repo gets README, licences, `AGENTS.md`, `CLAUDE.md`, `mise.toml`, `rust-toolchain.toml`, hk hooks, typos and gitleaks config, and a working `mise run check` for what exists (spelling, secrets, private names). Issues carry the design's work items.

**Tech Stack:** mise, hk (pkl), typos, gitleaks, gh CLI. Rust toolchain pinned for later crates.

**Spec:** `2026-12-26-hotwash-design.md` (same folder; committed to `hotwash/docs/superpowers/specs/` in Task 1).

## Global Constraints

- The companion tool's name (and its repo name, its viewer name, its map cache name) never appears in any public repo, issue, commit message or doc. Public wording: "a private companion tool". Issues in the companion tool's own private repo may use it.
- No game-derived data, real runs, host names, IPs, passwords, player names or Steam IDs in any public repo or issue.
- Public texts in English.
- Licence: MIT OR Apache-2.0 (files `LICENSE-MIT`, `LICENSE-APACHE`; copyright holder "brainslush").
- Toolchain values copied from tss-page: rust `1.100.0` (`rustfmt`, `clippy`, target `wasm32-unknown-unknown`, profile minimal, `mr_boxington = true`), `mr-boxington = "1.30.0"`, `hk = "2.12.0"`, `pkl = "0.33.0"`, `typos = "1.52.2"`, `cargo-deny = "0.20.2"`, nextest `cargo-nextest-0.9.152`, `cargo-machete 0.9.2`. hotwash also: HEMTT `1.23.1` (as in the recorder repo). gitleaks: `github:gitleaks/gitleaks`, the latest release at execution (`mise ls-remote github:gitleaks/gitleaks | tail -1`), pinned exactly.
- Leptos for tss-ui pinned `=0.8.23` (same as tss-page) once crates exist; noted in AGENTS.md only.
- In every new local repo, before the first commit: `git config user.email` = the GitHub noreply address of `brainslush` (`gh api user --jq '"\(.id)+\(.login)@users.noreply.github.com"'`).
- Commit trailer: `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` and `Claude-Session: https://claude.ai/code/session_01548BUd9PfqVoa4ZsTPM4vb`.
- Each outward step (`gh repo create`, `git push`, each batch of issues, closing or commenting in an existing repo) is confirmed with the owner right before it runs.
- Local clones go to `~/gitprojects/<repo>`.

## Review Focus

1. A private name leaking through a file the grep skipped (hidden files, `.github/`, commit messages): `check:private` scans the whole tree incl. hidden files, and Task 1–3 verification also greps `git log --format=%B`.
2. `mise run check` failing on a fresh clone without the git-ignored `.private-words` file: `check:private` prints "skipped: no .private-words" and exits 0.
3. gitleaks flag names differ between versions: the step runs `gitleaks git --help` and uses the flags that version has.
4. Issue text copied from the private recorder repo carrying old names, `aar_` hints or links into private repos: Task 4 greps every issue body file before creating it.
5. Issues created twice after a partial failure: issue bodies live as files, and the create step skips titles that already exist (`gh issue list --search "in:title <title>"`).

---

### Task 1: hotwash repo with rules and mise

**Files (in `~/gitprojects/hotwash`):**
- Create: `README.md`, `LICENSE-MIT`, `LICENSE-APACHE`, `.gitignore`, `AGENTS.md`, `CLAUDE.md`, `mise.toml`, `rust-toolchain.toml`, `hk.pkl`, `typos.toml`, `.gitleaks.toml`, `scripts/check-private.sh`
- Create: `docs/superpowers/specs/2026-12-26-hotwash-design.md` (the spec), `docs/superpowers/plans/2026-12-26-hotwash-setup-plan.md` (this plan)

**Decisions per file:**
- `README.md`: what hotwash is (Arma 3 recorder addon and extension, a web viewer with plugins, a map baker), status "setting up; code not moved in yet", licence line. No private names.
- `.gitignore`: `/target`, `.private-words`, `mise.local.toml`, `.worktrees/`, `*.hemttprivatekey`, `/.hemttout`, `/include`, `/.local`.
- `rust-toolchain.toml`: same as tss-page plus target `x86_64-pc-windows-msvc` (extension, baker).
- `mise.toml`: `min_version = "2026.9.2"`; the tools of Global Constraints; tasks `check:typos` (`typos`), `check:gitleaks` (gitleaks over the git history, redacted, no banner), `check:private` (`scripts/check-private.sh`), `check` (`depends = ["check:*"]`); `[hooks] postinstall = "hk install"`. A comment says the Rust check tasks (fmt, clippy, clippy-wasm, nextest, deny, machete, arch, `test:changed`) come with the first crate.
- `scripts/check-private.sh`: reads `.private-words` (one word per line, case-insensitive, `#` comments); if missing, prints `skipped: no .private-words` and exits 0; otherwise runs `rg -i -n --hidden -g '!.git' -g '!.private-words' -F -f <words>` over the repo and over `git log --all --format=%B`, exits 1 on any hit.
- `hk.pkl`: hk 2.12.0 like tss-page; pre-commit and check steps: `typos`, gitleaks on staged changes, `scripts/check-private.sh`.
- `typos.toml`: `extend-exclude = ["Cargo.lock"]`; words `dbe` (Sahrani world name), `PN` (as tss-page).
- `.gitleaks.toml`: `[extend] useDefault = true`.
- `CLAUDE.md`: exactly `@AGENTS.md`.
- `AGENTS.md` sections, in this order (content from spec §6–§7):
  1. What it is, in three lines; design link.
  2. Vocabulary: **run** (one recorded mission, Parquet format v1), **table** (`<namespace>.<name>`, e.g. `core.unit`), **plugin** (recorder side: SQF or native writer; viewer side: a Rust crate), **map pack** (baked terrain data), **companion tool** (a private project using hotwash crates; never named).
  3. Planned crate layout and the arch rules table (spec §6, §7): recorder crates never depend on viewer crates; `view_core` no I/O, no UI framework; plugins depend only on `plugin_api` and `format`; only `web::render` touches deck.gl; only `baker` depends on `arma-terrain`. "Adding a crate requires adding it here and to the xtask rules table."
  4. Parse, don't validate (the tss-page section, with examples from this domain: a `MissionTime` ms newtype, a `TableName` parser).
  5. Tests: the four rules of spec §7 verbatim (what, how many, when, review). Until `test:changed` exists: `mise exec -- cargo nextest run -p <crate>`.
  6. The gate and workflow: definition of done `mise run check`; cargo only through mise; hk not bypassed; commits; never push unless asked; releases by prefixed tags (`recorder-v`, `viewer-v`, `bake-v`).
  7. Public repo rules: the Global Constraints' first two bullets; `.private-words` usage.
  8. Rust guidelines table (copy of tss-page's, M-UNSAFE amended: unsafe allowed only at the extension's FFI boundary with `// SAFETY:` comments).

- [ ] **Step 1:** `mkdir ~/gitprojects/hotwash && git init -b main`, set `user.email` (Global Constraints). Write the files above.
- [ ] **Step 2:** Write `.private-words` locally with the companion tool's names (its short name, its repo name, its viewer and map cache names, the private recorder repo's name) and the owner's private email.
- [ ] **Step 3:** `gitleaks git --help`; set the hk and mise gitleaks commands to that version's flags.
- [ ] **Step 4:** Run `mise trust && mise install && mise run check`. Expected: exit 0, `check:private` reports no hits. Then put a private word into a scratch file, run `mise run check:private`, expect exit 1, delete the file. Move `.private-words` away, run it, expect `skipped`, move it back.
- [ ] **Step 5:** Commit: `Set up rules and mise` (the spec and plan in the same commit). Run `scripts/check-private.sh` again (now covers the commit message).
- [ ] **Step 6 (confirm first):** `gh repo create brainslush/hotwash --public --source . --description "Arma 3 after-action recorder and viewer"` and `git push -u origin main`.

### Task 2: arma-terrain repo with rules and mise

**Files (in `~/gitprojects/arma-terrain`):** the same set as Task 1 minus the spec and plan (link to hotwash's spec instead). Differences:
- `README.md`: a Rust library that reads Arma 3 terrain data (PBO, WRP, P3D, heights, roads, objects, forest, buildings) from a game install and mod folders; status "setting up".
- `rust-toolchain.toml`: no extra targets beyond tss-page's (wasm stays, for map code in browsers later).
- `mise.toml`: no HEMTT.
- `AGENTS.md`: vocabulary (**terrain**, **world** (WRP), **model** (P3D), **object class**: tree, bush, rock, wall, building, other); rules: no dependency on hotwash or any viewer; game files are read, never copied into the repo; fixtures are synthetic (built in tests) or from the VR world only; `arma-file-formats` comes from the brainslush fork by git until upstream has the fixes, so crates.io publishing waits; public API returns own types, never `arma-file-formats` types (M-DONT-LEAK-TYPES); test and public-repo rules as Task 1.

- [ ] **Step 1:** init, `user.email`, write files, copy `.private-words`.
- [ ] **Step 2:** `mise trust && mise install && mise run check`. Expected: exit 0.
- [ ] **Step 3:** Commit `Set up rules and mise`; re-run `scripts/check-private.sh`.
- [ ] **Step 4 (confirm first):** `gh repo create brainslush/arma-terrain --public --source . --description "Read Arma 3 terrain data in Rust"`, push.

### Task 3: tss-ui repo with rules and mise

**Files (in `~/gitprojects/tss-ui`):** same set as Task 2. Differences:
- `README.md`: Leptos components and CSS in the Tactical Stealth Squad terminal look (Commit Mono, square corners, three colour schemes); used by tss-page and hotwash; name may change later.
- `mise.toml`: also `node = "22.23.5"` (gallery screenshots and layout checks later).
- `AGENTS.md`: components take all text as props (no i18n inside); Leptos pinned `=0.8.23`, moved in lockstep with tss-page; no dependency on tss-page or hotwash; every component appears in the gallery in every scheme; CSS class names are the public contract (renames are breaking); test and public-repo rules as Task 1.

- [ ] **Step 1:** init, `user.email`, write files, copy `.private-words`.
- [ ] **Step 2:** `mise trust && mise install && mise run check`. Expected: exit 0.
- [ ] **Step 3:** Commit, re-run `scripts/check-private.sh`.
- [ ] **Step 4 (confirm first):** `gh repo create brainslush/tss-ui --public --source . --description "Leptos components in the TSS terminal look"`, push.

### Task 4: hotwash milestones and issues

**Files:** `<scratchpad>/issues/hotwash/NN-<slug>.md` (one body per issue, first line `# <title>`, then `milestone: <name>`), `<scratchpad>/issues/create.sh` (creates milestones if missing, then each issue unless one with that title exists).

Milestones: `M1 Recorder moved in`, `M2 Map packs and baker`, `M3 Viewer 2D replay`, `M4 ACE medical complete`, `M5 Statistics per player`, `Later`.

Issues (title → milestone; body = the matching spec section, its done check, and links to other new issues by title):
1. Move the recorder code in → M1 (spec §6.1, §9; done: `check:private` clean, all mise check tasks incl. pedantic clippy, arch, machete; list of mission CBA settings to rename).
2. `test:changed` task through xtask → M1.
3. CI running `mise run check` and the Windows build → M1.
4–8. Recreated open recorder issues, rewritten neutrally: real session check on the Windows server → M1; ACE treatments and vitals → M4; statistics per player → M5; projectile paths, KAT medical detection, knowledge polls plugin → Later (one issue each). Source: the private repo's issues; bodies rewritten, never copied.
9. Map pack format v1 and `docs/mappack.md` → M2.
10. Baker CLI for Windows → M2.
11. Viewer workspace: crates and arch rules → M3.
12. Upload API (signed, resumable) → M3.
13. Slice API and `docs/api.md` → M3.
14. Web shell (Leptos, tss-ui, run list, timeline, URL state) → M3.
15. 2D render bridge on deck.gl → M3.
16. Plugin API, core as a plugin, table inspector, `docs/plugins.md` → M3.
17. ACE plugin → M3.
18. Performance budgets as browser tests → M3.
19. Container image and release → M3.
20. Live view for admins → Later. 21. Synced review → Later. 22. 3D view (man's-eye and free camera), starting with a deck.gl vs three.js spike → Later.

- [ ] **Step 1:** Write the bodies. Run `check-private.sh`-style grep with `.private-words` over the issues folder, plus `rg -n 'aar_|github.com/brainslush/(?!hotwash|arma-terrain|tss-ui|tss-page|tss-gameserver-agent)' -P`. Expected: no hits.
- [ ] **Step 2 (confirm first):** run `create.sh hotwash`. Expected: `gh issue list -R brainslush/hotwash --limit 50 | wc -l` = 22.

### Task 5: arma-terrain and tss-ui issues

arma-terrain: Extract the terrain readers (from "an existing private tool"; spec §6.4; synthetic fixtures) · `test:changed` task · CI · Publishing to crates.io once the fork is no longer needed.
tss-ui: Move the components and CSS out of tss-page (spec §6.7) · Gallery with layout and screenshot checks · `test:changed` task · CI.

- [ ] **Step 1:** Write bodies, grep as Task 4 Step 1.
- [ ] **Step 2 (confirm first):** create. Expected: 4 issues in each.

### Task 6: issues in the existing repos

- [ ] **Step 1:** `gh repo view <repo> --json visibility` for tss-page, tss-gameserver-agent, tss-infra, the companion tool's repo, the private recorder repo. Non-private repos get neutral wording.
- [ ] **Step 2:** Write bodies:
  - tss-page: Use the tss-ui crate (spec §6.6; done: layout sweep and shots unchanged) · Test rules and `test:changed` (spec §7) · a comment on #39 with the matching rule (game server plus start time via the viewer's run list).
  - tss-gameserver-agent: Upload finished runs to the viewer · Bake map packs for unknown terrains when idle · Upload and bake state in the status (spec §6.5).
  - tss-infra: Viewer container at `aar.tactical-stealth-squad.de` with a volume and the agent key (spec §6.8).
  - companion tool repo (name allowed): Write records through hotwash's writer crate · Import old runs · Use arma-terrain for map reading · Private viewer build with its own plugin.
  - private recorder repo: a comment on "Pick the project's final name" (picked: hotwash, new public repo) and close it; a comment on each open issue naming the hotwash issue that replaces it; archive the repo only after Task 4's issue 1 is done (not in this plan).
- [ ] **Step 3:** grep the public bodies as Task 4 Step 1.
- [ ] **Step 4 (confirm first):** create and comment. Expected: counts per repo as listed; #39 has the new comment.
