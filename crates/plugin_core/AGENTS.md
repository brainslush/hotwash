# plugin_core

The `core.*` tables of a run as a viewer plugin (`docs/plugins.md`): men, vehicles, groups and the fallen on the map. It uses nothing a plugin of someone else could not use too.

- `roster`: groups, sides and the living at a time; names and players come from `Men` in `plugin_api`. A man's side is that of the group he last joined; `core.side` is not used (a captive is civilian there, and ACE makes captives of the unconscious), and leaving a group changes nothing (the recorder writes it when he dies).
- `samples`: places between samples and what the newest sample says. `scene`: what is drawn of it. `options`: what a person can choose, and the filter by side and group.
- `way` (server only) works out `core.way`: where everybody was each 10 s (`MARK_MS`), so that a trail can go back 5 minutes without loading all samples of them.
- `together` (server only) works out `core.together`: who stands together at each mark, for each zoom step (`STEPS`). It goes by the men, never by their squads: squads mix during a mission. Men come together within 16 pixels and part beyond 48, and most of those who were together decide which counts, so nobody changes markers at a limit or because a stranger passes by; for that it begins with the run, and the same moment always looks the same. The made-up mission `hotwash-synth meet` has the cases.
- `derive` (server only) works out `core.fallen`, `fallen` reads it. From his kill on a man is drawn from there and never from his samples.
- A vehicle has the side of its first living man, an empty one that of `core.vehicle`, a wreck that of the first man of its last crew.
- What cannot be read in one row (a crew that is no JSON, a place that is no number) costs that row, not the picture.
- `shots` fade; `markers` are off by default, because the recording does not say which ones a mission makes see-through, nor how an area is filled (#29).
- `cluster`: from far, men of a side who are together are one marker, whatever their group; `scene` draws it. Who is together is read from `core.together` and nowhere worked out in the page, so it changes only at a mark and at a zoom step. Without the table men are single. It knows nothing of symbols, so that ORBAT symbols (#32) can use it.
- `kills` is behind the timeline marks and the `panel` (browser only), `about` tells what a picked thing is.
- `trails` and `hits` tell of the past of everybody close up. `past` shows the last 5 minutes of what is picked, from `core.way`: each marker with a picked man has the path of the men in it now, which ends at the marker. Looking back, men who were in different markers are branches that never join again, so a path tells where each came from, not when they were near each other before. A click on a cluster picks the men in it (`Scene::picks`), since a cluster is only for now, and not their squads, who may be elsewhere. A trail asks `Track::way`; what is a jump or a hole is decided in `view_core`.
- Stance and waypoints have no design yet: do not add them on the way.
