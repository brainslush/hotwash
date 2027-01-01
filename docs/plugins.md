# Plugins

On the recorder's side a plugin adds tables to a run; on the viewer's side one shows them. This
first part is the recorder's, [the second](#viewer-plugins) the viewer's.

A plugin adds its own tables to a run (design 5.1). There are two ways in, with one set of
rules: an SQF plugin hands its rows to the core through `hotwash_fnc_record`; a native plugin (an
extension of its own) writes its tables itself with the `hotwash_writer` crate.

## Rules for both

- **Names.** A plugin is a lowercase name `[a-z0-9_]`; `core` is the recorder's. Its tables are
  `<plugin>.<kind>` (`ace.wound`, `example.pick`), a folder `<run>/<plugin>.<kind>/` of parts
  while the run goes on and `<run>/<plugin>.<kind>.parquet` after.
- **Schemas** are fixed for the run: registered at its start, before the first row, never
  changed after it. Column types are those of `docs/format.md` (Types).
- **Time.** Every table's first column is `t`, I64, ms of mission time (`time`), the
  core's clock.
- **Ids** come from the core: `[object_or_group] call hotwash_fnc_id` gives the number the core
  tables use, so a plugin's rows join them: a man or vehicle `core.unit.u` / `core.vehicle.veh`
  (one counter), a group `core.group.g`, a mission object (simple object, Static, Thing) the
  `core.object` number; 0 for null, for what the core does not number, and when not recording.
  The first call for something not yet seen queues its core record, as the core does.
- **Versions.** Each plugin has its own `<major>.<minor>` (design 7.2): a minor adds a nullable
  column or a table, anything else is a major. Every part's metadata holds the plugin and its version; at
  the end the core lists every plugin and version in `run.json`'s `plugins`.
- Readers ignore tables and plugins they do not know.

## The run's events (CBA, server, local)

| event | arguments | when |
|---|---|---|
| `hotwash_started` | `[run_id]` | the run has started (`hotwash_fnc_start`), before its first push: register here |
| `hotwash_stopping` | `[run_id]` | `hotwash_fnc_stop` begins, before the last push and the extension's stop: record the last rows, finish a native writer here |

Handlers are added in the mission's or addon's preInit or postInit (before
`CBA_settingsInitialized`, when the auto start runs).

## SQF plugins

```sqf
["hotwash_started", {
    params ["_run"];
    ["demo", "1.0", [
        ["ping", [["u", "U32", true], ["g", "U32", true], ["alive", "U32"]]]
    ]] call hotwash_fnc_register;
}] call CBA_fnc_addEventHandler;

// later, any time while recording
["demo.ping", [[_man] call hotwash_fnc_id, [group _man] call hotwash_fnc_id, 12]] call hotwash_fnc_record;
```

- `[plugin, version, kinds] call hotwash_fnc_register` → `true` when every kind registered.
  `version` is a string; `kinds` is `[[kind, [[column, type, nullable], ...]], ...]`,
  `nullable` false when left out. The core adds `t` first and `src` (U32), `arrived` (I64)
  last, both nullable: a kind names none of `t`, `src`, `arrived`. Refused (`false`, logged)
  when not recording, after the run's first push, for a bad plugin name (lowercase
  `[a-z0-9_]`, not `core`), a version that is not a string `<major>.<minor>`, a malformed kind or
  column (a `nullable` that is not a boolean, a column named `t`, `src` or `arrived`), and by the
  extension for an unknown type; each refusal logs an `[hotwash] register <plugin>: ...` line, not a
  script error. A kind refused does not stop the others.
- `[table, row] call hotwash_fnc_record` → `true` when queued. `row` is the kind's columns in order
  without `t` (the core puts the time of the call); `nil` is null, trailing nullable columns may
  be left out. `src` and `arrived` stay null for SQF rows. The row goes with the next push (once
  a second). A table not registered in this run: the row is dropped and the first one per name
  logs `[hotwash] unknown table <name>`. A row with a value that is not a number, string, boolean,
  `nil` or an array of these (an object, group, side, code, hash map: `str` writes them as text
  the extension cannot read) is refused (`false`), the first one per table logging
  `[hotwash] <table>: a row with a value that is not ...`; pass `[x] call hotwash_fnc_id` for an object
  or group. A row that does not fit its columns is counted as `bad` in the extension's `status`
  and logged there; it is dropped alone, the batch's other records are kept.
- Values are encoded as in `docs/format.md`, "Batch": an I64 (a time, a large count) goes as a
  decimal string (`toFixed 0`; `str` keeps only six significant digits, and an SQF number is
  exact only to 2^24), a Json column as an SQF array or number (converted) or a string of JSON
  text, a ListF32 / ListU32 column as an SQF array of numbers.
- A plugin that registers after the run's first push (its handler added late, or a register
  outside `hotwash_started`) cannot join that run: it is refused and joins the next one.
- `[] call hotwash_fnc_run` → `[run_id, run_dir, t0_ms]` (`t0_ms` a decimal string), `[]` when not
  recording.

- **The kill's killer:** `hotwash_fnc_killerHook`, when a plugin sets it (code, server), is called
  for each recorded kill: `[unit, killer, instigator] call hotwash_fnc_killerHook` →
  `[killer, instigator]`, which `core.kill` then takes instead of `EntityKilled`'s. It is a
  single slot: a second plugin that sets it replaces the first. One plugin sets it (`ace`).

`tools/probes/plugin_example/demo.sqf` is a complete one; `tools/probes/rec_check.sh` loads it
and checks its table.

## The ace plugin (`addons/ace`)

A PBO of its own beside the core's (`hotwash_ace.pbo`, CfgPatches `hotwash_ace`), loaded only
with ACE medical (`skipWhenMissingDependencies`); on the server, and on a client with the mod for the wounds of
its own men and for the treatments its medics give (`docs/format.md`, "Client message", "Treatments"). Built on the capture probe (`docs/results/2026-11-26-capture-probe.md`). Plugin
version 1.1 (1.0 had the first four tables). Tables (each with the core's `t`, `src`, `arrived`):

| table | columns | from |
|---|---|---|
| `ace.settings` | `name` Str, `value` Json (nullable) | at the start: every `ace_medical*` CBA setting but `ace_medical_gui_*` (a checkbox as JSON `true` / `false`, a number as a number, text as a JSON string); then the rows `ace_mode` (`"basic"`, `"advanced"` or `"custom"`), `ace_version`, `ace_system` (`"ace"`) |
| `ace.wound` | `unit` U32, `part` Str, `type` Str, `severity` Str, `shooter` U32 (nullable), `ammo` Str (nullable) | the rise of a body part's wounds of one class in `ace_medical_openWounds` (shared at once): one row per wound; `type` ACE's wound class (`Avulsion`, `VelocityWound`, ...), `severity` `minor`, `medium` or `large`; `part` `head`, `body`, `leftarm`, `rightarm`, `leftleg`, `rightleg`. Read once a second, and the frame after the server's own `ace_medical_woundReceived`. A reopened bandaged wound (its amount back from `ace_medical_bandagedWounds`) is no new wound |
| `ace.uncon` | `unit` U32, `on` Bool | `ace_unconscious` (global) |
| `ace.death` | `unit` U32, `instigator` U32 (nullable), `cause` Str | `ace_killed` (global): ACE's cause (`FatalInjury:Death`, `#scripted`, ...); the instigator for the server's own man `ace_medical_lastInstigator`, else the event's (the owner's), null when nobody |
| `ace.treat` | `unit` U32, `medic` U32 (nullable), `what` Str, `item` Str (nullable), `part` Str (nullable), `done` Bool | a treatment that ended (`docs/format.md`, "Treatments"): `bandage`, `tourniquet`, `splint`, `medicine`, `iv`, `cpr`, `full_heal` from ACE's log of the patient (`ace_medical_log_activity`, shared, its last 8 entries), `stitch` and `tourniquet_off` from the change at him. `done` false: broken off, known only from a medic's machine with the mod |
| `ace.body` | `unit` U32, `bleeding` F32, `arrest` Bool, `tourniquets`, `fractures`, `splints`, `open` U32 | a man's state when it changes: ACE's rate of bleeding (a row for 5 %, and when it begins or ends), cardiac arrest, and for the parts of the body a bit each: head 1, body 2, leftarm 4, rightarm 8, leftleg 16, rightleg 32. `open`: wounds that are not bandaged |
| `ace.vitals` | `unit` U32, `blood` F32 (l), `pulse` F32, `low` F32, `high` F32 (blood pressure), `pain` F32, `spo2` F32 (nullable) | every 20 s while a man has open wounds, less than 6 l of blood, is unconscious or in cardiac arrest, then once more. ACE shares another machine's men's only every 10 to 20 s |

- **Shooter and ammo** of a wound come from `ace_medical_woundReceived` (within 2 s of the wound),
  which only the owner of the man gets. So they are there for the server's own men and for the men
  of a client with the mod, which then writes the rows (`src` its machine); for the men of a client
  without the mod they are null. Both machines keep up with every man's wounds, so a man who
  changes machine is not written twice. Limit: a wound of the last second before he changes machine can
  be missed or there twice.
- **Respawn:** the new man is a unit of his own (`core.respawn`), though the engine gives him all of the
  old one's variables. What ACE still has of the old one is not recorded for him; his treatments, state
  and vitals are from 3 s after the respawn on.
- **Treatments:** ACE's log has the medic only by name. He is the living man of that name within 10 m;
  nobody or two of that name: null. The part and the item come from what changed at the patient
  within 1 s, null when that is not one. A stitch and a tourniquet taken off have a medic only from
  his machine. The log says that a bandage was put on, also when there was nothing left to bandage.
  Limit: when the log is full and repeats itself (the same few treatments by the same men within a
  minute), new ones can be missed.
- **`ace_mode`** compares the ten settings the two presets differ in
  (`tools/probes/capture_probe_presets/`): all as ACE's wiki "Basic" preset → `basic`, all as
  ACE's defaults → `advanced` (the defaults of ACE 3.21.3, read by the capture probe; an ACE that
  changes one makes an unchanged server `custom`), else `custom`. It is an `ace.settings` row, not a `run.json` tag:
  the run record is written before `hotwash_started`, and the contract has no way to add a tag.
- **Kills:** the plugin sets `hotwash_fnc_killerHook`: for the server's own man killed by ACE (cause
  not `#scripted`) `core.kill` takes ACE's last damage source and instigator, as ACE's own
  Killed handler does; a remote man keeps `EntityKilled`'s, which with ACE already names the
  shooter (ACE kills through `setHitPointDamage` with them).
- **Not recorded:** a man's wounds and treatments from before the run; the wounds of a corpse (from 0.25 s
  after his `ace.death`); what is looked at only (pulse, blood pressure), body bags and graves.
- **Cost:** the poll's time is in `hotwash_ace_cost` (`[polls, s, longest s, of it s for treatments, state and vitals]`) and added to the
  core's handler time, so `core.server.rec_ms` counts it; the poll runs every 0.5 s and looks at half of the men,
  at each once a second; one with whom nothing changed costs a few compares (`isEqualTo` on hash
  maps compares their content; an array with a nil in it is never equal). `rec_check.sh 144 acecost`
  measures it.
- **KAT** (not used yet): `hotwash_ace_fnc_system` is the seam for its detection.
- The killer hook is inert while the run's `ace` tables are not registered.
- Check: `tools/probes/rec_check.sh 12 ace PRESET=basic|advanced`; cost:
  `tools/probes/rec_check.sh 144 acecost 5`.

## Native plugins

A native plugin's extension gets the run from SQF (`[] call hotwash_fnc_run`, or the core
extension's `"hotwash" callExtension ["run", []]`, `{"run", "dir", "t0"}`) in `hotwash_started` and
attaches a writer of its own to the run folder:

```rust
let mut w = hotwash_writer::RunWriter::attach(&run_dir, "example", Version { major: 1, minor: 0 })?;
let pick = w.register(pick_def)?;   // "example.pick", plugin "example", the same version
w.push(pick, row)?;                 // row[0] is t, ms of mission time
w.tick(now_ms)?;                    // the newest mission time it has seen, as the core does
w.finish(EndReason::Stop)?;         // in hotwash_stopping, before the extension call returns
```

`crates/writer/examples/native_plugin.rs` is a complete one
(`cargo run -p hotwash_writer --example native_plugin [-- <run_dir>]`).

- `attach` needs the core's `run.json` in `run_dir` (refused when its format's major is not
  this `hotwash_writer`'s) and takes the run's part span from it
  (`part_ms`, `late_ms`), so its parts are cut like the core's: `<run>/<plugin>.<kind>/part-NNNN.parquet`,
  written through `.tmp` and renamed, each with the plugin's name and version in its metadata.
- It registers only `<plugin>.<kind>` tables of the attached plugin and version; `core.*` and
  other plugins' tables are refused. Its columns are its own (`t` first, I64, not null), no
  `src` and `arrived` added.
- It never writes `run.json`, `core.end` or a merged file. Its `finish` only writes its open
  parts.
- Its rows' ids come from `hotwash_fnc_id` (passed to the extension with the row's data).

### Finishing: the plugin first, then the core

**The rule:** a native plugin's writer is finished before the core's stop. Concretely:

- The plugin's `hotwash_stopping` handler calls its extension **synchronously** (`callExtension`,
  not a queued or threaded command), and that call returns only after `RunWriter::finish` (or
  `flush`) has returned. `hotwash_fnc_stop` raises `hotwash_stopping` before the last push and the
  extension's stop, and a CBA local event runs its handlers at once, so then the plugin's parts
  are all on disk when the core's `finish` lists the run's table folders. An extension that hands
  the finish to a thread of its own must wait for that thread before returning.
- `finish` consumes the writer: if writing a part fails inside it, the parts not yet written are
  lost. A plugin that wants to retry calls `flush` (writes every open part, keeps the ones that
  failed, can be called again) until it succeeds, then `finish`.

The core's `finish` then merges every table folder of the run that holds parts, its own and the
plugin's, and lists the plugin and version (read from the parts' metadata) in `run.json`. A
plugin table that cannot be merged (a broken part) does not fail the core's stop: it is logged
(`[hotwash] ... table <name> not merged, left for recovery`) and left as parts.

When a plugin is late (parts written after the core's `finish` began):

- The core merges the parts it listed and removes only those; a part renamed in during the
  merge stays. It leaves the `.tmp` files in a plugin's table folder alone (the plugin may be
  writing them); in its own tables, and in recovery, it removes leftover `.tmp` files.
- Parts written after the merge land in `<run>/<plugin>.<kind>/` beside the merged file. The
  run then has parts again, so the next `start` of the core extension recovers it (`recover`):
  parts whose span starts at or after the merged file's span end are merged into it, sorted by
  `t` (a row may be older than the merged file's last row: a writer puts a row of a closed part
  into its current part); parts inside the span were already merged (a crash between the merged
  file's rename and the parts' removal) and are only removed. A plugin missing from `run.json`'s
  `plugins` is added then.
- So rows are not lost to the late merge, but the run is complete only after that next start,
  and a server that never starts another run keeps the parts. What can still be lost: a plugin
  whose own `finish` fails (above), or one that writes while the next start's recovery runs
  (finish before the next run starts).
- Tests in `crates/writer/tests/attach.rs`: `an_attached_plugin_writes_parts_the_core_merges`
  (the rule), `late_parts_of_an_attached_plugin_are_merged_by_recover`,
  `a_late_part_with_rows_before_the_merged_end_is_sorted_in`,
  `the_core_finish_leaves_a_plugins_tmp_alone`, `a_broken_plugin_table_does_not_fail_the_core_stop`;
  in `crates/writer/src/merge.rs`: `a_part_renamed_in_during_a_merge_is_kept_for_the_next`.

A crash of the server leaves both writers' parts; `recover` merges them all and writes the
`core.end` row `crash`.

## Viewer plugins

A viewer plugin is a Rust crate on `hotwash_plugin_api`, compiled into a viewer build. It says
which tables it reads, makes scenes of them, and may have a panel in the browser and tables it
works out on the server. The core tables are shown by a plugin like any other.

**Tables it reads** (`Plugin::reads`). Each `Read` names a table, the major version the plugin
knows and the lowest minor that has all its columns, whether the plugin works without it (`Must`,
`May`), and how much a scene gets: `Whole` for small tables, or `Window`: the rows of the scene's
time window and some before it. That lead is a fixed time for things that show for a while
(`Lead::Ms`), or `Lead::SampleGap` for samples, so that everyone still there has one. The page rounds
the lead of each table up to whole minutes, so a scene has at least the whole minute before its own of
everything that shows for a while; the trails of 40 seconds rely on that for the samples. A long lead
of one table does not load more of the others.

**On or off** (`activate`). A table has the version its plugin has in `run.json`. A viewer plugin is
on for a run that lists the plugin of every `Must` table in a version it knows. Otherwise it is off
and says why; the others go on. A `May` table whose plugin is not listed or in an unknown version is
not loaded. A table without rows has no file; the plugin gets it empty and stays on.

A `May` table that is read by the window also comes after the `Must` ones: once those are here, the
scene is made without it and shown, and made again when it has come. Give `May` to what is large and
can come a moment later, as the core plugin does with shots and hits. If the server refuses it, the
scenes stay without it, and the page says why. One that is read whole turns its plugin off then.

**What it can read.** Core tables and those of plugins in the same build. A plugin that must have a
table of another one is off. A column named `uid` holds a Steam ID (`docs/format.md`) and never leaves
the server: neither `scene` nor `derive` gets it, and it is taken out of a derived table. Do not put
one under another name, everyone could read it.

**Who is who** (`Men`). A man's name at a time, and the player in him: a player can take over an AI man
and leave him again. It is made of `core.unit` and `core.player`; a plugin that uses it lists
`Men::READS` among its tables. So every plugin calls a man the same.

**Scenes.** `Plugin::scene` makes one time window's rows into a `Scene`, which never changes and is
dropped with its window. `Scene::layers` is asked for every picture, so work belongs into
`scene`, not there. Places come from `view_core` (`Track::at`), which `plugin_api` passes on.

**Columns** are read by name and type: `numbers`, `flags`, `texts`, `lists`. A Json column is text; a
plugin may use `serde_json` for it.

**Layers** say what things are and where, never how they look. Places are east, north and height in
metres. A layer keeps its id from picture to picture. There are five kinds:

| Layer | An entry is | Drawn |
|---|---|---|
| `Areas` | a circle, or an outline with holes; its inside, its edge or both | on the ground, below roads |
| `Lines` | two points or more, solid or dashed, with an arrow at the end or not, a width in pixels | above buildings |
| `Points` | a place and a radius in metres, at least 2 pixels | with the lines |
| `Symbols` | a `Man`, `Dead`, `Vehicle`, `Group` or a plugin's own (`Own`) with a heading and a state (`Other`, `Unconscious`, `Dead`) | above lines, as large at every zoom |
| `Labels` | a text beside a place, shown as it is where there is room; with the `thing` whose name it is, it gets room before those of less important things | on top |

Within a kind, layers lie in the order given, and plugins in the order of the build. An entry has a
**strength** from 0 to 1, for example for a shot that fades. One that carries a `ThingId` (a man, a
vehicle or a group by the recorder's number, or `Cluster`: the men near a man) can be clicked. A layer
is refused if an entry has no size or a value that is not a number.

A symbol that stands for several men names them (`men`). When men are shown in other symbols than in
the picture before, the page lets the symbols slide apart or together for half a second; a label at the
place of a symbol goes with it. A symbol that is not picked itself but stands for somebody who is says
so (`is_picked`), and the page marks it too. `Lines::fading` is for lines that belong to such
symbols: when these go apart or together, the page fades the lines of before over to the new ones.

**What a click picks** (`Scene::picks`) is the thing itself, or what a plugin puts in its place: a
cluster is only for now, so the core plugin gives the men in it, who stay picked wherever they
go. An empty answer says that the plugin does not know it now; the page asks again.

**A plugin gives a tone, never a colour.** The page has more than one look of the map and picks a
colour for each: `Side` for what belongs to a side, `Plain`, `Muted`, `Good`, `Warning`, `Bad`,
`Shot`, `Scale` from 0 (bad) to 1 (good), and `Marker` for the colours a map marker has in the game.

**The moment** (`Now`) has the time shown, the metres of the map in a pixel, so that a crowd seen from
far can become one symbol, the things the person picked, which the page marks itself, and the plugin's
settings. No type of the renderer appears, and a plugin never calls it. If a layer is refused, `layers`
gives the error, and the page leaves the plugin out of that picture and says why.

**Options** (`Plugin::options`) are what a person can choose about a plugin: a key, a label, and a
`Switch` or a `Choice` with its values. The page draws them and keeps the choice in its link; a scene
reads it from `now.settings()`. A value in a link that the option does not have counts as the default.

**Own symbols** (`Plugin::symbols`). A name in the plugin's namespace (`ace.unconscious`), whether it
turns with the heading, and closed outlines and open lines with points to the right and to the front
from -1 to 1. It has no colour: it gets the tone of the thing. A symbol with a foreign name, a name
that is there twice, too few points or a point outside is left out, and the page says so.

**Changing another plugin's thing** (`Scene::changes`). A `Change` names a thing, and the page joins it
with what the layers draw for that thing:

- `symbol`: another symbol and the state it stands for. It replaces the thing's symbol if its state is
  equal or higher (`Other`, `Unconscious`, `Dead`), so a dead man stays a dead man. Of several changes
  the highest state wins, among equal ones the plugin listed first in the build.
- `signs`: small symbols beside it, each with a tone. Those of all plugins stand side by side in the
  build's order, three at most.
- `stress`: `Dim` for faint, `Strong` for larger; `Dim` wins.

A change cannot move or hide a thing, and does nothing for one that is not on the map.

**Facts** (`Scene::about`) are labels and texts about what a person picked (`Now::picked`). Every plugin
may know something about it, not only the one that draws it. It is asked once for all picked things, so
that it can tell of many in a few lines, or say nothing when more than one is picked.

**Card** (`Scene::brief`): the few labels and texts that tell who or what the thing under the mouse is,
picked or not. The answers of all plugins stand below each other on a small card, so say one or two
lines, and nothing about a thing you do not know. It is asked a few times a second while the card is open.

**Timeline** (`Plugin::marks`): moments of the whole run, each with a tone.

**Panel** (`Plugin::panel`, browser only): a view beside the map. Its `View` has the shown time, the
plugin's settings and the picked things to read, and two requests, `go` to another time and `pick`. The
page decides, so a panel never sets the time itself. A panel begins with its own heading, an `<h2>`.

**Browser and server.** One crate serves both, split by `#[cfg(target_arch = "wasm32")]`: `panel` is
built only for the browser, `derive` only for the server. A derived table is named
`<plugin>.<kind>`, is listed in `derived` and may not have the name of a recorded one.
`derive` reads the run through `RunRead`: `columns` gives a whole table, `gap` the run's longest sample
gap, the same that `scene` gets.

**Dependencies.** `hotwash_plugin_api` and `hotwash_format`; with a panel also `leptos`, for
`wasm32` only and in the version `plugin_api` pins, since its `view!` macro does not work through a re-export:

```toml
[dependencies]
hotwash_plugin_api = { git = "https://github.com/brainslush/hotwash" }

[target.'cfg(target_arch = "wasm32")'.dependencies]
leptos = { version = "=0.8.23", features = ["csr"] }
```

**Approved, not built yet:** shadings and lines a plugin adds to the map itself.

### A build of your own

The public viewer has the plugins of this repository. Another set is another program: a crate with
this `main.rs` and its own list, where a name may be there only once.

```rust
//! The public viewer: its list of plugins.

use hotwash_plugin_ace::Ace;
use hotwash_plugin_api::Plugin;
use hotwash_plugin_core::Core;

fn plugins() -> Vec<Box<dyn Plugin>> {
    vec![Box::new(Core), Box::new(Ace)]
}

fn main() -> Result<(), hotwash_view::RunError> {
    hotwash_view::run(plugins())
}
```

It is the server when it is built for your machine, and the page when it is built for the browser.
`Cargo.toml` needs `hotwash-view`, `hotwash_plugin_api` and the plugins, all from the same commit
of this repository. Beside it stand a copy of `crates/app/index.html`, with the name of your program
in `data-bin`, and for [Trunk](https://trunkrs.dev/) a `Trunk.toml` with `release = true`. The page
is built with `trunk build`, and its `dist` folder is what the server gets as `--page`
([viewer.md](viewer.md)).

### Example

Tested in `crates/plugin_api/tests/example_plugin.rs`.

```rust
/// Shows each ping for two seconds and gives the man who sent it a triangle as his symbol.
struct Pings;

const SHOWN_MS: u32 = 2000;
const SENDER: SymbolName = SymbolName::new("demo.sender");

impl Plugin for Pings {
    fn name(&self) -> &'static str {
        "demo"
    }

    fn reads(&self) -> &'static [Read] {
        &[
            Read {
                table: "demo.ping",
                major: 1,
                min_minor: 0,
                need: Need::Must,
                load: Load::Window(Lead::Ms(SHOWN_MS)),
            },
            Read {
                table: "demo.per_minute",
                major: 1,
                min_minor: 0,
                need: Need::May,
                load: Load::Whole,
            },
        ]
    }

    fn derived(&self) -> &'static [&'static str] {
        &["demo.per_minute"]
    }

    fn symbols(&self) -> &'static [SymbolShape] {
        &[SymbolShape {
            name: SENDER,
            turns: true,
            strokes: &[Stroke::Closed(&[[0.0, 0.9], [0.7, -0.7], [-0.7, -0.7]])],
        }]
    }

    fn scene(&self, tables: &Tables, _: SampleGap) -> Result<Box<dyn Scene>, TableError> {
        let mut pings = Vec::new();
        for batch in tables.table("demo.ping")?.batches() {
            let t = batch.numbers::<Int64Type>("t")?;
            let x = batch.numbers::<Float32Type>("x")?;
            let y = batch.numbers::<Float32Type>("y")?;
            let unit = batch.numbers::<UInt32Type>("unit")?;
            pings.extend((0..batch.rows()).map(|i| Ping {
                t: t.value(i),
                place: [x.value(i), y.value(i), 0.0],
                sender: ThingId::Man(unit.value(i)),
            }));
        }
        Ok(Box::new(PingScene { pings }))
    }

    #[cfg(target_arch = "wasm32")]
    fn panel(
        &self,
        _whole: &Tables,
        view: hotwash_plugin_api::View,
    ) -> Result<Option<leptos::prelude::AnyView>, TableError> {
        use leptos::prelude::*;
        let second = move || view.t().get().ms() / 1000;
        Ok(Some(view! { <p>"Second " {second}</p> }.into_any()))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn derive(
        &self,
        table: &str,
        run: &dyn hotwash_plugin_api::RunRead,
    ) -> Result<RecordBatch, hotwash_plugin_api::DeriveError> {
        use hotwash_plugin_api::DeriveError;
        let mut minutes: Vec<i64> = Vec::new();
        let mut pings = Tables::default();
        pings.insert("demo.ping".into(), run.columns("demo.ping", &["t"])?);
        for batch in pings.table("demo.ping")?.batches() {
            for t in batch.numbers::<Int64Type>("t")?.values() {
                let minute =
                    usize::try_from(t / 60_000).map_err(|e| DeriveError::failed(table, e))?;
                if minutes.len() <= minute {
                    minutes.resize(minute + 1, 0);
                }
                minutes[minute] += 1;
            }
        }
        let count: ArrayRef = Arc::new(Int64Array::from(minutes));
        RecordBatch::try_from_iter([("pings", count)]).map_err(|e| DeriveError::failed(table, e))
    }
}

struct Ping {
    t: i64,
    place: [f32; 3],
    sender: ThingId,
}

/// One window's pings.
struct PingScene {
    pings: Vec<Ping>,
}

impl PingScene {
    fn shown(&self, now: &Now<'_>) -> impl Iterator<Item = &Ping> {
        let t = now.t().ms();
        let shown = move |ping: &&Ping| (0..i64::from(SHOWN_MS)).contains(&(t - ping.t));
        self.pings.iter().filter(shown)
    }
}

impl Scene for PingScene {
    fn layers(&self, now: &Now<'_>) -> Result<Vec<Layer>, LayerError> {
        let points = self.shown(now).map(|ping| Point {
            place: ping.place,
            tone: Tone::Warning,
            radius_m: 5.0,
            strength: Share::FULL,
            thing: None,
        });
        let points = Points::new("pings", points.collect())?;
        Ok(vec![Layer::Points(points)])
    }

    fn changes(&self, now: &Now<'_>) -> Vec<Change> {
        let change = |ping: &Ping| Change {
            thing: ping.sender,
            symbol: Some((State::Other, SENDER)),
            signs: Vec::new(),
            stress: Stress::Normal,
        };
        self.shown(now).map(change).collect()
    }

    fn brief(&self, now: &Now<'_>, thing: ThingId) -> Vec<Fact> {
        let sent = self.shown(now).find(|ping| ping.sender == thing);
        let fact = |ping: &Ping| Fact {
            label: "Ping".to_owned(),
            text: format!("{} s ago", (now.t().ms() - ping.t) / 1000),
        };
        sent.map(fact).into_iter().collect()
    }
}
```
