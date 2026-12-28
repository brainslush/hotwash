# HTTP API of the viewer

How a client reads finished runs. `crates/server` implements it; `crates/server/tests/api.rs` holds it to this document, and the JSON examples here are what it replies for the test's made-up run. Change all three together.

Everything is public and read only: `GET` and `HEAD`, no login, readable from any site (`Access-Control-Allow-Origin: *`). Replies are compressed with zstd or gzip if the client accepts it.

| Path | Reply |
|---|---|
| `/api/runs` | the finished runs, JSON |
| `/api/runs/<run>` | one run's details, JSON |
| `/api/runs/<run>/tables/<table>` | a whole table, Arrow |
| `/api/runs/<run>/tables/<table>/<minute>` | one minute of a table, Arrow |

## Runs

The newest first. A run is there once it is finished; one that is being recorded is unknown to every request. A new run shows up within seconds.

<!-- GET /api/runs -->
```json
{
  "runs": [
    {
      "run": "demo_night-20261120-190312",
      "mission": "demo_night",
      "world": "VR",
      "started_utc": "2026-11-20T19:03:12Z",
      "duration_ms": 150000
    }
  ]
}
```

## One run

<!-- GET /api/runs/demo_night-20261120-190312 -->
```json
{
  "run": "demo_night-20261120-190312",
  "mission": "demo_night",
  "world": "VR",
  "started_utc": "2026-11-20T19:03:12Z",
  "duration_ms": 150000,
  "world_version": null,
  "t0": 90000,
  "end": 240000,
  "gap_s": 5.0,
  "plugins": [{ "name": "core", "version": "1.0" }],
  "tables": [
    { "name": "core.client", "rows": 6, "derived": false },
    { "name": "core.end", "rows": 1, "derived": false },
    { "name": "core.mark", "rows": 1, "derived": false },
    { "name": "core.player", "rows": 6, "derived": false },
    { "name": "viewer.count", "rows": null, "derived": true }
  ],
  "rev": "9f2c61d07ab3"
}
```

- `world_version`: the terrain version (`docs/format.md`), null when it was not recorded.
- `t0`, `end`: mission time at the start and the end of the recording, in ms. All times in the tables are mission time too.
- `gap_s`: the longest time between two samples of a man, 10 when it was not recorded.
- `plugins`: the plugins whose tables are served, with the version they were recorded in.
- `tables`: the tables that have rows, and those this build's plugins derive. `rows` counts the recorded rows; it is null for a derived table.
- `rev`: see "Keeping replies".

## Tables

The reply is an [Arrow IPC stream](https://arrow.apache.org/docs/format/Columnar.html#ipc-streaming-format), `application/vnd.apache.arrow.stream`, with the columns of `docs/format.md` or of the plugin.

**A minute** `n` holds the rows with `n * 60000 <= t < (n + 1) * 60000`. The minutes from that of `t0` to that of `end` hold every row of that time exactly once. To show minute 42, a client also needs the rows before it as far as `gap_s` reaches, plus a second, so it asks for minute 41 too: a man who stands still has no newer sample.

**A whole table** is for small ones. One reply holds at most 32 MiB of rows, counted before compression.

**A table without rows** has no file in the run. If the run lists its plugin and this build knows the table, the reply is a stream without columns and rows, not an error.

### What is left out

- Every column named `uid`, in any table: it holds a Steam ID.
- Tables of plugins that this build does not have. They are unknown, and the details do not name their plugin.
- Tables and columns of `core` that this build does not know, because a newer recorder wrote them.
- A run's tags and settings, except `gap_s`.

Texts from the mission, such as those of map markers, are served as they were recorded.

## Keeping replies

A finished run does not change, so its tables can be kept. A client adds the `rev` of the run's details to every request for a table: `/api/runs/<run>/tables/core.s/42?rev=9f2c61d07ab3`. If it is the current one, the reply may be kept for a year (`Cache-Control: public, max-age=31536000, immutable`). Without it, or with an old one, the reply is right too but says `no-cache`, as do the JSON replies and the errors.

`rev` changes when the run's files or the viewer do.

## Errors

A code for programs and a sentence for people. The cause of an `internal` error is only in the server's log.

<!-- GET /api/runs/none -->
```json
{ "error": "unknown_run", "message": "There is no such finished run." }
```

| Code | Status | Meaning |
|---|---|---|
| `bad_request` | 400 | not the name of a run or table, or not a minute |
| `no_time` | 400 | a minute of a table that has no times |
| `unknown_path` | 404 | the API has no such path |
| `unknown_run` | 404 | no finished run has this id |
| `unknown_table` | 404 | the run has no such table, or it is not served |
| `unknown_minute` | 404 | before the recording's start or after its end |
| `wrong_method` | 405 | neither `GET` nor `HEAD` |
| `too_large` | 413 | more than 32 MiB of rows |
| `internal` | 500 | the table could not be read or derived |
