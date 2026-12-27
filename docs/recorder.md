# Design: the hotwash recorder (plugins, Parquet format)

Date: 2026-11-26, approved. The recorder part of hotwash; the whole project (viewer, map packs,
baker) is in `docs/superpowers/specs/2026-12-26-hotwash-design.md`.

## 1. Intent

Our group wants an OCAP2 replacement for its own sessions: rewatch fights together, see who
shot whom, and look at statistics per player across sessions. The recorder records any mission
through a CBA setting, and other mods add their own records as plugins. The plugin interface and
the record format should be stable early.

## 2. Goals, non-goals, anti-goals

**Goals**

- Records any mission on our server with no mission script: a CBA setting turns it on.
- What a session needs: every unit and vehicle with its track, pose and lean; groups and who is
  in which group, including changes; shots, hits and kills with the right shooter; ACE medical
  wounds, unconsciousness and deaths with the real instigator; players with their Steam ID;
  map markers; waypoints.
- Sessions of several hours with about 40 players and 100 AI on the server.
- A stable plugin interface and record format, changed only through versions and migrations.
- Other mods (for example a mission tool with its own choices, picks and orders) add their
  records as plugins.
- A live view about one minute behind, through the same files (a later milestone uses it).

**Non-goals (for now)**

- Surviving a server crash beyond losing the open minute.
- The knowledge polls (`targetsQuery` per group): a later plugin, off by default.
- Intercept or a native engine binding (section 8).

**Anti-goals: a failure even if it works**

- Kills or wounds attributed to the wrong unit (for example the engine's killer under ACE).
- Noticeable cost to the server during a session (section 7).
- A format that cannot read last month's runs after a change.
- A recorder that only works when the mission was written for it.

## 3. Constraints

- **Server stack:** CBA only plus the recorder's own extension; ACE optional and detected. No
  LAMBS.
- **Client capture was decided after a load test** (section 6.4: an optional client mod): server only, code sent to clients,
  or a client mod. Remote execution is allowed and BattlEye is off on the group's server.
- **Locality is not settled.** Whether the server sees every shot of a remote unit, and where its
  projectile ended, is unclear; `Hit` and ACE medical's local events fire where the unit is local.
  Section 6.4 covers it and the capture probe settles it.
- **The session server runs Windows;** the dev server runs Linux. Both builds from milestone 1.
- **Two extensions cannot share memory.** A plugin talks to the recorder through SQF or writes
  its own files (section 5).
- **Parquet files are readable only once closed** (the footer holds the index).

## 4. Repo and layout

HEMTT for the addon, `arma-rs` for the extension, a Cargo workspace, mise tasks. The
extension builds for Linux (`hotwash_x64.so`, the dev server; SQF calls it as `"hotwash"`) and Windows (`hotwash_x64.dll`, the
group's session server), both in CI and in the release task from milestone 1.

A native plugin in another repo depends on `hotwash_writer` and `hotwash_format` as a git
dependency pinned to a tag, so both sides move format versions together.

```
addons/main/            the recorder addon (CBA settings, capture, plugin API); prefix hotwash_
addons/ace/        the ACE medical plugin (SQF); loads only with ace_medical
extension/             libhotwash: receives pushes, applies the movement rule, writes Parquet
crates/format/     record kinds, schemas, versions, migrations (no I/O)
crates/writer/     the Parquet part writer, used by libhotwash and by native plugins
tools/                 synthetic run generator, validator, probes (each with a README row)
docs/                  format spec (the stable contract), plugin guide, designs
```

The viewer, the map library and the statistics move in later milestones (section 9).

## 5. Approaches

### 5.1 The plugin interface (user picked B)

| | How plugins add records | For | Against |
|---|---|---|---|
| A | all through SQF: `[kind, fields] call hotwash_fnc_record` | one way in | a native plugin's records make a Rust → SQF → Rust trip, 1-16 kB a tick |
| **B (picked)** | SQF plugins as in A; native plugins write their own tables with the shared `hotwash_writer` crate, on the run's clock and the recorder's ids | no trip for native plugins; SQF plugins stay simple | two ways in, one set of rules |
| C | one extension loading plugins as dynamic libraries | one process | no stable Rust ABI; overkill for one native plugin |

Rules for both ways in:

- A plugin registers at mission start (`hotwash_fnc_register`): its name, its version, and each
  record kind with its columns and types. Names are prefixed: `ace.wound`, `example.pick`.
  Schemas are fixed for the run (no column added mid-run).
- Ids come from the core: `hotwash_fnc_id` returns the run's number for a unit, vehicle, group or
  object, so every table joins on the same ids.
- Times are the core's clock (mission time in ms, as now).
- A native plugin gets the run folder, the run id and the clock from `hotwash_fnc_run` and passes
  them to its own extension, which opens its tables with `hotwash_writer`.
- Readers ignore kinds and plugins they do not know.

### 5.2 The file format (user picked 3)

| | During the run | After | For | Against |
|---|---|---|---|---|
| 1 | JSON lines in zstd frames | Parquet by a converter | readable, self-describing | two formats to keep stable; conversion of a long run |
| 2 | binary log (MessagePack) in zstd frames | Parquet | a little smaller and faster than 1 | a third format, needs a tool to read |
| **3 (picked)** | Parquet parts, one closed file per table per minute | parts merged into one file per table | one format; no converter; live view; DuckDB reads it directly | schemas fixed per run; a crash loses the open minute |

The user does not need crash safety beyond a minute, which removed 1's advantage.

## 6. The recorder (milestone 1)

### 6.1 Start and stop

- CBA settings (server, mission-overridable): `hotwash_enabled` (default off), `hotwash_dir` (else
  `HOTWASH_RUNS` in the extension's environment, else `hotwash-runs` in the server's folder),
  `hotwash_minPlayers` (start only once this many players are in, default 1), the movement rule's
  parameters (section 6.3), `hotwash_partSeconds` (default 60).
- Starts at mission start when enabled (CBA `postInit`, server); stops at mission end. The old
  call `[] call hotwash_fnc_start` still works for missions and tests that want to start it
  themselves, with the same optional run id, tags and folder.
- The run id is `<mission>-<yyyymmdd>-<hhmmss>` (UTC) as now.

### 6.2 Core records (all milestone 1)

Kept from the earlier recorder: `run`, `unit`, `group`, `vehicle`, man samples
`s`, vehicle samples, `shot`, `hit`, `kill`, `object`, `objgone`, `gstate`, `waypoints`, `mark`,
`end`. Moved to plugins: `know`, `lost` (knowledge plugin, later); `order`, `choice`, `pick`,
`task`, `plan`, `contact`, and the unit's slot (a mission tool's plugin).

New:

- **Players:** `player` when a player takes a unit and when they leave it (connect, disconnect,
  respawn, team switch, Zeus remote control): Steam ID (`getPlayerUID`), profile name, the unit's
  id. The Steam ID is what statistics across sessions group by. Steam IDs are stored (the user
  agreed; may be removed later).
- **Group changes:** `member` when a unit joins or leaves a group, and when the leader changes.
  Today a man's group is written once, when he is first seen.
- **Markers:** `marker` on create, update and delete: name, owner, channel, type, colour, text,
  shape, size, direction, position, polyline points.
- **Server load:** `server` every 10 s: server fps, `diag_fpsMin`, units, groups, the
  recorder's own cost.
- **Environment:** `env` every 60 s: weather, fog, light (`sunOrMoon`), time of day.
- **Side changes and respawns** as their own records.
- **Projectile end points** for `shot`: where it hit or exploded (OCAP2 records the path; we start
  with the end point; the full path is a later issue).

The capture probe (an issue in milestone 1) checks which engine events exist for these
(mission event handlers `MarkerCreated`, `MarkerUpdated`, `MarkerDeleted`, `PlayerConnected`,
`PlayerDisconnected`, group event handlers `UnitJoined`, `UnitLeft`, `LeaderChanged`) and falls
back to a poll where one does not.

### 6.3 Movement rule

Unchanged from today (measured in the 2026-10-31 design, section 2.4): SQF reads each man's raw
state every 0.25 s and pushes it; the extension's writer applies dead reckoning (1 m off, 20°
turn, 10 s at most, at once on a pose, lean, damage or vehicle change). The parameters become
CBA settings and are kept in the `run` record.

### 6.4 Shots and hits from players and headless clients (an optional client mod)

**Decided 2026-12-26: an optional mod on clients.** Players load the same `@hotwash` as the
server; nothing depends on it. The owner of a man records his shots, hits and ACE wounds if the owner
is the server or a machine with the mod; for all others the server records what it sees. The
reason: only the owner of a shooter is sure to get all his events in a heavy firefight, and `Hit`
never reaches the server for a remote man (in `rec_check.sh` `client` the server got none of about
1000 hits on the men of a client without the mod). The transport is path 2 below, one text per client and
second, with the code in the mod instead of sent at join. A client stamps in the server's mission
time, which it measures itself (not `serverTime`). `core.owner` and `core.client` say whose events
are complete. Design: `docs/superpowers/specs/2026-12-26-client-capture-design.md`; the message:
`docs/format.md`.

The load test's recommendation (path 1, the server alone) was overruled for completeness. What
follows is how the choice was prepared.

The user wants no code sent to clients unless it is needed. What the other recorders do (read in
their source, 2026-11-26):

- **R3** (archived 2017, server only): a plain `Fired` handler and `MPHit` on every unit, added on
  the server; ACE's `ace_unconscious` as a CBA event on the server. Nothing sent to clients.
- **OCAP2** (current `main`): sends its fired handlers to every client with `remoteExec` (JIP
  queued) and records shots on the unit's owner. Its comments: "engine limitations in Arma 3 with
  clientside projectile simulation means that the best source of truth for state is the owner",
  and "FiredMan can sometimes fire on remote units". It follows each projectile to its impact,
  which the server's copy of a remote unit's bullet may not show correctly.

So the server probably sees that a remote unit fired. Wrong impact points come largely from
network delay and Arma's netcode, so a correctness probe would mostly measure the netcode; the
user does not want one. The open question is the cost: what capturing on clients and bringing the
data back costs the server in a heavy firefight.

**The return paths** (BattlEye is off on the group's server, so a client extension needs no
whitelisting):

| | Path | Server's work | For | Against |
|---|---|---|---|---|
| 1 | server's own handlers only, nothing on clients | one handler run per shot it sees | nothing on clients | may miss shots and impacts of remote units |
| 2 | client code batches once a second and sends one string with `remoteExecCall` to one server function, which hands it to the extension unparsed (no CBA event per record) | one call and one `callExtension` per client per second, whatever the shot count | no client mod if the code is sent at join; the game's own connection | code sent to clients (the user prefers to avoid it); uses the game's network |
| 3 | a client mod with its own extension sends batches over UDP or HTTP to a receiver thread in the server extension | none in SQF | no load on the Arma server or the game's network | every player loads the mod (gaps for anyone without it); a port the clients reach; clients trusted (internal group) |

One CBA event per record is not a candidate: a network message and a script run on the server per
bullet is what the user expects to overwhelm the server in a firefight.

**Order and late data, for paths 2 and 3:** each record is stamped where it happened with
`serverTime` (kept in step on all machines) and its source machine. The extension keeps a minute's
part open 10 s after the minute ends; later records go into the next part with their own time,
and the merge sorts. Each record also gets its arrival time, so the delay per client is measured.

**The load test (first issue of milestone 1, before choosing):** on the Linux dev server, with
headless clients standing in for players (a headless client is an ordinary client and can load
the client mod and its extension). Each headless client produces events at 5, 50 and 500 a second
through each path. Measured with our own counters as `hotwash_probe` does (the recorder's
`diag_tickTime` sums, frames against off windows): the server's cost per frame, frames lost, the
delay, the order after the merge, and for path 3 the client's own cost. The Arma Script Profiler
is left out (its Linux build is 32-bit; the dev server is 64-bit). The user picks the path from the
numbers.

The capture probe stays for what the engine and ACE give the server (section 6.2's events,
section 6.5's shared medical values), not for shot correctness.

### 6.5 ACE medical (kills and wounds in milestone 1)

The group runs the latest ACE3 release, without KAT (KAT is under review, so detection keeps a
second path open). ACE is installed on the dev server for the ACE probe (an issue in milestone 1);
the names below are from memory and are checked there before anything is built on them.

- **Detection:** `isClass (configFile >> "CfgPatches" >> "ace_medical")` at start; the `run`
  record gets `ace_medical: true` and ACE's version.
- **Basic or advanced:** current ACE3 has no single switch; "basic" is a preset of settings
  (advanced bandages off, advanced medication off, and others). The `run` record keeps the
  medical settings themselves (`ace_medical_*`, `ace_medical_treatment_*`) and a derived
  `ace_mode` of `basic`, `advanced` or `custom`. If the group runs an older ACE with a real
  switch, or KAT on top, the probe records which, and the plugin reads that instead.
- **Where the data comes from:** ACE shares a unit's wounds and its heart rate and blood
  pressure with every machine (a medic sees them), so the server reads that state itself and
  writes it when it changes. What only the unit's own machine knows (the shooter and ammo of a
  wound, the instigator of a death) comes from ACE's local events, unless the probe finds it
  shared (ACE may broadcast the last instigator); section 6.4 decides how.
  The probe checks which values are shared; blood volume may not be.
- **Records** (`ace.*`, written by `addons/ace`, a plugin of the core):
  `ace.wound` (unit, body part, wound type, severity, shooter, ammo), `ace.uncon` (unit, on or
  off), `ace.death` (unit, the instigator ACE names, the cause).
- **Kills:** with ACE on, the core's `kill` takes its killer from ACE's last instigator, not the
  engine's (the engine often names nobody or the unit itself).
- **Milestone 2:** treatments (who treated whom with what), vitals (heart rate, blood pressure,
  blood volume where shared, pain) written when they change.

### 6.6 Push from SQF

Speed is spent in SQF's `str` of the batch and `callExtension` (about 61 ms a minute at 60 men,
2026-10-31 design, section 2.9). Milestone 1 measures alternatives before the format freeze:
fewer, larger pushes; a flatter batch; `callExtension` with an array of strings instead of one
`str`.

## 7. Files, versions, performance

### 7.1 Layout of a run

```
<runs>/<run id>/
  run.json                         the run record, the plugins and their versions, the settings
  core.s/part-0001.parquet ...     one closed file per table per part (default 60 s)
  core.kill/part-0001.parquet ...
  ace.wound/part-0001.parquet ...
  example.pick/part-0001.parquet ... written by a native plugin through hotwash_writer
  <table>.parquet                  after the run: the parts merged, the parts removed
```

- Each part's metadata holds the format version, the plugin's name and version, and the part's
  time span. A reader takes the merged file if it exists, else the parts in order.
- A crash leaves the parts; the next start of the extension (or the viewer) merges them and
  writes an `end` with reason `crash`.
- Live view: a reader lists the parts while the run goes on; at most one part behind.

### 7.2 Versions and migrations

- The core format has one version (`hotwash_format::VERSION`); each plugin has its own.
- A change that adds a column with a default is a minor version; readers fill the default.
  Anything else is a major version with a migration in `hotwash_format` that rewrites old runs.
- `docs/format.md` is the contract: every table, column, type, unit and version, with its
  history. A test checks that the code's schemas match it.

### 7.3 Performance targets and the checks before freezing version 1

Targets (my proposal): the recorder's SQF at most 0.5 % of the server's time with 40 players
and 100 AI, no frames lost against an off window, writing a part under 200 ms on the writer
thread, memory under 50 MB.

1. **Synthetic run, no Arma:** a generator in `tools/` feeds the writer 3 hours of 150 units
   (movement, fights, ACE wounds) as fast as it can: size per hour, part write time, memory,
   merge time.
2. **VR server run:** as many AI as the server holds, 30 minutes, recorder on and off windows
   (`tools/probes/rec_check.sh` mode `load`): server cost, frames lost, the pieces of the tick.
3. **A real session** of the group, the last step of milestone 1: the same numbers, with
   players and ACE.

Version 1 is frozen after 1 and 2; 3 may still cause a minor version.

## 8. Intercept

Not now. The whole recorder costs about 380 ms a minute at 60 AI; Intercept could save the push
and some reads, maybe 150-200 ms a minute, at the price of C++ engine hooks that break on game
updates, a thinly maintained project (last activity found: August 2024), and unclear BattlEye
status. A Rust rewrite of it means doing the engine hooking ourselves. Reconsider only if check 3
shows SQF as the bottleneck.

## 9. Milestones

The milestones are the hotwash repo's GitHub milestones (M1 recorder moved in, M2 map packs and
baker, M3 viewer, M4 ACE medical complete, M5 statistics per player, Later).

## 10. Decided by the user (2026-11-26)

- Client capture (2026-12-26): an optional client mod; the owner's rows replace the server's
  (section 6.4). Before that: the load test of section 6.4 first, then the user picks the path. Avoid sending
  code to clients if the numbers allow. BattlEye is off.
- The session server runs Windows: build for Linux and Windows.
- Latest ACE3, no KAT for now (under review); ACE may be installed on the dev server.
- Steam IDs are stored; may be removed later.

My calls, open to correction: the git dependency pinned to a tag; the performance targets of
section 7.3.

## 11. Left to the builder

The record kinds' exact columns (within section 6.2), the batch encoding between SQF and the
extension, the generator's fight model, the part writer's threading, the names of CBA settings,
how the merge runs (on stop, in the background).
