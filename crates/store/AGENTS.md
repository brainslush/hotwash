# store

Finished runs on disk: `Runs` (a folder of them), `Run` (what is known, `read` for rows), `RunId` and `TableName` (names that are safe as file names).

- A finished run: nobody holds its `run.lock`, `run.json` has all it needs, `core.end` is there and no core table has parts left. Everything else is no run and is only logged.
- Every read of a Parquet file goes through `guarded`: the library panics on some damaged files. So a program that uses this crate must not be built with `panic = "abort"`.
- Belongs here: files and folders. No HTTP, no viewer plugins, and no rule about who may see what: the server decides that (`uid` columns, plugins not in the build).
- Not designed yet: uploads and map packs (#13). An upload has to put a run into the folder complete, by a rename.
