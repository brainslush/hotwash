# Hotwash: public after-action viewer, map library and UI kit (design)

Date: 2026-12-26. Status: draft for approval. Final home: `docs/superpowers/specs/` in the `hotwash` repo.

## 1. Intent

A private companion tool (another project of the owner) has an after-action viewer (axum plus plain JS and deck.gl) that reads that tool's old recording format. The new recorder (Parquet format v1) replaces that recording. The viewer is wanted again as a **Rust** program that reads format v1 and looks like the TSS page. It lives in public repos, mostly as **personal publicity**: the repos are a showcase.

Use: mostly a personal replay tool for TSS sessions, open to **everyone, no login**. It is also a side product of the companion tool, which needs a custom build of the same viewer for debugging (its own tables, its own panels), so the viewer has a **plugin system** from the start.

Later, not now: a **3D view** (a man's-eye view and a free camera) to judge test and dev scenarios ("what blocks the view", high-level judgement; exact occlusion is not needed); **synced review** (several people watching one replay together).

**This step** delivers only: new repos, issues across the repos, agent rules (`AGENTS.md`, `CLAUDE.md`) and mise setup (tools, tasks, hooks). No product code.

## 2. Goals, non-goals, anti-goals

Goals
- A public 2D replay of any finished TSS run at a stable URL, on desktop and phone.
- The TSS look, from a shared public component library.
- One plugin system for the public build (core, ACE) and the companion tool's private build.
- Map data made from the real game install on the game host, without manual steps.
- Repos clean enough to show: rules, a strict gate, contract docs with tests.

Non-goals (now)
- 3D view, synced review, a live view, statistics across sessions (stays a recorder milestone).
- Accounts or permissions in the viewer.

Anti-goals (a failure even if it works)
- Game-derived data (map packs, models, textures) or real runs committed to any repo.
- Steam IDs, host names, IPs or server passwords in served data, public issues or docs.
- A live view of a running mission open to the public (it would give away positions to the other side).
- The map library carrying the hotwash name or a hotwash dependency (the companion tool uses it too).
- The companion tool's name in any public repo, issue, doc, commit or code: it will be renamed and stays private for some time. Public texts say "a private companion tool".

## 3. Constraints

- Rust everywhere it can be. Leptos for the front end (tss-page uses Leptos 0.8.23, pinned with `=`).
- Game host: Windows Server 2019, i7-8700 (6 cores), 128 GiB. Arma servers run on it; baking must not hurt a running session.
- The game-server agent (`tss-gameserver-agent`, public) opens no port; it dials out. It already has an ed25519 key.
- Hosting: the tss-infra stack (containers behind Traefik on `tactical-stealth-squad.de`).
- Data sizes measured from the real install: Stratis 164k objects (~40k trees, ~50k bushes, ~27k rocks); Altis 1.78M objects (~260k trees, ~750k bushes, ~230k rocks, 210k walls, ~70k structures), 17,686 buildings, a 4096² height grid at 7.5 m.
- Browser facts from research: deck.gl draws about 1M simple items at 60 fps but has no level of detail or culling; WebGPU is missing on Firefox Linux and Android, so WebGL2 is required; a Bevy wasm build is 12–28 MB and single-threaded; parquet-wasm is 456 KB read-only, DuckDB-wasm 5.5–7.8 MB compressed.
- TSS missions use 21 terrains (Altis 19 missions, Stratis 13, Takistan 5, Tanoa 4, then Zargabad, Anizay, Sahrani, Malden, Chernarus Winter, Utes, Porto, MD, Fallujah, Rosche, Thirsk Winter, Livonia, Kujari, Sahrani Lite, Chernarus, Proving Grounds), many from Workshop mods (CUP Terrains and others).
- The existing private recorder repo (49 commits) has no secrets, IPs, private emails, real Steam IDs or host paths, but names the companion tool 72 times (docs, comments, a working check, tests, commit messages, issues). So it stays private; see §9.

## 4. Names (decided)

| What | Name |
|---|---|
| Recorder, viewer, baker, plugins (one monorepo) | `hotwash`, a fresh public repo; the recorder code moves in from the private repo; SQF prefix `hotwash_`, extension `hotwash_x64` |
| Map library | `arma-terrain` (crate `arma_terrain`), its own repo |
| Component library | `tss-ui` (crate `tss_ui`), its own repo; may be renamed once it is more complete |

All three are public under `brainslush`. Licence MIT OR Apache-2.0 (my call). All code that moves in is the owner's own work, so it can be relicensed; the only third-party base is `arma-file-formats` (MIT). The private repo's issue "Pick the project's final name" closes with this.

## 5. Approaches considered

**Repos.** (a) Separate repos for recorder, viewer, baker; (b) **one monorepo `hotwash` plus separate `arma-terrain` and `tss-ui`** (picked); (c) everything in one repo. (b) won: recorder, viewer, baker and plugins share the run format and the map pack format, so contract changes land in one PR. The map library and the component library have other users (the companion tool, tss-page) and must not look like parts of hotwash.

**Components.** (A) **a public Leptos crate made from tss-page's `crates/web/src/ui.rs` and its CSS, tss-page migrates to it** (picked); (B) copy the CSS only; (C) the viewer draws its own look. A keeps one look in one place.

**Plugins.** (P1) **compile-time Rust crates; each build has its own `main` listing its plugins; the companion tool makes its private build the same way** (picked); (P2) wasm or dynamic plugins loaded at run time; (P3) data-only plugins (a schema plus generic views). P1 is the simplest and type-checked; plugin sets change rarely.

**Map data.** (A) bake on a developer machine and upload by hand; (**B**) **a baker tool on the game host, run by the agent** (picked); (C) bake in the viewer container (it has no game files). B needs no manual steps and the host already has every mod.

**Transfer.** (**A**) **the agent uploads runs and map packs straight to the viewer over HTTPS, signed with its key** (picked); (B) through tss-page; (C) the viewer pulls from the host (the host opens no port).

**Rendering.** 2D with deck.gl through a narrow render interface (my call); 3D later, likely three.js behind the same interface. A throwaway measurement spike (deck.gl vs three.js on Altis-sized data) was offered and is still open; it belongs to the 3D issue.

**Data to the browser.** The server reads Parquet and sends time and table slices as Arrow IPC (my call, research recommendation), instead of sending whole Parquet files to parquet-wasm or DuckDB-wasm (large downloads, slow start on phones).

## 6. How it fits together

```
game host (Windows)                                   tss-infra
 Arma server + hotwash addon/extension
   └─ writes runs/<run>/ (Parquet, format v1)
 tss-gameserver-agent
   ├─ watches runs/, uploads finished runs  ──HTTPS, signed──▶  hotwash viewer (container)
   └─ runs hotwash-bake when the viewer       ◀─"unknown terrain"─   ├─ store: runs + map packs on a volume
      reports an unknown terrain, uploads     ──map pack──────▶      ├─ server: run list, slices as Arrow IPC
      the map pack                                                   └─ web: Leptos (wasm) + tss-ui + deck.gl
                                                                  tss-page links Operations to runs (#39)
```

### 6.1 Recorder (exists, moves under the new name)
Unchanged in behaviour: CBA server addon plus arma-rs extension, Parquet "format v1" (see `docs/format.md`), SQF plugins and native plugins through the writer crate. The code moves into hotwash in one issue, not in this step: renamed (`aar_` → `hotwash_`, `aar_x64` → `hotwash_x64`, CBA settings, crate names, `AAR_MOD` env) and with every mention of the companion tool removed (comments, docs, tests; its double-recording guard becomes a general "another recorder is on" flag). Missions that set `aar_*` CBA settings need the same rename; the issue lists them.

### 6.2 Viewer
- **store**: runs and map packs on disk. A run becomes public when its upload is complete and the run has ended (no run.lock, merged). Uploads are resumable and checked by SHA-256.
- **server** (axum): run list, run metadata, slices of a table over a time window as Arrow IPC, map pack tiles, upload endpoints. Contract in `docs/api.md`, with tests.
- **web** (Leptos, client-side rendered wasm, served by the server; my call): run list, player with timeline and speed, layers, panels. The URL holds the playback state (run, time, camera, layers), so a link shows the same moment. Uses `tss-ui`. Only the `render` module talks to deck.gl, through a narrow interface that takes typed arrays; nothing else knows deck.gl exists.
- **view_core**: playback model with no UI or I/O (time, interpolation of positions between samples, which units exist at time t, kill/hit events in a window). Shared by server tests and web.
- **Served data**: player names yes, Steam IDs never (`core.player.uid` is dropped on the server). No live data: a run that is still recording is not served.

### 6.3 Plugins (P1)
- `plugin_api`: the traits a plugin implements: which tables it reads (namespace, name, version range), server-side derivations (optional), and on the web side layers (through the render interface), panels (Leptos components), timeline marks.
- `plugin_core`: the core tables (`core.*`) rendered as a plugin like any other ("core is a plugin" rule), so the API is proven on day one.
- `plugin_ace`: ACE kills, wounds, unconsciousness.
- Built-in table inspector: lists and pages any table, including tables no plugin knows (for debugging the companion tool).
- `app`: the public build's `main`, listing `plugin_core` and `plugin_ace`. The companion tool's private build is another `main` in its own repo, depending on hotwash crates by git, adding its own plugin for its own table namespace.
- Contract in `docs/plugins.md` (extends today's recorder-side plugin doc), with an example plugin that is built and tested.

The crate names `plugin_api`/`plugin_core` are my call (earlier sketches said `plugin_core` for the API).

### 6.4 Map packs and the baker
- **arma-terrain** (library, own repo): reads terrain data from a game install and mod folders: PBO, WRP, P3D (through `arma-file-formats`, using the brainslush fork until fixes land upstream), height grid, roads, objects with their model and a class (tree, bush, rock, wall, building, other), forest areas, building footprints and heights, View Geometry pieces. It is extracted from an existing private tool's map code; that tool's analysis code (corner finder, folds, sight) stays private. No hotwash dependency.
- **Map pack**: hotwash's own versioned format (`docs/mappack.md`, with tests), separate from the companion tool's own map cache schema. Keyed by terrain name plus a hash of the terrain's source files. 2D content first (height grid or hillshade, roads, buildings, object points by class, forest). Data split into tiles by area so a big terrain loads in parts and 3D data can be added as more tiles later.
- **Baker** (`hotwash-bake`, Windows CLI in the hotwash repo): bakes one terrain into a map pack. It searches the game install plus mod folders; which mod folders comes from the server command line the agent already parses (agent #5). It runs at low priority and only when no Arma server is running (my call), since baking Altis reads about 1.8M objects.
- The companion tool keeps its own map cache but builds it from `arma-terrain`.

### 6.5 Agent changes (tss-gameserver-agent)
- Watch each server's runs folder; when a run is finished, upload it to the viewer (chunked, resumable, SHA-256, signed with the agent's ed25519 key; the viewer has the agent's public key in config).
- When the viewer answers "unknown terrain" (name plus hash), run the baker when idle and upload the map pack.
- Report upload and bake state in its status to tss-page.

### 6.6 tss-page changes
- Replace `crates/web/src/ui.rs` and the matching CSS with the `tss-ui` crate; no visible change (the layout sweep and screenshots prove it).
- #39 (AAR link): match runs to Operations by game server plus start time, using the viewer's run list; show the link on the Operation page.

### 6.7 tss-ui
The components of `ui.rs` (TitleLine, StateBox, LinkButton, TabRow/TabLink, SectionHeading, RowList, TextField, Select, Checkbox, Radio, ChoiceGroup, Button) and their CSS (`ui.css`, form CSS, `theme-terminal.css` with schemes a/b/c, Commit Mono, square corners). No text inside components: all text comes in as props (tss-page passes its `t!` strings). Pinned to the same Leptos version as tss-page. A gallery page shows every component in every scheme, with screenshot and layout checks like tss-page's.

### 6.8 tss-infra changes
A viewer container behind Traefik at `aar.tactical-stealth-squad.de` (my call; `hotwash.` works too), a volume for runs and map packs, the agent's public key in config.

## 7. Repo rules (all three repos, adapted from tss-page)

- `AGENTS.md` at the root and in each crate; `CLAUDE.md` contains only `@AGENTS.md`.
- **Definition of done: `mise run check` exits 0.** Tasks: fmt, clippy (pedantic, `-D warnings`), clippy for wasm (viewer web, tss-ui), nextest, cargo-deny, typos, machete, gitleaks, and the architecture check (xtask). Cargo only through mise. Toolchain pinned in `mise.toml` and `rust-toolchain.toml`.
- Git hooks through `hk` (fmt, clippy, gitleaks before commit). Not bypassed.
- Microsoft Pragmatic Rust Guidelines, with the same rule table as tss-page (no unsafe outside the extension's FFI boundary, no unwrap/expect outside tests, `#[expect]` over `#[allow]`, strong types, typed errors, no statics, no leaked external types, public types Debug, telemetry not print).
- Parse, don't validate: every input (Parquet rows, uploads, map pack files, URLs, config) is parsed once at the boundary into types that cannot hold invalid values; parsers get proptest tests.
- **Tests (proposal):**
  - What to test: our own decisions only (parsers, rules, format contracts, the playback model). No tests of what a dependency already does (serde, parquet, arrow, axum, Leptos, std); a round trip is tested only for our own formats.
  - How many: one test per rule, named after the rule. Before adding one, search the tests for that rule; add a case to an existing table test or proptest instead of a near-copy. Test through the crate's public API, not private helpers. A test that repeats another one at a different layer is deleted.
  - When to run: while working, `mise run test:changed` (the changed crates and the crates that depend on them, from git diff and cargo metadata, through xtask). `mise run check` runs once, before handing work back or committing. Subagents run only `test:changed`; the agent that coordinates runs the full gate, once. hk runs fmt and clippy, not tests.
  - Review: a reviewer checks new tests against these rules. `cargo-mutants` may be run by hand on one crate to find code no test catches; it is not part of the gate.
- Contract docs with tests: `docs/format.md`, `docs/mappack.md`, `docs/api.md`, `docs/plugins.md`. A change to a contract changes its doc and its tests in the same PR.
- Architecture rules in hotwash (xtask arch check): recorder crates (format, writer, extension) never depend on viewer crates; `view_core` has no I/O and no UI framework; plugins depend only on `plugin_api` and `format`; only `web::render` touches deck.gl; only the baker depends on `arma-terrain`; the viewer reads map packs through `mappack`.
- Performance budgets as browser tests (viewer): Altis with a 3-hour, 150-unit synthetic run, with frame time and first-picture time limits on a mid-range laptop profile. The numbers are set in the issue, from a first measurement.
- Fixtures are synthetic or from the VR map only; no game files, no real runs.
- Public issues and docs in English, with no host names, IPs, passwords or player names.
- Commits: short imperative subject plus the agent trailer; never push unless asked; local `user.email` set to the GitHub noreply address.
- Multi-target build in hotwash: Windows DLL (extension, cargo-xwin), Windows exe (baker), Linux server, wasm (web). Each check task runs only where it applies; CI filters by path. Releases by prefixed tags: `recorder-vX.Y.Z` (PBO plus DLL), `viewer-vX.Y.Z` (container image), `bake-vX.Y.Z` (exe).

What `mise run check` must already pass in this step: the three repos have no crates yet, so their check runs the tools that apply to an empty repo (typos, gitleaks) and the Rust tasks start working with the first crate.

## 8. This step: what gets created

### 8.1 Repos
1. `brainslush/hotwash`: new, public. README, licence files, `.gitignore`, `AGENTS.md`, `CLAUDE.md`, `mise.toml`, `rust-toolchain.toml`, hk config, typos and gitleaks config. No code yet; the recorder code moves in through an issue.
2. `brainslush/arma-terrain`: new, public, the same set.
3. `brainslush/tss-ui`: new, public, the same set.
4. The private recorder repo stays private as the archive with its full history. It gets no new rules; it is archived once the code has moved.

### 8.2 Issues
hotwash (milestones: M1 "Recorder moved in", M2 "Map packs and baker", M3 "Viewer 2D replay", M4 "ACE medical complete", M5 "Statistics per player", Later)
- Move the recorder code in: renamed to hotwash (addon prefix, extension, CBA settings, crates, env, docs, list of mission settings to change), every companion-tool mention removed, the stricter gate (pedantic, arch check, machete), `crates/` layout. The open recorder issues of the private repo are rewritten in neutral words and recreated here (checks, ACE treatments and vitals, projectile paths, KAT, knowledge polls, statistics).
- Viewer workspace: crates and arch rules (`view_core`, `store`, `server`, `web`, `plugin_api`, `plugin_core`, `plugin_ace`, `app`).
- Upload API: signed, resumable runs and map packs; agent key in config.
- Slice API and `docs/api.md`: run list, metadata, Arrow IPC slices.
- Web shell: Leptos, tss-ui, run list, timeline, URL state.
- 2D render bridge on deck.gl: map pack layers, units, vehicles, groups, shots, hits, kills, markers.
- Plugin API, core as a plugin, table inspector, `docs/plugins.md`.
- ACE plugin.
- Map pack format v1 and `docs/mappack.md`.
- Baker CLI for Windows, using arma-terrain, low priority.
- Performance budgets as browser tests.
- Container image and release.
- CI running `mise run check` plus the Windows build.
- Later: live view for admins; synced review; 3D view (man's-eye and free camera), starting with the deck.gl vs three.js spike.

arma-terrain
- Extract the readers from the existing private tool (PBO, WRP, P3D, height grid, roads, objects with classes, forest, buildings, View Geometry); synthetic fixtures.
- Publishing: git-only until the arma-file-formats fork is not needed (crates.io forbids git dependencies).

tss-ui
- Move the components and CSS out of tss-page; text-free API; gallery; layout and screenshot checks.

tss-page
- Use the tss-ui crate.
- Adopt the same test rules (§7) in its AGENTS.md, with a `test:changed` task (my call).
- Update #39 with this design (match by server plus start time).

tss-gameserver-agent
- Upload finished runs to the viewer.
- Bake map packs for unknown terrains when idle.
- Upload and bake state in the status.

tss-infra
- Viewer container, subdomain, volume, agent key.

The companion tool's private repo (issues there may use its name)
- Writing its records through hotwash's writer crate; importing its old runs (moved from the private recorder repo).
- Use arma-terrain instead of its own map readers.
- Private viewer build with its own plugin (later).
- Its map-library issue moves here or to arma-terrain, rewritten.

## 9. The private recorder repo
- It stays private; nothing in it is published. Its history keeps the old names.
- The move into hotwash is a fresh copy of the tree, not of the history: hotwash's history starts at that commit.
- Before that commit lands: no companion-tool name left (`rg -i` over the tree for the old names is part of the move issue's done check, plus gitleaks).

## 10. Calls made after the review (my calls)
- One-way GitHub actions (new public repos, issues, milestones) are done in this step, but each is confirmed with the owner right before it runs.
- Issues are not transferred from the private repo (that would carry their old text and comments); they are rewritten and created new.
- CI is not part of this step: each repo gets an issue for a CI job that runs `mise run check` (plus the recorder's Windows build). Until then the gate is local and in hk.

## 11. Left to the builder
- Exact Arrow IPC slice sizes and caching, tile size of map packs, the deck.gl layer choice per data type.
- How deck.gl gets into the wasm app (vendored bundle, esbuild, import map) as long as versions are pinned and `render` is the only place that touches it.
- Whether a plugin is one crate with server and web features or two crates, as long as plugins depend only on `plugin_api` and `format`.
- Upload chunk size and retry policy; the viewer's storage layout on disk.
- Wording and labels of every issue, within §8.2.
