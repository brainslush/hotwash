# store

Finished runs and map packs on disk: `Runs` (a folder of them), `Run` (what is known, `read` for rows), `RunId` and `TableName` (names that are safe as file names).

- A finished run: nobody holds its `run.lock`, `run.json` has all it needs, `core.end` is there and no core table has parts left. Everything else is no run and is only logged.
- `Maps` (a folder of map packs) and `Map`: found by terrain and version (`<terrain>/<version>/index.json`), read only. A part the pack lacks is no error: no shapes, no heights. The files are read with `arma_terrain_pack`, whose types the crate passes on.
- Every read of a Parquet file goes through `guarded`: the library panics on some damaged files. So a program that uses this crate must not be built with `panic = "abort"`.
- Belongs here: files and folders. No HTTP, no viewer plugins, and no rule about who may see what: the server decides that (`uid` columns, plugins not in the build).
- `Inbox` takes uploads in pieces (`docs/api.md`, Uploads). An open one lies in a folder `.upload-...` beside the finished ones and gets its name in one step, so nobody sees half of it. The list it began with stays in it as `.uploaded`: that is the mark of what came by upload, and nothing without it is ever changed or removed. An update of a map holds the pack's `.lock`, and leaves a pack alone that a baker added to; it deletes files last, and only those that neither the old nor the new index names. Runs and packs of a recorder and a baker may lie in the same folders. Who may send is not its concern.
