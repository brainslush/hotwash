# view_core

Playback of a run: mission time, windows, and where a man or vehicle is at a moment.

- Belongs here: rules about time and movement that every viewer build shares.
- Does not belong here: files, network, Arrow or Parquet, any UI or renderer. The only library is `thiserror` (`mise run check:arch` checks it).
- The longest sample gap is a setting of the run (`gap_s`). Take it from the run, never write 10 s into code.
- Between two samples a man moves in a line, but not over a jump (more than 50 m from where he was expected) or through a hole longer than the sample gap.
- Not decided here: whether a dead man stays on the map (#17).
- Changing a public type or a rule of `Track::at` needs the owner's approval (root `AGENTS.md`, Interfaces).
