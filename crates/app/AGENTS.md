# app

The viewer as a program, `hotwash-view`: wiring only.

- `main.rs` is the list of plugins and one call. It is built twice: for this machine it is the server, for the browser (Trunk, `index.html`) the page. The same text stands in `docs/plugins.md` for builds of one's own; a test compares them.
- `run` is the only thing a build of one's own uses, together with a copy of `index.html`. Changing it, the arguments or the variables needs the owner's approval (root `AGENTS.md`, Interfaces), and changes `docs/viewer.md`.
- `health` is the other side: it asks a running viewer for its page (`--health`). The container image has nothing else that could, and `tools/release` relies on it and on the variables.
- `files` serves the built page, the stylesheets and the fonts from memory. What a run or a map is made of is served by `server`, never here.
- No rule about runs, plugins or the page belongs here: those are in `server` and `web`.
- Tested in the browser by `e2e/page.spec.ts` (`mise run check:browser`).
