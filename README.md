# hotwash

After-action recording and replay for Arma 3.

- **Recorder**: a CBA server addon and an arma-rs extension that record a mission as Parquet tables (units, vehicles, shots, hits, kills, markers, players, ...), with a plugin interface for SQF and native writers.
- **Viewer**: a web viewer in Rust (Leptos front end, deck.gl map) that replays a run in the browser, with compile-time plugins.
- **Baker**: a tool that turns a terrain from the game install into a map pack for the viewer.

A *hotwash* is the short debrief right after an action.

Status: the recorder works (milestone 1); the viewer comes next. Design: [docs/superpowers/specs/2026-12-26-hotwash-design.md](docs/superpowers/specs/2026-12-26-hotwash-design.md).

## Build

Tools come from [mise](https://mise.jdx.dev/) (`mise install`; `mise tasks` lists the tasks).
`ARMA_SERVER_DIR` is the dev server (default `~/arma3server`, a Linux Arma 3 dedicated server).

- `mise run build-ext`: `target/release/libhotwash.so`.
- `mise run build-ext-windows`: `hotwash.dll` for `x86_64-pc-windows-msvc` through `cargo-xwin` (needs `clang`, `lld` and `llvm` from the system: `sudo apt install clang lld llvm`).
- `mise run get-cba` / `get-ace`: the latest CBA_A3 / ACE3 into the server folder.
- `mise run build-mod`: the addon PBOs (`.hemttout/build/addons/hotwash_main.pbo`, `hotwash_ace.pbo`).
- `mise run deploy`: PBOs and `hotwash_x64.so` into `$ARMA_SERVER_DIR/@hotwash` (`HOTWASH_MOD` overrides);
  `hotwash_x64.dll` too when its build is not older than `libhotwash.so`.
- `mise run check`: the whole gate.

## Recording a mission

Server only: load `@CBA;@hotwash` on the server. CBA settings (category "hotwash", all global):
`hotwash_enabled` (off by default), `hotwash_dir`, `hotwash_minPlayers` (players before the run starts,
headless clients not counted; 0 at once), `hotwash_partSeconds`, and the movement rule (`hotwash_devM`,
`hotwash_turnDeg`, `hotwash_gapS`, `hotwash_dmgStep`). A mission turns recording on in its `cba_settings.sqf`
(with `cba_settings_hasSettingsFile = 1;` in `description.ext`) with **`force`**:

```sqf
force hotwash_enabled = true;
force hotwash_minPlayers = 0;
```

Without `force` a global setting loses to the server's value, even its default. Missions and tests
can also call `[] call hotwash_fnc_start` / `hotwash_fnc_stop` / `["text", fields] call hotwash_fnc_mark`.

Docs: [docs/recorder.md](docs/recorder.md) (design), [docs/format.md](docs/format.md) (the run format),
[docs/plugins.md](docs/plugins.md) (plugins), [tools/README.md](tools/README.md) (probes and checks).

## Licence
Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
