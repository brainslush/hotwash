# web

The viewer's front end. So far the map, the drawing and the table inspector; the page comes with #15.

- `view` works out which pieces of a map a view needs, `heights`, `shade` and `contour` make the ground and its lines of them, `shapes` reads roads, forest and buildings and joins the pieces, `wanted` decides what to ask for and when. `picture` joins the layers of all plugins with their changes (`docs/plugins.md`). `details` reads what the server says about a run, `table_page` makes texts of any table's rows. All that knows no browser and is tested natively.
- Pieces and their numbers are those of `docs/api.md`, "Maps". A cell is a 256th of a piece's side; a sample beyond the map is never painted and has no lines.
- Only for `wasm32`: `ground` (`Ground`: loads a map and hands it to the renderer, call `frame` for every picture) `api` (asks for a run and its tables), `inspector` (`Inspector`: shows any table; the page keeps its place) and `render` (`Render`: the bridge). `js/src` is the other side of the bridge and the only place that knows deck.gl. Neither passes on a type of it.
- Colours are in `js/src/tones.js` and `shade`, one set for each `Look`. A plugin only says a `Tone`.
- After a change in `js/src` run `mise run build:bundle` and commit `js/dist/render.js` with it. It is in git because a build that takes these crates by git has no Node.
- `tests/sheet` is the picture sheet, a test and not an example: do not copy from it. A new kind of layer, symbol, state or tone gets a place on it. With `/?run=fight&t=<seconds>` it shows the made-up run of `tools/synth` through the plugins, with `/?tables=fight` the inspector. `mise run check:browser` tests it, `mise run sheet` serves it, `mise run shots` makes pictures to look at.
- Changing a public item needs the owner's approval (root `AGENTS.md`, Interfaces).
