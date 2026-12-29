# The viewer

`hotwash-view` serves recorded runs, their maps and the page to watch them. It keeps nothing: it
only reads the folders it is given.

```sh
mise run serve --runs <folder> --maps <folder>
```

builds the page and the program and starts it on http://127.0.0.1:8080.

## What it is told

| Argument | Variable | |
|---|---|---|
| `--runs` | `HOTWASH_RUNS` | the folder with the finished runs, as the recorder writes them |
| `--maps` | `HOTWASH_MAPS` | the folder with the map packs of `hotwash-bake`; it may be empty |
| `--page` | `HOTWASH_PAGE` | the folder with the built page: `target/view` after `mise run build:view` |
| `--address` | `HOTWASH_ADDRESS` | where to listen; `127.0.0.1:8080` if not given, so only for this machine |
| `--all-tables` | | serves the tables of plugins that this build does not know, too |
| `--help` | | shows all this |

An argument wins over its variable. New runs show up within ten seconds. The program reads the page
once, at its start: start it again after building another one.

`--all-tables` is for looking into a run on your own machine. What an unknown plugin recorded may be
private, and only its own code knows. That is why no variable turns this on.

## For everybody to see

The program speaks plain HTTP and knows no users. Whoever reaches it sees all runs in its folder; the
ids of players never leave it (`docs/api.md`). Put a proxy in front of it that does

- **HTTPS**, also because browsers take the better packing (zstd) only then,
- **a limit of requests per visitor:** the program works on 8 requests at a time and lets others wait,
  but does not know who asks,
- **a login**, if not everybody may see the runs.

The proxy need not pack or keep replies: they are sent packed, and what never changes says so. Files
with a hash in their name are kept by browsers for a year; the page itself and its stylesheets are
asked for again each time, which costs a few bytes if they are the same.

## Addresses

| | |
|---|---|
| `/` | the list of runs |
| `/run/<id>` | a run on its map |
| `/run/<id>/tables` | its tables, row by row |

The address of a run always names the moment shown: `t` the time, `at` and `wide` the middle of the map
and how many metres it shows, `look` the colours of the map, `pick` what is picked, and
`<plugin>.<option>` each choice that is not the usual one. Copy it to show somebody that moment.
Anything in it that is wrong or unknown is left out.

Keys: space plays and pauses, the left and right arrows go five seconds.

## Other plugins

The plugins are part of the program. [plugins.md](plugins.md#a-build-of-your-own) shows how to make a
build with your own.
