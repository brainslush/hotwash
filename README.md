# hotwash

After-action recording and replay for Arma 3.

- **Recorder**: a CBA server addon and an arma-rs extension that record a mission as Parquet tables (units, vehicles, shots, hits, kills, markers, players, ...), with a plugin interface for SQF and native writers.
- **Viewer**: a web viewer in Rust (Leptos front end, deck.gl map) that replays a run in the browser, with compile-time plugins.
- **Baker**: a tool that turns a terrain from the game install into a map pack for the viewer.

A *hotwash* is the short debrief right after an action.

Status: setting up. Design: [docs/superpowers/specs/2026-12-26-hotwash-design.md](docs/superpowers/specs/2026-12-26-hotwash-design.md).

## Licence
Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
