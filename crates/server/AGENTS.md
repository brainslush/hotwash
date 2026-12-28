# server

The viewer's HTTP API: `router(runs, plugins, build)`. The contract is `docs/api.md`; `tests/api.rs` holds the server to it. Change all three together.

- What may leave a run is decided only in `gate` (`Served`). Replies and what plugins derive from both go through it. Never read a `Run` past it.
- A new way for data to leave (another reply, a log a client can see) belongs into the test `nothing_private_leaves`.
- Errors never repeat what was asked for, and their cause goes only to the log.
- At most 8 requests read or derive at once. The work holds its place, not the request, since it goes on when the client is gone.
- `keep` keeps finished replies under the run's `rev`. A reply read while the files changed is not kept.
- No `main` here: `app` (#15) wires the program. Until then `examples/serve.rs` (`mise run serve <folder>`) serves a folder on this machine only, for trying the API by hand. #15 deletes it; do not build on it.
- Not designed yet: uploads (#13), the map (#16).
- Changing a request or reply needs the owner's approval (root `AGENTS.md`, Interfaces).
