# store

Finished runs and map packs on disk: `Runs` (a folder of them), `Run` (what is known, `read` for rows), `RunId` and `TableName` (names that are safe as file names).

- A finished run: nobody holds its `run.lock`, `run.json` has all it needs, `core.end` is there and no core table has parts left. Everything else is no run and is only logged.
- `Maps` (a folder of map packs) and `Map`: found by terrain and version (`<terrain>/<version>/index.json`), read only. A part the pack lacks is no error: no shapes, no heights. The files are read with `arma_terrain_pack`, whose types the crate passes on.
- Every read of a Parquet file goes through `guarded`: the library panics on some damaged files. So a program that uses this crate must not be built with `panic = "abort"`.
- Belongs here: files and folders. No HTTP, no viewer plugins, and no rule about who may see what: the server decides that (`uid` columns, plugins not in the build).
- Not designed yet: uploads of runs and map packs (#13). An upload of a run has to put a run into the folder complete, by a rename.
