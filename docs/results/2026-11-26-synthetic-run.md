# Check 1: the synthetic 3-hour run (design 7.3)

`hotwash-synth` (tools/synth) feeds `RunWriter` 3 h of mission time as fast as it can: 150 units (40
players), 10 min fight then 20 min quiet, repeating. Per man 28 position samples a minute in a
fight, 13 quiet; 2 shots a second per man in a fight; 10 % of shots hit; a kill per 5 hits; one
marker a minute; `core.server` every 5 s; `core.env` every minute; an `ace.wound` row per hit.
`tick` runs at the simulated clock every simulated second; about 1 % of rows arrive 2-15 s late
(`arrived` set). About 1.81 M rows (486 k `core.s`, 1.08 M `core.shot`, 108 k `ace.wound`).
The merged `core.s`, `core.shot` and `ace.wound` were read back: row counts as pushed, `t`
non-decreasing.

Command: `target/release/hotwash-synth --hours 3 --units 150 --out /tmp/synth --seed N`. Machine: 6
cores, Linux; an Arma server + client probe by another agent ran at about 40 % of one core
throughout (load average at start of each run 0.88-0.97, below the rule's 1.0). `/usr/bin/time` is
not installed; peak RSS is the process's own `VmHWM`, read before and after `finish`.

## Results (3 runs, seeds 1-3)

| | run 1 | run 2 | run 3 | target |
|---|---|---|---|---|
| load (1 min) before | 0.88 | 0.97 | 0.97 | |
| output, MB per hour | 14.5 | 14.5 | 14.5 | |
| part closes (n=180): p50 | 1.5 ms | 1.6 ms | 1.5 ms | |
| p95 | 12.8 ms | 11.2 ms | 12.9 ms | < 200 ms |
| max | 13.4 ms | 13.4 ms | 13.6 ms | |
| VmHWM before `finish` (the run) | 18.6 MB | 20.7 MB | 18.7 MB | < 50 MB |
| VmHWM after `finish` (the merge) | 43.1 MB | 44.6 MB | 42.7 MB | < 50 MB |
| merge (`finish`) | 1.18 s | 1.17 s | 1.17 s | |
| generate + write, 3 h (excl. merge) | 1.3 s | 1.2 s | 1.3 s | |

The part write time is the time of the `tick` that closes a part (all tables' parts of that
minute, 22 tables), 180 of them. Targets met; the numbers are close to a part-write cost of one
fight minute (about 18 000 shots), the p95 is the fight minutes.

## What the first run found, and the fix

Before any change to `hotwash_writer` the same run gave 12.8 MB per hour, part write p95 11.8 ms, but
**VmHWM 287 MB after `finish`** (19.7 MB before): the merge missed the 50 MB target, worse than
the 70 MB the Task 5 review predicted. Causes, found by printing `VmHWM` after each table:

1. The merge opened every part of a table at once (180 readers; even a table of 180 one-row
   parts such as `core.marker` raised the peak by about 25 MB, `core.s` by about 150 MB).
2. The merged file was one row group of up to 1 M rows, buffered whole in the Parquet writer.

Fixes, small, in `crates/writer` (12 writer tests still pass):

- `merge.rs`: a part is opened only when the merge reaches its smallest `t` (from the row-group
  statistics) and closed when exhausted, so only parts that overlap in time are open (a part
  overlaps its neighbour only through late rows). Ties still go to the lower part number, so the
  output is the same as before. Read batches are 512 rows (`READ_CHUNK`), written 8192.
  Peak 264 MB -> 80 MB.
- `part.rs`: at most 131 072 rows per row group (`ROW_GROUP`). Peak 80 MB -> 43 MB. Cost: the
  output grew from 12.8 to 14.5 MB per hour (about 13 %, more row groups, less dictionary and
  compression sharing).

Merge time stayed about 1.2 s on a quiet machine (3 to 4 s when the machine was loaded; those
runs are not in the table).

## Notes

- The simulated clock is not real time: the writer thread would have ~1.5 ms on average per
  second of mission time, far below a real budget; the numbers that matter are the part close
  and the memory.
- Memory during the run (about 19 MB) is the open parts plus the late window; the merge peak
  (about 43 MB) is the one to watch, it has 6 MB headroom under the 50 MB target. A real run has
  more strings (names, markers, ACE tables) than this generator.
- The generator's fight model is crude (random walks, victims at random); it exercises volume,
  not content, so size per hour is indicative only (real positions compress differently).
