# plugin_api

What a viewer plugin is: `Read` and `activate`, `Tables`, `Plugin` and `Scene`, `Layer`. The contract is `docs/plugins.md`, "Viewer plugins"; its example is `tests/example_plugin.rs`. Change all three together.

- Belongs here: what every plugin and every build needs to agree on. No loading, no HTTP, no files, no drawing.
- No type of the renderer in a public item: a layer is plain numbers, so another renderer can take its place.
- `leptos` only for `wasm32`. The server side must build without it. Its version is pinned here for all plugins.
- Code only for the browser is linted by `mise run check:clippy-wasm`, not by `check:clippy`. Dev dependencies must build for `wasm32` too.
- Not designed yet: more kinds of layer, picking and the map (#16); timeline marks and the table inspector (#17); how a build lists its plugins (#15). Do not add them on the way to something else.
- Changing a public item needs the owner's approval (root `AGENTS.md`, Interfaces).
