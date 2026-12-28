# Loading a map

Measured on 2026-12-28 on the picture sheet (`mise run sheet`, server in a release build) in headless Chromium without a graphics card, on an Intel i3-N305, window of 1400 by 900. The connection is slowed by the browser: 50 Mbit/s with 20 ms, 1.6 Mbit/s with 150 ms. Times count from the moment the program runs to the map being complete.

| Map | View | Pieces | Size | 50 Mbit/s | 1.6 Mbit/s | Again, from the browser's cache |
|---|---|---|---|---|---|---|
| Stratis, 8 km | whole | 9 | 357 KB | 0.3 s | 2.1 s | 0.3 s |
| Stratis | 1.5 km across | 25 | 624 KB | 0.5 s | 3.9 s | 0.3 s |
| made up, 31 km (4096 samples at 7.5 m) | whole | 9 | 138 KB | 0.3 s | 1.3 s | 0.2 s |
| made up, 31 km | 1.5 km across | 9 | 94 KB | 0.3 s | 1.3 s | 0.3 s |

- The first piece, the whole map in coarse, is there 0.2 to 0.5 s after the program runs, also on the slow connection.
- The Stratis pack was baked before rocks were a part of it, so exact rocks are not in these numbers.
- The program itself is much larger than a view: the bundle has 2.2 MB (0.63 MB with gzip), the sheet's wasm 3.0 MB without any optimising (0.54 MB with gzip). The sheet serves both uncompressed, which takes 27 s at 1.6 Mbit/s. The viewer has to serve them compressed (#15).
- An unchanged picture is not drawn again. Drawing one takes the page about 5 ms; the rest is the graphics card.
