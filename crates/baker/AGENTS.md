# hotwash-bake

The program that bakes one terrain into a map pack. What a pack is and how it is baked belongs to `arma-terrain` (`docs/mappack.md` and `arma_terrain_bake` there), pinned by commit in `Cargo.toml`.

- Only what a program needs is here: arguments, which folders to search, messages, priority.
- Stdout has one line, the pack's folder. Everything else goes to stderr.
- Exit codes: 0 the pack is there, even with holes; 1 failed; 2 wrong arguments.
- It lowers its own priority and starts no threads. It does not look for a running Arma server; its caller does.
- Tests run the program on made-up terrains from `arma_terrain_testkit`.
