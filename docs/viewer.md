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
| `--upload-key` | `HOTWASH_UPLOAD_KEY` | the public key of the program that may send runs and maps, `ed25519:<base64>`; nobody may if not given ([Uploads](#uploads)) |
| `--all-tables` | | serves the tables of plugins that this build does not know, too |
| `--health` | | asks the viewer that runs at the address for its page and ends with 0 if it comes within 3 seconds, else with 1; needs no folders |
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
  but does not know who asks. An upload makes one request after the other, each of at most 4 MiB,
- **a login**, if not everybody may see the runs.

The proxy need not pack or keep replies: they are sent packed, and what never changes says so. Files
with a hash in their name are kept by browsers for a year; the page itself and its stylesheets are
asked for again each time, which costs a few bytes if they are the same.

## Uploads

With the public key of a sender, such as a program on the game server, the viewer takes finished runs and
map packs from it. [docs/api.md](api.md#uploads) says how to send them; an interrupted upload goes on where it
stopped, and nobody sees a run before it is complete. Without a key nothing can be sent, and the program
writes nothing.

- Both folders must be writable for the program, or it stops and names the one that is not. Viewer and sender
  need clocks that are at most 5 minutes apart.
- If the clock of the viewer's machine was ahead and is set back, start the viewer again: until then it takes
  nothing and says so in its log.
- A proxy in front must let bodies of 4 MiB through (nginx takes 1 MiB if not told otherwise). If it gives up
  on a finish that takes long, the sender can send the finish again.
- Whoever has the private key can add runs and maps and take out those that came by upload. Runs and maps
  that came into the folders in another way are never changed: uploads can go to a folder a recorder or
  a baker writes to, too. A map that came by upload and that a baker added to is the baker's from then on.
  Names that begin with `.upload-` or `.removed-` belong to uploads and are deleted in time.
- To take out an uploaded run by hand, delete its folder. What came by upload has a file `.uploaded`.
- A run that was taken out is gone from the viewer at once. Who has watched it may still have parts of it in
  the browser.
- Whole runs are kept as they came, with the ids of players. They stay on the viewer's disk and are not served.

## As a container

`ghcr.io/brainslush/hotwash-view:<version>` is the program with its page, for 64-bit Intel and AMD:

```yaml
services:
  viewer:
    image: ghcr.io/brainslush/hotwash-view:0.1.0
    read_only: true
    volumes:
      - ./data:/data:ro
```

| | |
|---|---|
| Runs and maps | `/data/runs` and `/data/maps`. Both must be there, or the program stops and names the one that is missing; a new volume has them |
| User | 65532. In a folder of your own, it must be able to read the files |
| Port | 8080, plain HTTP: what is said above about a proxy holds |
| Health | `hotwash-view --health`, asked every 30 seconds |
| Uploads | with `HOTWASH_UPLOAD_KEY` and a `/data` that user 65532 may write to, so without `:ro`; `read_only` can stay |
| Settings | the variables above; `HOTWASH_RUNS`, `HOTWASH_MAPS`, `HOTWASH_PAGE` and `HOTWASH_ADDRESS` are set. Change the address only by its variable: the health check does not see arguments |

Without uploads it writes nothing. There is no shell in it. There is no `latest`: name a version.

To copy runs there by hand, copy a run under a name that begins with a dot and rename
it when it is complete: the viewer passes over such names, so nobody sees half a run. The same goes for the
version folder of a map.

`mise run image:build` makes the image on your machine and `mise run image:smoke` checks it, both with Docker.

### Releasing it

1. Raise the version in `crates/app/Cargo.toml`, run `mise exec -- cargo check -p hotwash-view` so that `Cargo.lock`
   has it too, and push both to `main`.
2. `git tag viewer-v1.2.3` on that commit, and push the tag.

GitHub then builds the image, checks it over a made-up run and publishes it. It publishes nothing if the tag is not
the version of the program or `CI` did not pass on that commit. Never use a tag twice: who has the old image
would not notice.

## From far

At two and a half metres in a pixel or more, men of one side who stand together are one marker,
whatever their group. They come together within 16 pixels and part beyond 48. In between they stay
as they were, unless they stand much closer to others, so few change markers back and forth. The
server works this out once for a whole run, so the same moment always looks the same. Zooming in only
splits markers.

A marker says the largest group in it, how many others, and the men: "Alpha +2, 24", or "Mixed, 6"
when there are several and less than half of the largest is there. A man of a marker who is not under
it has a faint dot where he is, which can be clicked too. Vehicles stay on their own, with the number
of men in them.

A click on a marker picks the men in it. They stay picked wherever they go: every marker and vehicle
with one of them has a ring, and the panel tells how many men of each group they are. When men change
markers, the markers slide apart or together, unless your system asks for less motion.

## Names

No name covers another. The name of a man, a vehicle or a marker stands above it, or below, to the right or
to the left where that is free. If no side is free, the less important name is hidden until there is room:
what is picked comes first, then markers with many men, then other men and vehicles, the texts of
map markers, and places. Moving the map changes no name's place, zooming does. Only while markers slide apart or
together, for half a second, can their names cross.

Capitals and cities are named at every zoom, villages below 20 metres in a pixel, bays and the like
below 10, everything else below 5. A name of a place never moves aside.

Rest the mouse on a man, a vehicle or a marker for a moment and a small card tells who that is, also
where the name is hidden: a man's name, group and health, the men of a marker by group, a vehicle's class
and crew, and what other plugins know, such as since when he is unconscious. It keeps up while the run plays, picks
nothing, and goes when the mouse or the map moves. A finger has no such rest: tap to pick, and the panel tells more.

## Vehicles

The colour says who uses a vehicle, not who built it:

| Vehicle | Colour |
|---|---|
| Nobody has been in it yet | grey |
| Somebody is in it | the side of the driver, or of the first man in it if nobody drives |
| Everybody got out, or is dead in it | a light colour of the side of its last driver |
| Destroyed | grey |

In one that never had a driver, such as a static gun, the man who was in it last counts as the driver. The mark
on the timeline has the side that lost it. Under a side, its empty vehicles and wrecks show too; what nobody
ever used shows only with "All". The server works out the last drivers once for a whole run.

## Map markers

What the mission or a player drew on the map shows as in the game: as strong as it was there, and an area
with its inside, its edge or both. A hatched area is an even, weak fill. What is fully transparent does not
show, since missions hide their helper areas that way.

Markers are on, and can be switched off under "Map markers". For a run recorded before the recorder knew
how transparent a marker is, they are off: hidden ones would show too. Everybody's markers show, also those of a
side or a group. One that a mission hides only on the players' own machines shows, because the
server never hears of it.

## Trails, hits and kills

Close up, at a metre in a pixel or less, everybody has a trail of his last 30 to 40 seconds (men in
a vehicle have that of the vehicle), a man who is hit has a ring for a second, and a line goes for
five seconds from the killer to whom he killed. Further away hits and kills show only for what is
picked.

What is picked has its path of the last 5 minutes at every zoom. Each marker with a picked man has a
path of its own, that of the men in it now, and it ends at the marker: the more men, the thicker.
Where they came from several sides, it has a branch for each. When a marker splits, each part gets the
path that fits it. If others are in a marker too, the path of the picked men in it is the bright one, that of the marker is weaker.
Who fell in these 5 minutes has his path up to where he lies. A picked man also tells who hit him in the last minute.

"Trails" and "Hits and kill lines" in the panel turn them off; the choice of side and group holds for
them too.

## What happened to a man

In a run with ACE, pick one man and "Medical" in the panel tells how he is ("unconscious, bleeding heavily, tourniquet
on the left leg") and the last 20 things that happened to him, up to the shown moment: wounds and who made them,
treatment and by whom, when he passed out, woke and died, and of what. Wounds or treatments of one kind that follow each
other are one line. A click on a line goes to five seconds before it and keeps him picked. Blood, pulse and pressure are
there while the last measurement is no older than 40 seconds. "Dead" without a cause means that ACE did not cause it: a
script, a respawn, or a player who left.

On the map a drop stands beside a man who bleeds and a heart beside one in cardiac arrest; "Medical signs" in the panel
turns them off. The timeline marks when a player goes down, not when an AI man does.

Runs recorded before treatment was have only wounds, unconsciousness and deaths. The panel says so.

## Addresses

| | |
|---|---|
| `/` | the list of runs |
| `/run/<id>` | a run on its map |
| `/run/<id>/tables` | its tables, row by row |

The address of a run always names the moment shown: `t` the time, `at` and `wide` the middle of the map
and how many metres it shows, `look` the colours of the map, `pick` what is picked (`man.12`, `group.1,2,5`), and
`<plugin>.<option>` each choice that is not the usual one. Copy it to show somebody that moment.
Anything in it that is wrong or unknown is left out.

Keys: space plays and pauses, the left and right arrows go five seconds. The buttons for
it go on while they are held, at least twice as fast as the run plays; playing waits meanwhile.

## Other plugins

The plugins are part of the program. [plugins.md](plugins.md#a-build-of-your-own) shows how to make a
build with your own.
