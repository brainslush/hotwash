# plugin_api

What a viewer plugin is: `Read` and `activate`, `Tables`, `Plugin` and `Scene`, `Now`, `Layer` with its five kinds, `Tone`, `ThingId`. The contract is `docs/plugins.md`, "Viewer plugins"; its example is `tests/example_plugin.rs`. Change all three together.

- Belongs here: what every plugin and every build needs to agree on. No loading, no HTTP, no files, no drawing.
- No type of the renderer in a public item: a layer is plain numbers, so another renderer can take its place.
- `leptos` only for `wasm32`. The server side must build without it. Its version is pinned here for all plugins.
- Code only for the browser is linted by `mise run check:clippy-wasm`, not by `check:clippy`. Dev dependencies must build for `wasm32` too.
- A plugin gives a `Tone`, never a colour, and no width or size that only fits one look of the map.
- Not here yet: options, timeline marks, a plugin's own symbols and changes to another plugin's things (#17); how a build lists its plugins (#15). Do not add them on the way to something else.
- Changing a public item needs the owner's approval (root `AGENTS.md`, Interfaces).
