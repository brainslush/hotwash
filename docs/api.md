# HTTP API of the viewer

How a client reads finished runs and maps, and how a program on a game server sends them. `crates/server` implements it; `crates/server/tests/api.rs`, `maps.rs` and `uploads.rs` hold it to this document, and the JSON examples here are what it replies for the test's made-up run and map. Change all three together.

Everything but [uploads](#uploads) is public and read only: `GET` and `HEAD`, no login, readable from any site (`Access-Control-Allow-Origin: *`). Replies are compressed with zstd or gzip if the client accepts it, except small ones; those of tables and pieces say `Vary: Accept-Encoding`.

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
| `wrong_method` | 405 | neither `GET` nor `HEAD`, or for an upload not the method in its table |
| `too_large` | 413 | more than 32 MiB of rows |
| `internal` | 500 | a table or map could not be read, or a table not derived |

## Uploads

A viewer that was given the public key of a sender (`docs/viewer.md`) takes runs and map packs from it, piece by piece, and takes such a run out again. Without a key these paths are `unknown_path`. `<thing>` is `runs/<run>` or `maps/<terrain>/<version>`.

| Request | Body | |
|---|---|---|
| `PUT /api/uploads/<thing>` | the list, at most 1 MiB | begins an upload, or goes on with it |
| `PUT /api/uploads/<thing>/files/<file>?from=<byte>` | 1 byte to 4 MiB of the file | adds a piece where the last one ended |
| `POST /api/uploads/<thing>/finish` | none | checks everything and shows it |
| `DELETE /api/uploads/runs/<run>` | none | takes a run out, complete or not: 204, also when there is none |

The viewer changes and removes only what came this way. Runs and maps that were put into its folders by hand, by a recorder or by a baker are never touched.

**The list** of a run names its files. They are `run.json` and `<table>.parquet`; `run.json` and `core.end.parquet` must be among them. The list of a map is the `index.json` of its pack as it is; terrain and version must be those of the path. At most 512 files and 2 GiB.

<!-- upload -->
```json
{
  "files": [
    { "name": "core.end.parquet", "bytes": 2048, "sha256": "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08" },
    { "name": "core.s.parquet", "bytes": 9000000, "sha256": "60303ae22b998861bce3b28f33eec1be758a213c86c93c076dbe9f558c11c752" },
    { "name": "run.json", "bytes": 512, "sha256": "fd61a03af4f77d870fc21e05e7e80678095c92d808cfb3b5c279ee04c74aca13" }
  ]
}
```

The reply to it, to a piece and to the finish says what the viewer wants and how much of it there is, here after the first 4 MiB of `core.s.parquet`:

```json
{
  "state": "open",
  "files": [
    { "name": "core.end.parquet", "have": 0, "bytes": 2048 },
    { "name": "core.s.parquet", "have": 4194304, "bytes": 9000000 },
    { "name": "run.json", "have": 0, "bytes": 512 }
  ],
  "missing_map": null
}
```

<!-- the end of the example -->

- `state`: `open`, or `shown` once everybody can see it. Nobody sees it before.
- `files`: send these, in any order, each from its `have` on. Of a map the viewer wants only the parts it shows, which may be more in a later version: the same list then asks for them. Empty when it is shown.
- `missing_map`: for a run that is shown, the map the viewer lacks: `{"terrain": "altis", "version": "<40 hex digits>"}`. `version` is null if the run does not say which it was and there is no map of the terrain at all. The run is shown without it.

**Going on after a break:** send the same list again and go on from each `have`. Another list for an upload that is open starts it over. A run that is shown answers the same list with `shown` and another one with `exists`: take it out first. A map that came by upload is replaced by one with another list, and files it has already count as there; if a baker works on it or added to it since, the answer is `exists` and it stays. An upload nobody went on with for 7 days is deleted.

**What to send:** only finished runs. The viewer cannot tell whether a run is still being written. It is finished when nobody holds its `run.lock` and no table folder has `part-*.parquet` left (`docs/format.md`). Names of runs have at most 200 characters here.

### The signature

Every request has three headers:

| Header | |
|---|---|
| `x-hotwash-time` | Unix time in milliseconds |
| `x-hotwash-sha256` | the SHA-256 digest of the body, 64 lower-case hex digits; of no bytes if there is none |
| `x-hotwash-signature` | the ed25519 signature in base64 (with `=` at the end) |

Signed are five lines with a line feed between them and none at the end: `hotwash-upload-v1`, the method, the path with its query as sent, the time and the digest. With the private key of 32 bytes that are all 7, the public key, the text for a piece with the content `hotwash`, and its signature are:

<!-- signature -->
```text
ed25519:6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=
```

```text
hotwash-upload-v1
PUT
/api/uploads/runs/demo_night-20261120-190312/files/core.s.parquet?from=0
1798761600000
732851b38e217b6509ad194d4f5d478308975e84f4477a24af92217820f9caf4
```

```text
5CM70AdKY70eyCUNq8gKOmJLnKEMCAZB87QQdnGpf7tr7B95Pth4dtkVq92L7Nbh7wSlR0RI1vtBRPNcFyZ3CA==
```

<!-- the end of the example -->

- **Each time is used once.** It must be later than that of the last request the viewer accepted and than its start, and within 5 minutes of its clock. So send one request after the other, each with the larger of your clock and your last time plus 1, and sign a repeated request anew. After `wrong_time` take the larger of its `now` and its `after` plus 1. If `after` is more than 5 minutes later than `now`, the viewer's clock was set back: nothing is accepted until it is started again.
- The viewer forgets the last time when it stops. A request signed for a time after its next start could then be sent again by somebody who caught it, so keep the sender's clock right.
- A refusal may come while the body is still being sent. Read the reply also when sending fails.
- A proxy in front must not change the path or the query.
- The signature does not say for which viewer it is. Who uses one key with several viewers must trust all of them. A viewer has one key.

### Errors of uploads

As above, and some say more:

| Code | Status | Meaning |
|---|---|---|
| `bad_request` | 400 | a name, a list or a piece that cannot be, or a body that broke off; `message` says more |
| `not_signed` | 401 | not signed with the right key for this request; its body was not read |
| `wrong_time` | 401 | see above; with `now` and `after` |
| `unknown_upload` | 404 | a piece or a finish without a list, or a file that is not in it |
| `wrong_place` | 409 | the file has `have` bytes, go on there |
| `incomplete` | 409 | files lack bytes; with `files` as above |
| `exists` | 409 | there is another run or map of this name |
| `not_uploaded` | 409 | the run did not come by upload, so it is not taken out |
| `too_large` | 413 | more than allowed in a list, a piece or an upload |
| `wrong_body` | 422 | the body is not the one that was signed; send it again |
| `wrong_digest` | 422 | files were not as listed and are gone; with `files` as above, send them again |
| `unreadable` | 422 | all is there, but this viewer cannot read it: `why` tells. It stays open, a later version may read it |
| `no_space` | 507 | the disk is full; go on later |
