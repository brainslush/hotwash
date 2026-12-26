# The return-path load test (design 6.4, 6.6)

What bringing shot records of headless clients (standing in for players) back to the server
costs the server, through the three paths of design 6.4, at 5, 50 and 500 records a second per
client. Code: `tools/loadtest/` (throwaway). Raw lines: `docs/data/loadtest/<tag>.txt`, load
and memory samples `<tag>.load.txt`, `<tag>.mem.txt`.

## Set-up

- Linux dev server (6 cores, since 2026-11-27 12 GB RAM, 512 MB swap), dedicated server
  `hotwashlt` plus N headless clients on the same machine over loopback, `-mod=@CBA;@hotwash_lt`, VR map.
  Each run inside one systemd user scope (`MemoryMax=6G`, `MemorySwapMax=0`).
- Per path and rate: 5 min on, then 2 min off (the off window is the baseline: same units, no
  records). 15 windows per run, about 1 h 50 min.
- **p1** (server only): AI local to the headless clients fire at the ground
  (`forceWeaponFire`, 5 shots a second per shooter, so 1, 10 or 100 shooters per client); the
  server's own `FiredMan` handler on each of them makes a record
  `[serverTime, src, seq, w, name, weapon, ammo, getPosASL]` and once a second the server pushes
  `str` of the batch with one `callExtension`.
- **p2**: each client makes the same records synthetically, once a second `str` of its batch,
  `remoteExecCall ["lt_fnc_ingest", 2]`; the server hands the string unparsed to
  `"hotwash_lt" callExtension ["ingest", [_s]]` (the extension only queues it; a worker parses).
- **p2s / p2a** (for 6.6): the client sends the array instead; the server does `str` and one
  argument (p2s), or passes the array itself (`callExtension ["ingest", [_batch]]`, p2a).
- **p3**: the client's copy of the test extension sends the batch string over UDP (datagrams of at
  most 16 KB, cut at record boundaries, a sender thread) to a receiver thread in the server's copy
  (port 3290). The server runs no SQF for it.
- Measured per window: server frames (`diag_frameNo`) and worst frame (`diag_deltaTime` max);
  server SQF time in the handlers, the ingest functions and p1's push (`diag_tickTime` sums);
  the server main thread's CPU from `/proc` (`main %`, of one core; includes the engine's own work
  such as network messages and bullets); records received against sent; delay = arrival
  (extension wall clock mapped to `serverTime`) minus the record's `serverTime`, batching
  included; records out of order per source and globally; late = over 10 s. Client: time per push
  (`str` + send), and for p3 the sender thread's time per batch.
- `diag_tickTime` is float32, so single calls are quantised (about 0.1-1 ms late in a run); the
  sums over thousands of calls are unbiased but noisy. The **bench** (start of each run, before the
  clients join, 200 calls unscheduled per variant) gives the per-call costs precisely.

## Runs

| tag | N | start | load (1 min) at start | available | scope peak | OOM | notes |
|---|---|---|---|---|---|---|---|
| mem2 | 2 | 2026-11-28 01:15 | < 1 | > 8000 MB | 3089 MB | 0 | memory smoke, p1/p2/p3 at 500, 60 s windows (not in the tables) |
| hc3 | 3 | 2026-11-28 01:21 | 0.19 | 11599 MB | 4309 MB | 0 | the sweep |
| hc1 | 1 | 2026-11-28 03:11 | 0.34 | 11577 MB | 1990 MB | 0 | the scaling run |
| hc4 | 4 | 2026-11-26 15:01 | 0.65 | (15 GB host, no cap) | - | - | before the host change; supplementary |

Memory per process (VmHWM): server about 1.05-1.08 GB, each headless client about 1.06-1.12 GB
(with 100 AI), so server + N clients is about 1 GB + N x 1.1 GB; N = 3 is the largest under 5 GB
(N = 4 would be about 5.3 GB). The host freeze of 2026-11-26 came during the 8-client run
(started 17:06, after hc4 finished at 16:54), with builds of other agents at the same time; that
run left no data.

Load during the runs (once a minute): above 1 only in the p1 windows at 50 and 500 a second
(our own clients' AI: up to 10.5 with 300 shooters at N = 3, 2.5 at N = 1), and single samples of
1.1-2.0 elsewhere (hc3 02:12, 02:56, 03:08; hc1 04:22, 04:53) whose windows show nothing unusual.
The p1-at-500 rows of N = 3 and N = 4 are machine-bound: 300 or 400 AI firing on 6 cores shared by
the server and the clients (clients down to 4-7 fps, so they fired 50-75 % of the shots they
tried, and the server dropped to 7-19 fps). They say "this host cannot run that many shooters",
not what the recorder costs.

## Results, N = 3

| path | rate/HC | HCs | achieved/HC | sent | seen | recv % | fps on/off | worst ms on/off | SQF ms/s | SQF % | us/call | main % on/off | delay p50/p95/max s | ooo src/glob, late | client ms avg/max | HC fps min |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| p1 | 5 | 3 | 4.9 | 4373 | 4373 | 100.00 | 49.6/49.6 | 23/22 | 0.35 | 0.035 | h 19, push 77 | 2.3/1.8 | 0.49/0.95/1.06 | 0/0, 0 | - | 49 |
| p1 | 50 | 3 | 49.5 | 44580 | 44568 | 100.00 | 49.5/49.6 | 25/22 | 2.90 | 0.290 | h 17, push 300 | 5.8/3.0 | 0.50/0.95/1.00 | 0/0, 0 | - | 49 |
| p1 | 500 | 3 | 368.8 | 332669 | 332214 | 100.00 | 19.3/48.7 | 163/100 | 25.93 | 2.593 | h 20, push 4318 | 76.7/36.2 | 0.54/1.02/1.18 | 0/0, 0 | - | 7 |
| p2 | 5 | 3 | 5.0 | 4497 | - | 100.00 | 49.5/49.5 | 22/23 | 0.04 | 0.004 | 12 | 1.8/1.7 | 0.47/0.88/0.97 | 0/2576, 0 | 0.03/1.1 | 49 |
| p2 | 50 | 3 | 50.0 | 44997 | - | 100.00 | 49.5/49.5 | 22/21 | 0.05 | 0.005 | 16 | 1.8/1.7 | 0.56/1.01/1.08 | 0/29630, 0 | 0.12/1.2 | 49 |
| p2 | 500 | 3 | 500.0 | 449992 | - | 100.00 | 49.5/49.5 | 22/22 | 0.20 | 0.020 | 66 | 1.9/1.7 | 1.14/1.59/1.94 | 0/297588, 0 | 0.87/1.2 | 49 |
| p2s | 5 | 3 | 5.0 | 4498 | - | 100.00 | 49.5/49.5 | 21/21 | 0.07 | 0.007 | 22 | 1.8/1.7 | 0.46/0.87/0.89 | 0/2553, 0 | 0.04/1.2 | 49 |
| p2s | 50 | 3 | 50.0 | 44996 | - | 100.00 | 49.5/49.5 | 22/22 | 0.30 | 0.030 | 102 | 1.8/1.7 | 0.56/1.01/1.08 | 0/29600, 0 | 0.07/1.2 | 49 |
| p2s | 500 | 3 | 500.0 | 449984 | - | 100.00 | 49.5/49.5 | 26/25 | 2.66 | 0.266 | 890 | 2.4/1.8 | 1.14/1.59/1.96 | 0/297187, 0 | 0.37/1.2 | 49 |
| p2a | 5 | 3 | 5.0 | 4497 | - | 100.00 | 49.5/49.5 | 21/21 | 0.03 | 0.003 | 10 | 1.8/1.8 | 0.47/0.88/0.89 | 0/2592, 0 | 0.03/1.5 | 49 |
| p2a | 50 | 3 | 50.0 | 44994 | - | 100.00 | 49.5/49.5 | 22/21 | 0.28 | 0.028 | 94 | 1.8/1.8 | 0.56/1.01/1.08 | 0/29656, 0 | 0.06/1.5 | 49 |
| p2a | 500 | 3 | 500.0 | 449991 | - | 100.00 | 49.5/49.5 | 26/23 | 2.48 | 0.248 | 830 | 2.3/1.8 | 1.14/1.59/1.96 | 0/296783, 0 | 0.33/1.5 | 49 |
| p3 | 5 | 3 | 5.0 | 4497 | - | 100.00 | 49.5/49.5 | 22/21 | 0.00 | 0.000 | 0 | 1.8/1.8 | 0.39/0.80/0.81 | 0/2485, 0 | 0.05/1.5 (thread 44 us) | 49 |
| p3 | 50 | 3 | 50.0 | 44998 | - | 100.00 | 49.5/49.5 | 21/21 | 0.00 | 0.000 | 0 | 1.8/1.8 | 0.49/0.94/1.00 | 0/29516, 0 | 0.14/1.5 (thread 71 us) | 49 |
| p3 | 500 | 3 | 499.9 | 449958 | - | 100.00 | 49.5/49.5 | 22/21 | 0.00 | 0.000 | 0 | 1.8/1.8 | 0.49/0.94/1.00 | 0/295336, 0 | 0.99/1.9 (thread 196 us) | 49 |

## Results, N = 1

| path | rate/HC | HCs | achieved/HC | sent | seen | recv % | fps on/off | worst ms on/off | SQF ms/s | SQF % | us/call | main % on/off | delay p50/p95/max s | ooo src/glob, late | client ms avg/max | HC fps min |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| p1 | 5 | 1 | 5.0 | 1499 | 1499 | 100.00 | 49.2/49.2 | 22/22 | 0.15 | 0.015 | h 23, push 41 | 2.2/2.0 | 0.49/0.96/1.00 | 0/0, 0 | - | 49 |
| p1 | 50 | 1 | 50.0 | 14999 | 14995 | 100.00 | 49.3/49.2 | 23/24 | 1.37 | 0.137 | h 23, push 199 | 3.8/2.5 | 0.49/0.95/1.00 | 0/0, 0 | - | 49 |
| p1 | 500 | 1 | 492.2 | 147656 | 147616 | 100.00 | 49.4/49.3 | 28/23 | 5.11 | 0.511 | h 8, push 993 | 19.6/6.1 | 0.50/0.95/1.00 | 0/0, 0 | - | 49 |
| p2 | 5 | 1 | 5.0 | 1499 | - | 100.00 | 49.2/49.2 | 22/22 | 0.01 | 0.001 | 13 | 2.0/2.0 | 0.46/0.87/0.90 | 0/0, 0 | 0.07/1.1 | 49 |
| p2 | 50 | 1 | 50.0 | 14999 | - | 100.00 | 49.2/49.2 | 23/21 | 0.02 | 0.002 | 20 | 2.0/2.0 | 0.55/1.00/1.07 | 0/0, 0 | 0.10/1.1 | 49 |
| p2 | 500 | 1 | 500.0 | 149998 | - | 100.00 | 49.2/49.2 | 22/22 | 0.06 | 0.006 | 59 | 2.0/2.0 | 1.14/1.59/1.95 | 0/0, 0 | 0.81/1.2 | 49 |
| p2s | 5 | 1 | 5.0 | 1499 | - | 100.00 | 49.2/49.2 | 22/21 | 0.04 | 0.004 | 42 | 2.0/2.0 | 0.47/0.87/0.89 | 0/0, 0 | 0.02/1.0 | 49 |
| p2s | 50 | 1 | 50.0 | 14999 | - | 100.00 | 49.2/49.2 | 22/21 | 0.09 | 0.009 | 89 | 2.0/2.0 | 0.54/0.99/1.06 | 0/0, 0 | 0.05/1.0 | 49 |
| p2s | 500 | 1 | 500.0 | 149998 | - | 100.00 | 49.2/49.2 | 24/23 | 0.84 | 0.084 | 839 | 2.2/2.0 | 1.14/1.59/1.94 | 0/0, 0 | 0.39/1.2 | 49 |
| p2a | 5 | 1 | 5.0 | 1499 | - | 100.00 | 49.2/49.2 | 22/22 | 0.02 | 0.002 | 23 | 2.0/2.0 | 0.47/0.88/0.90 | 0/0, 0 | 0.04/1.5 | 49 |
| p2a | 50 | 1 | 50.0 | 15000 | - | 100.00 | 49.2/49.2 | 22/21 | 0.07 | 0.007 | 75 | 2.0/2.0 | 0.56/1.01/1.08 | 0/0, 0 | 0.07/1.5 | 49 |
| p2a | 500 | 1 | 500.0 | 149995 | - | 100.00 | 49.2/49.2 | 23/22 | 0.79 | 0.079 | 789 | 2.2/2.0 | 1.16/1.60/1.95 | 0/0, 0 | 0.35/1.5 | 49 |
| p3 | 5 | 1 | 5.0 | 1499 | - | 100.00 | 49.2/49.2 | 22/22 | 0.00 | 0.000 | 0 | 2.0/2.0 | 0.40/0.80/0.81 | 0/0, 0 | 0.06/1.5 (thread 57 us) | 49 |
| p3 | 50 | 1 | 50.0 | 14999 | - | 100.00 | 49.2/49.1 | 22/21 | 0.00 | 0.000 | 0 | 2.0/2.0 | 0.48/0.93/0.99 | 0/0, 0 | 0.14/1.5 (thread 83 us) | 49 |
| p3 | 500 | 1 | 500.0 | 149994 | - | 100.00 | 49.2/49.2 | 22/23 | 0.00 | 0.000 | 0 | 2.0/2.0 | 0.48/0.93/0.99 | 0/0, 0 | 0.94/1.5 (thread 200 us) | 49 |

## Bench: per-call cost on the server (all runs alike; hc3)

| records in the batch (bytes) | `str` of the batch | p2: ready string, `[_s]` | p2s: `[str _b]` | p2a: `[_b]` |
|---|---|---|---|---|
| 5 (436) | 10 us | 5 us | 10 us | 15 us |
| 50 (4391) | 70 us | 10 us | 85 us | 80 us |
| 500 (44391) | 695 us | 95-115 us | 775-780 us | 740-745 us |

The `FiredMan` body (one record into the buffer): 6.2-6.3 us per call (20000 calls), without the
engine's dispatch of the event, and on `objNull` (so `getVariable` and `getPosASL` are cheaper than
on a real unit): a lower bound.

## Per client, and 40 players (extrapolation)

Server SQF per client per second (N = 1 as measured; N = 3 and N = 4 divided by 3 and 4; N = 4 is
the supplementary run on the uncapped host and gives the high end for p2):

| records/s per client | p1 | p2 | p2s | p2a | p3 |
|---|---|---|---|---|---|
| 5 | 0.11-0.15 ms | 0.008-0.013 ms | 0.023-0.04 ms | 0.010-0.023 ms | 0 |
| 50 | 0.68-1.37 ms | 0.017-0.03 ms | 0.09-0.13 ms | 0.07-0.11 ms | 0 |
| 500 | 5.1 ms (N = 1) | 0.06-0.115 ms | 0.84-0.94 ms | 0.79-0.89 ms | 0 |

Per record in SQF: p1 about 10-27 us a shot in the runs (handler plus its share of the push; the
bench's lower bound is about 7.7 us: 6.3 us body plus about 1.4 us of `str`), so its cost is
uncertain by about 3x; p2 about 10 us a call plus about 0.1 us a record; p2s/p2a about 1.6-1.8 us
a record (turning the array into text on the server).

**Engine work outside the SQF sums.** The 0.5 % target of design 7.3 counts the recorder's SQF
only, and both paths make the engine do work that SQF timing does not see. The server main
thread's CPU, on window minus off window, in points of one core (noise about +-0.03 per window):

| | 5 / 50 / 500 records/s per client, N = 1 | N = 3 | N = 4 (supplementary) |
|---|---|---|---|
| p1 | +0.19 / +1.30 / +13.5 | +0.41 / +2.78 / +40.5 | +0.45 / +3.61 / +25.1 |
| p2 | -0.02 / +0.005 / +0.04 | +0.01 / +0.03 / +0.18 | +0.02 / +0.06 / +0.26 |
| p2s | +0.02 / +0.02 / +0.14 | +0.02 / +0.07 / +0.60 | +0.03 / +0.12 / +0.83 |
| p2a | +0.03 / +0.00 / +0.18 | +0.02 / +0.07 / +0.57 | +0.03 / +0.09 / +0.79 |
| p3 | 0 / 0 / -0.02 | -0.01 / -0.01 / -0.02 | +0.01 / 0 / 0 |

For p2 the rise is the engine receiving the `remoteExecCall` messages: about 0.005-0.014 points
per client at 50 a second and 0.04-0.065 at 500, so it is several times the p2 SQF sum (0.02 %
SQF against +0.18 points at N = 3 x 500). For p1 the rise (about 260 us a shot at N = 1) is, by
inference (not measured), mostly the real bullets of remote units, which the server handles whether
or not anything records them;
the engine's dispatch of `FiredMan` is in there too, but there was no control run (shooters
without handlers), so it cannot be separated. p1's SQF figures are therefore a lower bound of
what path 1 costs, and p2's SQF figures leave out the larger part of what path 2 costs.

**Extrapolation to 40 players (not measured; linear in clients and records):**

| | 40 x 5 records/s (200/s) | 40 x 50 records/s (2000/s) |
|---|---|---|
| p1, SQF (7.7-27 us a shot, 15 us central) | 1.5-5.4 ms/s = 0.15-0.54 % (0.3 %) | 15-54 ms/s = 1.5-5.4 % (3 %) |
| p2, SQF | about 0.3-0.5 ms/s = 0.03-0.05 % | about 0.7-1.2 ms/s = 0.07-0.12 % |
| p2, engine (main thread) | within the noise (extrapolated: under about 0.2 points) | about 0.2-0.55 points |
| p2s / p2a, SQF | about 1-1.6 ms/s = 0.1-0.16 % | about 3-5 ms/s = 0.3-0.5 % |
| p3 | 0 | 0 |

Assumed: 40 remote clients' messages cost the engine what 3-4 did, per message; the game network
carries 40 messages a second of up to a few KB. Neither is measured here (loopback, at most 4
clients). 40 x 50 a second means every player firing like a machine gun without a pause for the
whole fight; it is an upper bound, not a fight.

## What it means against the 0.5 % target (design 7.3)

- **Received:** 100.00 % on every path and rate (loopback). On p1 the server's `FiredMan`
  saw every shot the clients' `Fired` counted, so on this set-up the server sees remote shots of
  headless-client AI (player units were not tested); impacts were not checked (design 6.4: not the
  question).
- **Cost:** p1 grows with every shot: 0.14 % at one client firing 50 a second, 0.29 % at three, 0.51 %
  at one client firing 500 a second. p2 stays at 0.001-0.05 % SQF per run here (0.05 % = 4 clients
  x 500 a second), plus up to +0.26 points of engine work on the main thread. p3 costs the server
  nothing measurable, in SQF or on the main thread. p2 against p1 in SQF: about 9x cheaper at 5 a
  second per client (N = 3: 0.04 against 0.35 ms/s), about 58x at 50, about 85x at 500 (N = 1; the N = 3 p1 row at 500 is machine-bound); in the 40-player
  table about 6x at 200 shots a second and about 37x at 2000. These ratios are SQF only. Both paths
  also make the engine work, and neither engine share is pinned down at realistic rates: p2's
  message handling is within the noise at 5 a second per client (extrapolated below), and p1's
  `FiredMan` dispatch is not measured at all (it hides inside the about 260 us a shot of main-thread
  work that comes mostly, by inference, from the bullets; there was no control run). If 10 % of
  that were dispatch, p1 at 150 shots a second would carry about 0.4 points of a core unseen. So no
  total-cost ratio between the paths is given here.
- **Frames:** in the N = 1 and N = 3 runs no path changed the server's frame rate or worst frame
  at 5 or 50 a second (49-50 fps, worst 22-25 ms against 21-24 ms off). In the supplementary N = 4
  run (uncapped host) p1 at 50 a second had one worse frame (31 ms against 22 ms off). At 500 a
  second only p1 changed frames (the shots themselves).
- **Delay:** p50 0.4-0.56 s, p95 below 1.01 s, max below 1.1 s at 5 and 50 a second on every path
  (mostly the one-second batching). At 500 a second p2/p2s/p2a rise to p50 1.14 s, max 1.96 s (the
  game's network with 44 KB messages); p3 stays at max 1.0 s. Nothing came later than 10 s (the
  part's grace), so the 10 s rule of 6.4 holds with a wide margin.
- **Order:** no record out of order within a source on any path. Across sources most records
  arrive out of order (batches interleave), as 6.4 expects; the merge sorts.
- **Client:** p2 0.03-0.12 ms a push at 5-50 a second, 0.8-0.9 ms at 500 (the client's `str`);
  p3 the same `str` plus a 40-200 us sender thread.

## Would path 1 alone meet 0.5 %?

At 7.7-27 us a shot (15 us central), 0.5 % of the server's time (5 ms a second) holds about
185-650 shots a second in total (about 330 central), if shots may use the whole budget. The
recorder also records movement and the rest within the same 0.5 %; if shots get half of it, path 1
holds about 90-325 shots a second (about 170 central).

The rate expected in a 40-player fight (an estimate, not measured): 40 players plus about 100 AI.
The synthetic run (2026-11-26) assumed 2 shots a second per man in a fight, 300 a second for 150
men, as a design upper case. Real fire comes in bursts with pauses, and not everyone is engaged
at once, so about 1 shot a second per engaged man, averaged over a minute of a heavy fight, is a
fair guess: about 50-150 shots a second, with peaks of a few seconds at 300 or more.

At 150 shots a second path 1 costs 1.2-4 ms/s = 0.12-0.4 % SQF (about 0.23 % central), plus the
engine's dispatch of `FiredMan`, which is not measured; path 2 at the same rate costs about 0.04 % SQF,
plus engine work for 41 clients' messages a second that is within this test's noise (an
extrapolation: under about 0.2 points of a core). So **path 1 alone meets the 0.5 % SQF target at the
expected rate** (SQF only; its engine share is unknown), with room only if the rest of the recorder
stays small; it would exceed half the budget above about 170 shots a second (central)
and the whole budget above about 330, which a long heavy fight's peaks could reach.

## What path 2 needs (against the user's default)

- **Code on every client.** Path 2 is exactly what the user's default rules out (no code sent to
  clients unless it is chosen). With a server-only mod the code has to be sent: the server
  `publicVariable`s the capture function and runs it on every machine with
  `remoteExec [..., -2, true]` (JIP queued, as OCAP2 does), so every client then runs the
  recorder's `Fired` handler and the once-a-second push.
- **Remote execution allowed.** The server's ingest function must be callable from clients
  (`CfgRemoteExec`: allowed for target 2 in the mission or the recorder's addon; a mission with a
  whitelist must list it), and sending the code needs the client-side function (or `call`) allowed
  too.
- **Trust.** Records built on a client can be forged by that client (any shooter, time or
  position). For an internal group that may be acceptable; the server should at least check
  `remoteExecutedOwner` against the record's source and drop records for units not local to that
  client.

## Path 3 notes

Only the server listens (UDP 3290); the clients send out, so no port is opened on the players'
side (a firewall in front of the server must let 3290 in). UDP loss was not tested (loopback lost
nothing); the test client does not resend, so a lost datagram silently loses up to 16 KB of records.
A real path 3 needs a sequence-gap check and a resend, or TCP/HTTP. Every player must load the
mod; anyone without it leaves a gap.

## Section 6.6: `str` against the array form

On the server, passing the array (`callExtension ["ingest", [_batch]]`, the engine writes the
text) is 4-7 % cheaper than `str` plus one argument (745 against 780 us for 500 records in the bench;
830 against 890 us in the N = 3 run; 789 against 839 us at N = 1). Handing over a string that is
already made costs 95-115 us for the same 44 KB, so the expensive part is turning SQF arrays into
text, wherever it happens; the array form only moves it into the engine and saves a little.

## Recommendation (the pick is the user's)

**Path 1** (the server's own handlers, no client code) for milestone 1. At the fight rate expected
for 40 players (about 50-150 shots a second) it costs about 0.05-0.4 % of the server's time in SQF
(about 0.23 % central at 150). That is inside the 0.5 % target, which counts SQF only; path 1's
engine share (the dispatch of `FiredMan`) is not measured. It honours the user's default of no code
on clients. Path 2 would cost less SQF (about 0.04 % at the same rate) and keeps its edge at high
fire rates (6x at 200 shots a second, 37x at 2000, in SQF), but adds engine work for the messages
(extrapolated: under about 0.2 points of a core at the expected rate, about 0.2-0.55 points at
40 x 50 a second), code on every client, remote-execution permissions and forgeable records. The
SQF difference at the expected rate is about 0.1-0.35 % of the server's time; the engine
difference is not known, since neither path's engine share is measured there. Path 3 is cheapest for the server but needs a mod on every
player, and a resend to be safe.

What would change the answer to path 2: the real session (design 7.3 check 3) measuring shot
capture above about 0.25 % of the server's time, or the whole recorder above 0.5 % with shots a
large part of it; fights sustaining more than about 170 shots a second; a p1 control run (the same
shooters without the recorder's handlers) showing a handler dispatch cost above about 20 us a shot
on the main thread (at 150 shots a second that is about 0.3 points of a core on the main thread; path 1's SQF
there is about 0.23 % of the server's time, a separate figure); or path 1 missing shots of remote player units (only headless-client AI were tested here). Keep path 2's code ready to switch.
For the server's own pushes (6.6), use the array form, and keep the per-record text work off the
server where possible.
