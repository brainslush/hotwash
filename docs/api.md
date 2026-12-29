# HTTP API of the viewer

How a client reads finished runs and maps. `crates/server` implements it; `crates/server/tests/api.rs` and `maps.rs` hold it to this document, and the JSON examples here are what it replies for the test's made-up run and map. Change all three together.

Everything is public and read only: `GET` and `HEAD`, no login, readable from any site (`Access-Control-Allow-Origin: *`). Replies are compressed with zstd or gzip if the client accepts it, except small ones; those of tables and pieces say `Vary: Accept-Encoding`.

| Path | Reply |
|---|---|
| `/api/runs` | the finished runs, JSON |
| `/api/runs/<run>` | one run's details, JSON |
| `/api/runs/<run>/tables/<table>` | a whole table, Arrow |
| `/api/runs/<run>/tables/<table>/<minute>` | one minute of a table, Arrow |
| `/api/maps/<terrain>` | the versions there are of a terrain's map, JSON |
| `/api/maps/<terrain>/<version>` | one map's details, JSON |
| `/api/maps/<terrain>/<version>/heights/<level>/<x>/<y>` | the heights of one piece, bytes |
| `/api/maps/<terrain>/<version>/shapes/<level>/<x>/<y>` | roads, forest, buildings and more in one piece, Arrow |
| `/api/maps/<terrain>/<version>/rocks/<x>/<y>` | the exact rock outlines in one piece of level 0, Arrow |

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
- Tables of plugins that this build does not have. They are unknown, and the details do not name their plugin. A server can be started to serve them all the same, for the table inspector on one's own machine; it warns when it starts, and the other points of this list still hold.
- Tables and columns of `core` that this build does not know, because a newer recorder wrote them.
- A run's tags and settings, except `gap_s`.

Texts from the mission, such as those of map markers, are served as they were recorded.

## Maps

A map is a map pack: a terrain in one version, which is a checksum of the terrain's files. Runs name both, `world` and `world_version`. The terrain is written in any case.

<!-- GET /api/maps/round -->
```json
{ "versions": ["0101010101010101010101010101010101010101"] }
```

The version whose pack was extended last comes first.

<!-- GET /api/maps/round/0101010101010101010101010101010101010101 -->
```json
{
  "terrain": "round",
  "version": "0101010101010101010101010101010101010101",
  "name": "round",
  "size_m": 2400.0,
  "spacing_m": 4.0,
  "levels": 3,
  "parts": ["heights", "roads", "forest", "water", "buildings", "walls", "rocks", "rock_areas", "places"],
  "rev": "9f2c61d07ab3"
}
```

- `name`: as people write it. `size_m`: the side of the terrain, a square with its south-west corner at 0, 0.
- `spacing_m`: metres between two samples of the heights; 4 for a map without heights.
- `parts`: what the map has. It may lack any; pieces are then without them.

**Pieces.** A map is served in squares of 256 x 256 cells. At level 0 a cell is `spacing_m` wide, at each further level twice as wide. At the highest, `levels` - 1, the whole map is one piece. `x` and `y` count the pieces from the south-west corner. A piece that begins outside the map is unknown.

### Heights

`application/octet-stream`, 259 x 259 numbers of 16 bits, signed, little endian: rows from south to north, each from west to east. In a row, each number is the difference to the one before it, the first the difference to 0, with overflow (wrapping). The sums are heights above the sea in decimetres.

The samples of a piece are those of its cells' corners, 0 to 256, and one more on every side, so sample `i` of a row lies `i - 1` cells east of the piece's border. Beyond the last sample of the map the last one is repeated. A map without heights has no such pieces.

### Shapes

An Arrow stream like a table's, one row a shape:

| Column | Type | Meaning |
|---|---|---|
| `kind` | text | `forest`, `water`, `road`, `building`, `wall`, `rock` or `place` |
| `whole` | bool | whether it is the whole shape; then every piece it touches has the same row, and a client draws it once |
| `class` | text | a road's `main`, `track`, `path`, `runway`, `taxi` or `bridge`; a place's word in the game, such as `NameVillage`; else empty |
| `width` | float32 | metres, 0 when it has none |
| `name` | text | a place's name as people write it, not to be read as HTML; else empty |
| `points` | list of float32 | east, north, east, north and so on, in metres |
| `rings` | list of uint32 | of an area: the number of the first point of each ring, the outer one first, then holes; the first point is not repeated at the end. Empty for a line or a single place |

- Roads, forest and water are cut at the piece's border, and from level 1 on simplified: they are off by at most half a cell. A line that leaves the piece and comes back is two rows.
- Forest is a finished outline, from the densities in the map pack.
- Coarse pieces leave out what is too small to see: buildings and walls are only in level 0, tracks and paths in levels 0 and 1, all else in every level. Of `rock`, levels 0 to 2 have the large ones, simplified, if they are at least a cell long.
- `rocks` has the exact outlines of all rocks, small ones too, in the same columns, by the pieces of level 0. They take the place of the `rock` rows, not beside them.
- What the map lacks is left out; there is no error.

## Keeping replies

A finished run does not change, so its tables can be kept. A client adds the `rev` of the run's details to every request for a table: `/api/runs/<run>/tables/core.s/42?rev=9f2c61d07ab3`. If it is the current one, the reply may be kept for a year (`Cache-Control: public, max-age=31536000, immutable`). Without it, or with an old one, the reply is right too but says `no-cache`, as do the JSON replies and the errors.

Pieces of a map are kept the same way, with the `rev` of the map's details. A map can be extended or have a part built again in the same version. While a map is being copied, parts whose file is not there yet are left out of `parts` and the pieces, and `rev` changes with each that arrives.

`rev` changes when the files of the run or map or the viewer do.

## Errors

A code for programs and a sentence for people. The cause of an `internal` error is only in the server's log.

<!-- GET /api/runs/none -->
```json
{ "error": "unknown_run", "message": "There is no such finished run." }
```

| Code | Status | Meaning |
|---|---|---|
| `bad_request` | 400 | a name or number the API can never have |
| `no_time` | 400 | a minute of a table that has no times |
| `unknown_path` | 404 | the API has no such path |
| `unknown_run` | 404 | no finished run has this id |
| `unknown_table` | 404 | the run has no such table, or it is not served |
| `unknown_minute` | 404 | before the recording's start or after its end |
| `unknown_map` | 404 | there is no map of this terrain or version |
| `unknown_piece` | 404 | outside the map, no such level, or heights of a map without them |
| `wrong_method` | 405 | neither `GET` nor `HEAD` |
| `too_large` | 413 | more than 32 MiB of rows |
| `internal` | 500 | a table or map could not be read, or a table not derived |
