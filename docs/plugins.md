# Plugins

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
  column, anything else is a major. Every part's metadata holds the plugin and its version; at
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
its own men (`docs/format.md`, "Client message"). Built on the capture probe (`docs/results/2026-11-26-capture-probe.md`). Plugin
version 1.0. Tables (each with the core's `t`, `src`, `arrived`):

| table | columns | from |
|---|---|---|
| `ace.settings` | `name` Str, `value` Json (nullable) | at the start: every `ace_medical*` CBA setting but `ace_medical_gui_*` (a checkbox as JSON `true` / `false`, a number as a number, text as a JSON string); then the rows `ace_mode` (`"basic"`, `"advanced"` or `"custom"`), `ace_version`, `ace_system` (`"ace"`) |
| `ace.wound` | `unit` U32, `part` Str, `type` Str, `severity` Str, `shooter` U32 (nullable), `ammo` Str (nullable) | the rise of a body part's wounds of one class in `ace_medical_openWounds` (shared at once): one row per wound; `type` ACE's wound class (`Avulsion`, `VelocityWound`, ...), `severity` `minor`, `medium` or `large`; `part` `head`, `body`, `leftarm`, `rightarm`, `leftleg`, `rightleg`. Read every 0.5 s, and the frame after the server's own `ace_medical_woundReceived`. A reopened bandaged wound (its amount back from `ace_medical_bandagedWounds`) is no new wound |
| `ace.uncon` | `unit` U32, `on` Bool | `ace_unconscious` (global) |
| `ace.death` | `unit` U32, `instigator` U32 (nullable), `cause` Str | `ace_killed` (global): ACE's cause (`FatalInjury:Death`, `#scripted`, ...); the instigator for the server's own man `ace_medical_lastInstigator`, else the event's (the owner's), null when nobody |

- **Shooter and ammo** of a wound come from `ace_medical_woundReceived` (within 2 s of the wound),
  which only the owner of the man gets. So they are there for the server's own men and for the men
  of a client with the mod, which then writes the rows (`src` its machine); for the men of a client
  without the mod they are null. Both machines keep up with every man's wounds, so a man who
  changes machine is not written twice.
- **`ace_mode`** compares the ten settings the two presets differ in
  (`tools/probes/capture_probe_presets/`): all as ACE's wiki "Basic" preset → `basic`, all as
  ACE's defaults → `advanced` (the defaults of ACE 3.21.3, read by the capture probe; an ACE that
  changes one makes an unchanged server `custom`), else `custom`. It is an `ace.settings` row, not a `run.json` tag:
  the run record is written before `hotwash_started`, and the contract has no way to add a tag.
- **Kills:** the plugin sets `hotwash_fnc_killerHook`: for the server's own man killed by ACE (cause
  not `#scripted`) `core.kill` takes ACE's last damage source and instigator, as ACE's own
  Killed handler does; a remote man keeps `EntityKilled`'s, which with ACE already names the
  shooter (ACE kills through `setHitPointDamage` with them).
- **Not recorded:** a man's wounds from before the run; the wounds of a corpse (from 0.25 s
  after his `ace.death`); treatments, vitals (milestone 2).
- **Cost:** the poll's time is in `hotwash_ace_cost` (`[polls, s, longest s]`) and added to the
  core's handler time, so `core.server.rec_ms` counts it; a man whose wounds did not change costs
  a compare (`isEqualTo` on hash maps compares their content). `rec_check.sh 144 acecost`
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
