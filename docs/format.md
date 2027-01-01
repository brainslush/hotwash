# Format version 1

The contract of the recorder's files. A test (`core_tables_match_the_contract` in
`crates/format/src/tests.rs`) parses the table blocks below and checks that the code's
`core_tables()` has the same tables, columns, types and nullability, in order. Edit both together.

## Runs

A run is a directory (design 7.1) with `run.json` and, per table, Parquet parts
(`<table>/part-NNNN.parquet`) or the merged `<table>.parquet`. Every row has the columns listed
below; the Parquet metadata of a file holds the format version, the plugin's name and version
under the keys `hotwash.format`, `hotwash.plugin`, `hotwash.plugin_version`, and a part's time
span under `hotwash.span`. Runs recorded before the rename carry `aar.*` keys; the example
`rename_keys` of `hotwash_writer` converts them.
While a run is written its writer holds `run.lock` (an OS file lock, dropped with the process);
the file is removed at the end. A run whose lock is held is live: a start's recovery of
crashed runs (several servers may share one runs folder) skips it.

A table without rows has no file: a reader takes a missing file as no rows. So a run with
`core.owner` but no `core.client` had no client with the mod. A run without `core.owner` was
recorded before that table existed: it reads as before, but whether its shots, hits and wounds are
complete is unknown.

### run.json

A JSON object. The reader needs only:

```json
{"format": "1.0", "run": "<run id>", "plugins": [{"name": "core", "version": "1.0"}]}
```

- `format`: the core format version, `<major>.<minor>`; required. `migrate` refuses a run whose
  major is newer than this reader's.
- `plugins`: every plugin with tables in the run and its version, sorted by name, written at
  the end (from the registered tables and the merged files' metadata, so an attached native
  plugin's too, `docs/plugins.md`).
- `part_ms`, `late_ms`: the part span and late window the run was cut with; a native plugin's
  writer (`RunWriter::attach`) cuts its parts by them.
- `t0`: the mission time at the start, ms (the meta's `t`); `t_base`: what every `t` counts,
  `"time"` (the server's mission `time`, from 0 at the mission's start).
- `world_version`: the version of the terrain `world`, 40 lower-case hex digits: the SHA-1 at the
  end of the PBO that holds the world file, as the game gives it. It is the terrain version of a
  [map pack](https://github.com/brainslush/arma-terrain/blob/main/docs/mappack.md), so it says
  which pack shows the terrain as it was. It is missing in runs recorded before the key existed
  and when the game gives none (a PBO without a checksum).
- Other keys (run id, mission, world, settings, tags) are free to grow; readers ignore keys
  they do not know.

## Versioning

- The core format has one version (`hotwash_format::FORMAT_VERSION`); each plugin has its own.
- Adding a column with a default (null; so it must be nullable) is a **minor** version: a reader
  fills the column with nulls when reading older data. Adding a table is a minor version too: a
  reader ignores tables it does not know.
- Anything else (removing or retyping a column, changing a unit or meaning, adding a column that
  cannot be null) is a **major** version, with a migration in `hotwash_format` that rewrites old runs.
- A reader refuses a run of a newer major version.
- This file is the history: when a table changes, add a line to its history below and change the
  table block.

History: 1.0 the first version. `core.marker` got `alpha` and `brush` before it was frozen.

## Types

| type | Arrow | note |
|---|---|---|
| I64 | Int64 | times in ms |
| U32 | UInt32 | ids, counts, enum codes |
| F32 | Float32 | positions, velocities, damage |
| F64 | Float64 | |
| Bool | Boolean | |
| Str | Utf8 | |
| ListF32 | List of Float32 | |
| ListU32 | List of UInt32 | |
| Json | Utf8 | JSON text |

Recorder ids (`u`, `g`, `veh`, `o`) count from 1 per run and are never reused; 0 means none or
unknown. `t` is the server's mission time in ms (its `time`, from 0 at the mission's start), in every row:
a client measures its clock against the server's and stamps in it. Rows of different machines are
as exact as that measurement, so a hit may come slightly before its shot. Positions are world
metres, x east, y north.
A Steam ID goes only into a column named `uid`, in core and in every plugin's table: the viewer never
serves a column of that name, and serves all others.
Every table is timed: `t` first; `src` (machine id) and `arrived` (mission time of arrival) are
null for rows the server stamped itself and set for rows stamped by a client.

## Tables

All core tables are plugin `core`, version 1.0.

### core.unit

A man, when first seen. `t` is the first sighting.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| u | U32 | no | id | Recorder id of the man (from 1 per run, never reused). |
| g | U32 | no | id | His group's recorder id when first seen (later changes: core.member). |
| side | Str | no |  | `west`, `east`, `guer`, `civ`. |
| class | Str | no |  | `typeOf`. |
| role | Str | no |  | Leader, autorifleman, ... (free text). |
| name | Str | no |  | `name`. |
| player | Bool | no |  | `isPlayer` when first seen. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.group

A group, when first seen.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| g | U32 | no | id | Recorder id of the group. |
| key | Str | no |  | `str _g`. |
| side | Str | no |  | Its side. |
| callsign | Str | no |  | `groupId`. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.vehicle

A vehicle, when first seen.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| veh | U32 | no | id | Recorder id (one counter with the men). |
| class | Str | no |  | `typeOf`. |
| side | Str | no |  | `side` when first seen; `unknown` when nobody living was in it then (`civ` in runs recorded before). Who uses it later: `core.vs.crew`. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.s

A man's sample (dead-reckoned: sent when he leaves the extrapolation).

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| u | U32 | no | id | The man. |
| x | F32 | no | m | East, world metres. |
| y | F32 | no | m | North, world metres. |
| z | F32 | no | m | Over the ground under him (`getPosATL select 2`). |
| h | U32 | no | deg | Heading, whole degrees 0-359 clockwise from north. |
| p | U32 | no | enum | Pose: 0 other, 1 stand, 2 kneel, 3 prone. |
| l | U32 | no | enum | Lean: 0 none, 1 left, 2 right, 3 up, 4 down. |
| o | U32 | no | enum | Ordered stance: 0 auto, 1 up, 2 middle, 3 down. |
| d | F32 | no | 0-1 | Damage. |
| veh | U32 | no | id | The vehicle he is in; 0 none. |
| vx | F32 | no | m/s | Velocity east. |
| vy | F32 | no | m/s | Velocity north. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.vs

A vehicle's sample.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| veh | U32 | no | id | The vehicle. |
| x | F32 | no | m | East, world metres. |
| y | F32 | no | m | North, world metres. |
| z | F32 | no | m | Over the ground. |
| h | U32 | no | deg | Heading, whole degrees 0-359. |
| d | F32 | no | 0-1 | Damage. |
| vx | F32 | no | m/s | Velocity east. |
| vy | F32 | no | m/s | Velocity north. |
| crew | Json | no |  | `[[u, role], ...]` from `fullCrew`, role `driver`, `gunner`, `commander`, `turret` or `cargo`; `[]` when empty. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.shot

`Fired`.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| u | U32 | no | id | The shooter. |
| weapon | Str | no |  | The weapon's class. |
| ammo | Str | no |  | The ammunition's class. |
| x | F32 | no | m | Muzzle east, world metres. |
| y | F32 | no | m | Muzzle north, world metres. |
| z | F32 | no | m | Muzzle height, ASL. |
| az | F32 | no | deg | Azimuth, clockwise from north. |
| el | F32 | no | deg | Elevation. |
| impact_x | F32 | yes | m | Where it hit or exploded, east; null when not seen. |
| impact_y | F32 | yes | m | Impact north. |
| impact_z | F32 | yes | m | Impact height, ASL. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.hit

`Hit`.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| u | U32 | no | id | The victim. |
| by | U32 | no | id | The instigator; 0 unknown. |
| dmg | F32 | no | 0-1 | Damage of this hit. |
| d | F32 | no | 0-1 | Damage after it. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.kill

`EntityKilled`.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| u | U32 | no | id | The victim. |
| killer | U32 | no | id | The killer (a vehicle when shot from one); 0 unknown. |
| by | U32 | no | id | The instigator; 0 unknown. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.object

A mission object (wall, box, simple object), when first seen.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| o | U32 | no | id | The object's recorder id (own counter, from 1). |
| class | Str | no |  | `typeOf`. |
| simple | Bool | no |  | `isSimpleObject`. |
| ring | Json | no | m | Four `[x, y]` corners of the `boundingBoxReal` box at its bottom, counter-clockwise. |
| z0 | F32 | no | m | The box's lowest point, ASL. |
| z1 | F32 | no | m | The box's highest point, ASL. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.objgone

A mission object deleted or destroyed.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| o | U32 | no | id | The object. |
| why | Str | no |  | `deleted` or `destroyed`. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.gstate

A group's behaviour, modes or current waypoint changed.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| g | U32 | no | id | The group. |
| beh | Str | no |  | `behaviour leader _g`. |
| combat | Str | no |  | `combatMode`. |
| speed | Str | no |  | `speedMode`. |
| wp | U32 | no | index | `currentWaypoint`. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.waypoints

A group's waypoint list changed; one row per waypoint.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| g | U32 | no | id | The group. |
| i | U32 | no | index | Position in the list. |
| x | F32 | no | m | East. |
| y | F32 | no | m | North. |
| type | Str | no |  | Waypoint type. |
| beh | Str | no |  | Behaviour. |
| speed | Str | no |  | Speed mode. |
| radius | F32 | no | m | Completion radius. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.mark

A free marker of a test mission (a phase, a manual mark).

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| text | Str | no |  | The mark's text. |
| fields | Json | no |  | Further fields as a JSON object. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.player

A player takes a unit or leaves it (connect, disconnect, respawn, team switch, Zeus remote control).

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| uid | Str | no |  | `getPlayerUID` (Steam ID). |
| name | Str | no |  | Profile name. |
| unit | U32 | no | id | The unit's recorder id. |
| op | Str | no |  | `take` or `leave`. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.member

A unit joins or leaves a group, or the leader changes.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| unit | U32 | no | id | The unit. |
| group | U32 | no | id | The group. |
| op | Str | no |  | `join`, `leave` or `leader`. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.marker

A map marker created, updated or deleted.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| name | Str | no |  | Marker name. |
| op | Str | no |  | `create`, `update` or `delete`. |
| owner | U32 | yes | id | Owning unit; null when unknown. |
| channel | Str | no |  | Channel name. |
| type | Str | no |  | Marker type. |
| color | Str | no |  | Colour. |
| text | Str | no |  | Text. |
| shape | Str | no |  | `ICON`, `RECTANGLE`, `ELLIPSE` or `POLYLINE`. |
| size_x | F32 | no |  | Size x. |
| size_y | F32 | no |  | Size y. |
| dir | F32 | no | deg | Direction. |
| x | F32 | no | m | Position east. |
| y | F32 | no | m | Position north. |
| alpha | F32 | yes |  | `markerAlpha`, from 0 (not to be seen) to 1; null in runs recorded before it was added. |
| brush | Str | yes |  | `markerBrush`, how an area is filled: `Solid`, `SolidFull`, `SolidBorder`, `Border`, `Horizontal`, `Grid` and so on; null in runs recorded before it was added. |
| poly | ListF32 | yes | m | Polyline points as `x0, y0, x1, y1, ...`; null for other shapes. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.server

Server load, every 10 s.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| fps | F32 | no | 1/s | Server fps. |
| fps_min | F32 | no | 1/s | `diag_fpsMin`. |
| units | U32 | no | count | Units. |
| groups | U32 | no | count | Groups. |
| rec_ms | F32 | no | ms | The recorder's own cost since the last row. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.env

Environment, every 60 s.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| overcast | F32 | no | 0-1 | Overcast. |
| rain | F32 | no | 0-1 | Rain. |
| fog | F32 | no | 0-1 | Fog. |
| wind_x | F32 | no | m/s | Wind east. |
| wind_y | F32 | no | m/s | Wind north. |
| sun_or_moon | F32 | no | 0-1 | `sunOrMoon`. |
| daytime | F32 | no | h | Time of day, hours. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.side

A unit changes side.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| unit | U32 | no | id | The unit. |
| side | Str | no |  | The new side. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.respawn

A unit respawns.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| unit | U32 | no | id | The new unit. |
| old_unit | U32 | yes | id | The unit it replaces; null when unknown. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.owner

Which machine owns a man: when he is first seen, and when the server's poll (once a second) finds
another owner, or at his death. A man's shots, hits and wounds are complete while his machine is 2 (the server) or a
machine that is `on` in `core.client`; otherwise they are what the server saw.

"Complete" has these limits:
- around a change of owner (`t` is up to a second late) and within a second of an `on` or `off`,
  single events can be missing or there twice;
- when a client crashes or leaves, its last second is missing (its `off` is at its last message) and
  the shots of the last 15 s whose projectile had not ended; the same at the run's end;
- a shot's impact is null when nobody saw it: the projectile ended in the air, or was still there
  after 15 s on a client (a placed mine), or at the run's end.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| u | U32 | no | id | The man. |
| machine | U32 | no | machine id | The machine that owns him (`owner`); 2 is the server. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.client

A client with the mod starts or stops recording its own men's shots, hits and wounds.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds: for `on` the agreed start, for `off` its last message (1 ms after the `on` when none came). |
| machine | U32 | no | machine id | The client's machine id, as `src` in its rows. |
| uid | Str | no |  | Its player's `getPlayerUID` (Steam ID), `HC<n>` for a headless client. |
| version | Str | no |  | The addon's version on that machine. |
| op | Str | no |  | `on` or `off`. |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |

### core.end

Recording stopped.

| name | type | nullable | unit | meaning |
|---|---|---|---|---|
| t | I64 | no | ms | Mission time (`time`), milliseconds. |
| reason | Str | no |  | `stop`, `mission end`, `crash` or `abandoned` (a new run started while this one was open: its mission was left without `Ended`/`MPEnded`, e.g. `#restart`). |
| src | U32 | yes | machine id | Machine that stamped the row; null for rows written by the server itself. |
| arrived | I64 | yes | ms | Mission time the row arrived at the server; null for server-stamped rows. |


## Push batch (SQF → extension)

Not part of the stable file format: how the mission's SQF hands rows to the extension
(`"hotwash" callExtension [cmd, [args]]`, which loads `hotwash_x64.so` / `hotwash_x64.dll`). It may change with the extension and its SQF
together. Every command returns `[result, code]`: code 0 is success; an error comes back as
`[message, 9]` (arma-rs's code for an error; SQF checks `_code != 0`).

### Commands

| command | arguments | result |
|---|---|---|
| `start` | `[run_id, dir, meta_json]` | the run folder; a run still open is ended `abandoned` first |
| `register` | `[table_def_json]` | the plugin table's id for batch records |
| `push` | `[batch]` | `""` queued, `"full"` dropped (counted) |
| `client` | `[machine, arrived_ms, message]` (strings) | as `push`; a client's message, queued in order with the batches |
| `run` | `[]` | `{"run", "dir", "t0"}` as JSON |
| `stop` | `[reason]` | the merged run folder once written; `""` when idle |
| `status` | `[]` | counts as JSON; `{"recording": false}` when idle |

- `start`: the runs folder is `dir`, else the extension's environment `HOTWASH_RUNS`, else
  `hotwash-runs` in the server's working directory. Before creating the run it recovers every
  run there (a folder with a `run.json` holding `format`) that still has a table folder with
  `part-*.parquet` files (a crash, or a finish cut short). Recovery removes only the writer's
  own files (parts and `part-*.parquet.tmp`) and a table folder only once it is empty;
  anything else in the runs folder is left alone. The run id is a
  folder name (letters, digits, `.`, `_`, `-`).
- `stop` reason: `""` or `stop`, or `mission end`.

### Meta JSON

`{"mission": "...", "world": "...", "world_version": "<40 hex digits>", "t": "<ms>", "settings": {...},
"tags": {...}}`. `world_version` may be missing; one that is not 40 hex digits is left out, and the
run starts all the same. `t` is the mission time at the start in ms (a number or a decimal string),
the run's `t0`. The
settings the extension reads, filled with these defaults when missing and written to
`run.json` as used: `dev_m` 1, `turn_deg` 20, `gap_s` 10, `dmg_step` 0.05, `tick_s` 0.25,
`part_s` 60 (a part's span). Other settings and the tags are kept as given.

### Table definition JSON

`{"name": "ace.wound", "version": "1.0", "columns": [{"name": "t", "type": "I64"},
{"name": "part", "type": "Str", "nullable": true}], "timed": true}`. `plugin` defaults to the
name's prefix; `nullable` to false, `timed` to true; types as in the Types section. `core.*` is
refused, and so is registering a table again once it has rows. The addon's `hotwash_fnc_register`
builds it (`docs/plugins.md`): `t` first, the plugin's columns, then nullable `src` and
`arrived`; `hotwash_fnc_record` sends `[table_id, [t, value, ...]]` records.

### Batch

```text
batch  = [t, [frame, ...], [record, ...]]
frame  = [t, [state, ...]]               every man's raw state at one tick
       | [t, [state, ...], true]         a death: every state is a sample
state  = [u, [x, y, z], h, anim, upos, dmg, veh, [vx, vy, vz]]
record = [kind, t, value, ...]           a core table's row
       | [table_id, [t, value, ...]]     a registered plugin table's row
```

- Text is `str` of the SQF array; every `t` is ms of mission time as a number or a decimal
  string (`toFixed 0`, since `str` keeps six significant digits).
- States become `core.s` rows by the movement rule (design 6.3), not one per state.
- A core record's values are its table's columns in order (`t` first). Trailing nullable
  columns (`src`, `arrived`, ...) may be left out. A core table's `side` is written lowercase
  (`west`, `east`, `guer`, `civ`, else `unknown`), `h` rounded to whole degrees 0-359, `crew`
  given as `[[u, role], ...]` with the role lowercased.
- A Json column takes an SQF array or number (converted) or a string holding JSON text.
- A plugin record's values are all its table's columns in order, trailing nullable ones
  optional.
- Records are written before the frames' samples. A record or state that does not read is
  skipped and counted (`status` `bad`), the rest of the batch goes on.

### Record kinds

| kind | table | note |
|---|---|---|
| `unit` | core.unit | the earlier recorder's `slot` field is gone (moved to a mission tool's plugin) |
| `group` | core.group | |
| `veh` or `vehicle` | core.vehicle | |
| `vs` | core.vs | |
| `shot`, `hit`, `kill` | core.shot, core.hit, core.kill | a shot's `impact_x/y/z` trail and may be left out (null); the addon sends a shot once its projectile's first `HitPart` or `Explode` fired (they give the impact), or at the push after its projectile is gone without either, or at the stop (the impact null), so its `t` may lie in a part already closed (the merge sorts it in) |
| `obj` or `object` | core.object | `ring` as `[[x, y], ...]` |
| `objgone` | core.objgone | `why` is `deleted` or `destroyed` |
| `gstate` | core.gstate | |
| `wps` or `waypoints` | core.waypoints | `[t, g, [[x, y, type, beh, speed, radius], ...]]`, a row per waypoint, `i` from 0 |
| `mark` | core.mark | `[t, text, [[key, value], ...]]`, the pairs as a JSON object |
| `player` | core.player | `[t, uid, name, unit, op]`; the addon's poll of `allUsers` once a second (take when a player is in a unit he was not in, leave when no longer) and `PlayerDisconnected` (the leave at once); headless clients are not players and give no rows |
| `member` | core.member | `[t, unit, group, op]` from the group handlers `UnitJoined`, `UnitLeft` (also when a man dies), `LeaderChanged`; a group first seen after a man joined it gets his join then |
| `marker` | core.marker | `owner` is `any` (nil) when unknown (script markers, the start scan); `channel` is `global`, `side`, `command`, `group`, `vehicle`, `direct`, `custom<n>` or `script` (no channel, -1); `poly` left out unless the shape is `POLYLINE`. The addon writes a create and the updates at the next push (once a second) with the marker's state then, at the time of the event: a script's `createMarker` and `setMarker*` in one frame give one create row. A create, and the row of each marker at the start, waits at least 10 frames, since missions often hide a marker shortly after they made it |
| `server`, `env` | core.server, core.env | every 10 s and 60 s of mission time; `rec_ms` the ticks' and handlers' ms since the last row |
| `side` | core.side | from the group poll: `side` of the man (`setCaptive`: `civ`; a renegade's `ENEMY` reads `unknown`) |
| `respawn` | core.respawn | `[t, unit]` or `[t, unit, old_unit]`: `old_unit` left out when the old one was never recorded |

| `owner` | core.owner | `[t, u, machine]`; also what a client's rows are checked against |
| `client` | core.client | `[t, machine, uid, version, op]`; `on` lets the machine's rows in from `t` |
| `net` | none | `[u, netId]`: the `netId` of a man or vehicle, by which clients name him |
| `until` | none | `[machine, t]`: the server records the machine's men again from `t`; its later rows are dropped |
| `treat` | ace.treat | `[t, unit, medic, what, item, part]`: a treatment the server saw, `medic`, `item` and `part` `any` when unknown; written after the joining ("Treatments") |

`s` and `end` are not records: samples come from frames, the end from `stop`.

### Client message

What a client with the mod sends once a second (`str` of an array), handed on unread by the
server's SQF: `[record, ...]`, each `t` already in the server's mission time.

| record | table |
|---|---|
| `["shot", t, netId, weapon, ammo, x, y, z, az, el]`, with `impact_x, impact_y, impact_z` after it when seen | core.shot |
| `["hit", t, netId, instigator's netId, dmg, d]` | core.hit |
| `["wound", t, netId, part, type, severity]`, with `shooter's netId, ammo` after it when known | ace.wound |
| `["treat", start, end, patient's netId, medic's netId, what, item, part, done]`, `item` and `part` `any` when there is none | ace.treat, see "Treatments" |

- Nobody is `""` (or nil). `src` is the machine the server saw as the sender (the engine does not
  tell for a headless client: its own word, taken only for a machine the server knows as one); `arrived` is the mission time of the arrival. A `t` after `arrived` is cut to it and counted.
- A row is written once its man is known, the sender owned him within 2 s of `t` and the machine was
  `on` at `t`. It waits up to 10 s of mission time after its arrival for that and for its shooter;
  then an unknown shooter becomes 0 (null in ace.wound) and any other incomplete row is dropped.
  At most 5000 rows of one machine wait.
- `status` counts per machine under `clients`: `rows` written, `dropped` (also a row its table
  refuses, which counts as `bad` too), `clamped`, `clamp_max_ms`.

### Treatments

What the server saw decides that a treatment happened; what the medic's machine tells adds to it. The
extension joins the two before a row of `ace.treat` is written, so none is there twice.

- A `treat` of a client needs both men known and the machine `on` at its `end`; the sender need not own
  the medic (a person may control another machine's man).
- It fits what the server saw at `t` if patient and `what` are the same, the medics and the parts too
  where the server knows them, and `t` lies from 1 s before its `end` to 5 s after it; for
  `medicine` and `iv` the items as well. Of several the first ended one is taken, and only once. A
  `stitch` fits from 1 s before its `start` and for each wound it closed; one under way at `t` goes
  before one that ended. One that was broken off (`done` false) fits only as a `stitch`.
- What the server saw without a medic does not take a `treat` that also fits something it saw with one:
  no medic is better than a wrong one.
- What the server saw is decided 10 s after its `t`, or at the run's end. Joined, the row has the client's `end` (for a
  `stitch` the server's `t`), medic, item, part, and its machine and arrival in `src` and `arrived`. Alone, it has the server's values.
- A client's `treat` that fits nothing took no effect and is dropped and counted so. One that was broken
  off (`done` false) is written from the client alone, except `cpr`, `stitch` and `tourniquet_off`, whose
  failing in ACE does not mean that.
- `what` is `bandage`, `tourniquet`, `tourniquet_off`, `splint`, `medicine`, `iv`, `cpr`, `stitch` or
  `full_heal`.
