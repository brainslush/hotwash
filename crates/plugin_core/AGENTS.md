# plugin_core

The `core.*` tables of a run as a viewer plugin (`docs/plugins.md`): men, vehicles, groups and the fallen on the map. It uses nothing a plugin of someone else could not use too.

- `roster`: who is who at a time. A man's side is that of the group he last joined; `core.side` is not used (a captive is civilian there, and ACE makes captives of the unconscious), and leaving a group changes nothing (the recorder writes it when he dies).
- `samples`: places between samples and what the newest sample says. `scene`: what is drawn of it. `options`: what a person can choose, and the filter by side and group.
- `derive` (server only) works out `core.fallen`, `fallen` reads it. From his kill on a man is drawn from there and never from his samples.
- A vehicle has the side of its first living man, an empty one that of `core.vehicle`, a wreck that of the first man of its last crew.
- What cannot be read in one row (a crew that is no JSON, a place that is no number) costs that row, not the picture.
- `shots` fade; `markers` are off by default, because the recording does not say which ones a mission makes see-through, nor how an area is filled (#29).
- `kills` is behind the timeline marks and the `panel` (browser only), `about` tells what a picked thing is.
- Stance, trails and hits have no issue yet: do not add them on the way.
