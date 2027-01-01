# plugin_ace

What ACE adds to a run, as a viewer plugin (`docs/plugins.md`): who is unconscious, bleeds or is in cardiac
arrest, and what happened to the picked man. Without `ace.uncon` in the run it is off.

- It draws no men. It changes the symbol of the core plugin's men while they are unconscious, puts signs beside them
  (option `signs`) and adds to the card. Everything longer is in the panel.
- After a man's death nothing ACE says counts. The kill (`core.kill`) is his death, `ace.death` adds the cause and
  stands alone only without a kill. The wound that killed him is recorded a moment later, so for wounds one second more
  counts, and they are told before the death. The same holds for the wound that knocked him out.
- Of a fall, a crash or a fire ACE names the man himself as the shooter; the story tells the accident instead. Its cause
  `#scripted` only means that the death was not ACE's own (also a respawn), so no cause is told.
- Nobody is called well who, by a fresh measurement, has lost blood.
- `ace.treat`, `ace.body` and `ace.vitals` came with version 1.1 of the recorder's plugin. Without them the panel
  says so, and nobody is called well: only awake.
- Nothing is told before its time: lines are grouped from what had happened up to the shown moment.
- Only players' men mark the timeline. With all the AI men nobody would find them.

| File | Holds |
|---|---|
| `rows.rs` | the tables as rows of our own types |
| `words.rs` | the one place where ACE's words become plain English; what it does not know is shown as it is, or left out |
| `out.rs` | who is unconscious from when to when |
| `patients.rs` | how each man is at a moment |
| `story.rs` | what happened to a man, line by line |
| `scene.rs`, `symbols.rs` | signs, symbols, card |
| `panel.rs` | the panel, for the browser only |

`Story` and `Line` are public for the tests and for builds with a panel of their own.
