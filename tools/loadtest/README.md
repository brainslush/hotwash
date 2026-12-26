# tools/loadtest: the return-path load test (throwaway)

Throwaway code for design section 6.4 (recorder milestone 1): which way shot records of
players and headless clients come back to the server. Only the results doc is kept:
`docs/results/2026-11-28-return-path-load-test.md`.

- `run.sh N` starts a dedicated server `hotwashlt` (UDP 3502) and N headless clients `hotwashlt_hc<i>`
  on the dev server, both `-mod=@CBA;@hotwash_lt`; it first waits until no other project server runs
  the load is below 1 and 8000 MB are available; the whole run sits in one systemd user scope
  (`MemoryMax=6G`, no swap; `MEM=`), its memory and each process's RSS go to `mem.txt`. Per path and rate: 5 min on, 2 min off (`ON=`, `OFF=` to change).
- `mission/loadtest.VR`: 8 `HeadlessClient_F` slots. Paths: `p1` AI local to the headless clients
  fire (`forceWeaponFire`, 5 shots a second per shooter: a faster call rate fires only every second call), the server's FiredMan handlers make a
  record each and push once a second; `p2` the client sends `str` of its batch once a second with
  `remoteExecCall` and the server hands it to `callExtension ["ingest", [_s]]`; `p2s`/`p2a` (section
  6.6) the client sends the array and the server does `str` + one argument, or passes the array
  (`callExtension ["ingest", [_batch]]`, the engine writes the text); `p3` the client's extension
  sends the batch over UDP to port 3290.
- `ext/` (crate `hotwash_lt`, excluded from the workspace): build with
  `cargo build --release --manifest-path tools/loadtest/ext/Cargo.toml`; run.sh deploys it as
  `@hotwash_lt/hotwash_lt_x64.so`.
- `summary.py <file> [--md]`: the table from the `[hotwashlt]` lines (`docs/data/loadtest/<tag>.txt`).
