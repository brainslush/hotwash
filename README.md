# hotwash

After-action recording and replay for Arma 3.

- **Recorder**: a CBA addon for the server (optional for players) and an arma-rs extension that record a mission as Parquet tables (units, vehicles, shots, hits, kills, markers, players, ...), with a plugin interface for SQF and native writers.
- **Viewer**: a web viewer in Rust (Leptos front end, deck.gl map) that replays a run in the browser, with compile-time plugins.
- **Baker**: a tool that turns a terrain from the game install into a map pack for the viewer.

A *hotwash* is the short debrief right after an action.

Status: the recorder works (milestone 1), the baker builds map packs; the viewer shows runs on their maps (`mise run serve`, [docs/viewer.md](docs/viewer.md)) and takes uploads from a program with a key ([docs/api.md](docs/api.md#uploads)). Its container image: [docs/viewer.md](docs/viewer.md#as-a-container).

## Build

Tools come from [mise](https://mise.jdx.dev/) (`mise install`; `mise tasks` lists the tasks).
`ARMA_SERVER_DIR` is the dev server (default `~/arma3server`, a Linux Arma 3 dedicated server).

- `mise run build-ext`: `target/release/libhotwash.so`.
- `mise run build-ext-windows`: `hotwash.dll` for `x86_64-pc-windows-msvc` through `cargo-xwin` (needs `clang`, `lld` and `llvm` from the system: `sudo apt install clang lld llvm`).
- `mise run build-bake`: `target/release/hotwash-bake` for Linux; `mise run build-bake-windows`: `hotwash-bake.exe`, through `cargo-xwin` too.
- `mise run get-cba` / `get-ace`: the latest CBA_A3 / ACE3 into the server folder.
- `mise run build-mod`: the addon PBOs (`.hemttout/build/addons/hotwash_main.pbo`, `hotwash_ace.pbo`).
- `mise run deploy`: PBOs and `hotwash_x64.so` into `$ARMA_SERVER_DIR/@hotwash` (`HOTWASH_MOD` overrides);
  `hotwash_x64.dll` too when its build is not older than `libhotwash.so`.
- `mise run check`: the whole gate.

## Recording a mission

Load `@CBA;@hotwash` on the server. CBA settings (category "hotwash", all global):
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

### Players and headless clients (optional)

Without the mod they play as always, and the server records what it sees of their men: most shots,
no hits, ACE wounds without the shooter. A player or headless client that loads `@CBA;@hotwash` too
records its own men's shots, hits and ACE wounds and sends them to the server; there is nothing to set.
The run says who recorded what (`core.owner`, `core.client` in [docs/format.md](docs/format.md)).

- A mission with a `CfgRemoteExec` whitelist (`mode = 1`) must allow `hotwash_fnc_clock`,
  `hotwash_fnc_hello` and `hotwash_fnc_clientData` (called on the server), `hotwash_fnc_clockBack` and
  `hotwash_fnc_clientState` (called on clients). Otherwise the server goes on recording those men; with
  only some of them allowed, a client gives up after three tries (about a minute with gaps, marked in
  `core.client`).
- A server with `verifySignatures` needs a signed release for players to load the mod; there is
  none yet.
- Server and players need the same protocol: another version is refused (one line in the server's log)
  and the server records those men.

## Baking a map pack

`hotwash-bake` turns one terrain into a [map pack](https://github.com/brainslush/arma-terrain/blob/main/docs/mappack.md):

```
hotwash-bake --game "C:\Games\Arma 3" --mod "C:\Games\Arma 3\@CUP" --world Altis --packs D:\packs
```

- It runs on Windows and Linux. A downloaded Linux program needs `chmod +x`.
- `--game` is the folder with `addons` in it. The add-ons the game always loads are found there.
- `--mod` is needed for each mod and each Creator DLC, in the server's order. A mod without an `addons` folder is passed over.
- Messages go to stderr; stdout has one line, the pack's folder.
- Exit code 0: the pack is there. It may have holes where files of the game are missing or damaged; the messages name some of them, `index.json` in the pack all. 1: it failed. 2: wrong arguments.
- Running it again builds only what has changed. It stops instead of making a pack poorer, for example when a mod was forgotten.
- After an update of the program, run it again for each map: the viewer does not show parts of an older version, so buildings, walls and rocks would be missing.
- Altis takes a bit over 2 minutes, most of it for the rocks, and 1.1 GB of memory; Stratis about 20 seconds. The program runs at low priority. It does not check whether an Arma server is running.
- The icon pictures of a dedicated server are blank. A pack with icons has to be baked from the full game.

Docs: [docs/recorder.md](docs/recorder.md) (design), [docs/format.md](docs/format.md) (the run format),
[docs/plugins.md](docs/plugins.md) (plugins), [tools/README.md](tools/README.md) (probes and checks).

## Licence
Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
