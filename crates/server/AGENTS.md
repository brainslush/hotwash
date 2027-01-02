# server

The viewer's HTTP API: `router(runs, maps, plugins, foreign, build, uploads)`. The contract is `docs/api.md`; `tests/api.rs`, `tests/maps.rs` and `tests/uploads.rs` hold the server to it. Change all three together.

- What may leave a run is decided only in `gate` (`Served`). Replies and what plugins derive from both go through it. Never read a `Run` past it.
- `Foreign::Shown` serves the tables of plugins the build does not have. It is for looking into a run on one's own machine (`mise run serve ... --all-tables`), never for a public server. `uid` and unknown parts of `core` stay hidden with it.
- A new way for data to leave (another reply, a log a client can see) belongs into the test `nothing_private_leaves`.
- `map` cuts map packs into pieces. Nothing in a map is private, so it does not pass `gate`.
- Errors never repeat what was asked for, and their cause goes only to the log. The one exception is `unreadable` of an upload, whose sender is trusted.
- At most 8 requests read at once, and at most 2 of them derive a table, which may take seconds. The work holds its place, not the request, since it goes on when the client is gone.
- `keep` keeps finished replies, packed as they are sent (`coding`), under the `rev` of the run or map, and the heights of the maps used last. A reply read while the files changed is not kept.
- No `main` here: `app` wires the program (`mise run serve`, `docs/viewer.md`).
- `uploads` takes runs and maps from the one key in `Uploads`, and is not there without it. Signature, time and then the body's digest are checked before anything else looks at a request (`Desk::answer`); a new request goes through it too. What may be written or deleted is decided in `hotwash_store::Inbox`. Uploads have one place of their own beside the 8 readers.
- Changing a request or reply needs the owner's approval (root `AGENTS.md`, Interfaces).
