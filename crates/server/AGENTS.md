# server

The viewer's HTTP API: `router(runs, maps, plugins, foreign, build)`. The contract is `docs/api.md`; `tests/api.rs` and `tests/maps.rs` hold the server to it. Change all three together.

- What may leave a run is decided only in `gate` (`Served`). Replies and what plugins derive from both go through it. Never read a `Run` past it.
- `Foreign::Shown` serves the tables of plugins the build does not have. It is for looking into a run on one's own machine (`mise run serve ... --all-tables`), never for a public server. `uid` and unknown parts of `core` stay hidden with it.
- A new way for data to leave (another reply, a log a client can see) belongs into the test `nothing_private_leaves`.
- `map` cuts map packs into pieces. Nothing in a map is private, so it does not pass `gate`.
- Errors never repeat what was asked for, and their cause goes only to the log.
- At most 8 requests read or derive at once. The work holds its place, not the request, since it goes on when the client is gone.
- `keep` keeps finished replies under the `rev` of the run or map, and the heights of the maps used last. A reply read while the files changed is not kept.
- No `main` here: `app` (#15) wires the program. Until then `examples/serve.rs` (`mise run serve <runs> <maps>`) serves folders on this machine only, for trying the API by hand. #15 deletes it; do not build on it.
- Not designed yet: uploads (#13).
- Changing a request or reply needs the owner's approval (root `AGENTS.md`, Interfaces).
