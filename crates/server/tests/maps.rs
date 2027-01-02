//! Maps in pieces, asked for as a client does. The contract is `docs/api.md`.
#![expect(clippy::unwrap_used, reason = "a failure fails the test")]

mod client;

use std::path::Path;
use std::time::Duration;

use arrow_array::cast::AsArray;
use arrow_array::types::{Float32Type, UInt32Type};
use axum::Router;
use client::get;
use hotwash_server::Foreign;
use hotwash_store::{Maps, Runs, SharedPart};
use hotwash_synth::{write_map, MapPlan};

/// Samples of a piece a side: 256 cells need 257, and one more on every side.
const SIDE: usize = 259;

fn api(folder: &Path) -> Router {
    let runs = Runs::new(folder.join("runs"), Duration::ZERO);
    hotwash_server::router(
        runs,
        Maps::new(folder.into()),
        Vec::new(),
        Foreign::Hidden,
        "test 1",
        None,
    )
}

/// Writes a map and gives its path in the API.
fn write(folder: &Path, plan: &MapPlan) -> String {
    let terrain = write_map(folder, plan).unwrap();
    format!("/api/maps/{}/{}", terrain.name(), terrain.version())
}

fn plan(samples: u32, spacing_m: f32) -> MapPlan {
    MapPlan {
        samples,
        spacing_m,
        ..MapPlan::round("round")
    }
}

/// The heights of a piece in decimetres, row by row.
async fn heights(api: &Router, map: &str, level: u8, x: u32, y: u32) -> Vec<i16> {
    let reply = get(api, &format!("{map}/heights/{level}/{x}/{y}")).await;
    assert_eq!(reply.kind(), "application/octet-stream");
    assert_eq!(reply.body.len(), SIDE * SIDE * 2);
    let steps = reply
        .body
        .chunks(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]));
    let steps: Vec<i16> = steps.collect();
    let undo = |row: &[i16]| {
        let sums = row.iter().scan(0_i16, |sum, step| {
            *sum = sum.wrapping_add(*step);
            Some(*sum)
        });
        sums.collect::<Vec<_>>()
    };
    steps.chunks(SIDE).flat_map(undo).collect()
}

#[tokio::test]
async fn heights_come_back_as_they_were() {
    for (samples, spacing_m) in [(600, 4.0), (520, 7.5)] {
        let folder = tempfile::tempdir().unwrap();
        let plan = plan(samples, spacing_m);
        let map = write(folder.path(), &plan);
        let api = api(folder.path());
        for (level, x, y) in [(0, 0, 0), (0, 1, 0), (0, 2, 2), (1, 0, 0), (1, 1, 1)] {
            let found = heights(&api, &map, level, x, y).await;
            for (i, decimetres) in (0_u32..).zip(found) {
                let grid = |piece: u32, at: u32| {
                    // From -1, and no further than the map.
                    let at = ((piece * 256 + at) << level).saturating_sub(1 << level);
                    at.min(samples - 1)
                };
                let (col, row) = (grid(x, i % 259), grid(y, i / 259));
                let off = f32::from(decimetres) / 10.0 - plan.height(col, row);
                assert!(
                    off.abs() <= 0.051,
                    "{level}/{x}/{y} at {col}, {row}: {off} m"
                );
            }
        }
    }
}

#[tokio::test]
async fn neighbouring_pieces_meet() {
    let folder = tempfile::tempdir().unwrap();
    let map = write(folder.path(), &plan(600, 4.0));
    let api = api(folder.path());
    for level in [0, 1] {
        let one = heights(&api, &map, level, 0, 0).await;
        let east = heights(&api, &map, level, 1, 0).await;
        let north = heights(&api, &map, level, 0, 1).await;
        // The first sample is that at -1.
        let (first, last) = (1, 257);
        for i in 0..SIDE {
            assert_eq!(one[i * SIDE + last], east[i * SIDE + first]);
            assert_eq!(one[last * SIDE + i], north[first * SIDE + i]);
        }
    }
}

#[tokio::test]
async fn the_highest_level_is_one_piece() {
    for (samples, levels) in [(256, 1), (257, 2), (600, 3), (2049, 5)] {
        let folder = tempfile::tempdir().unwrap();
        let map = write(folder.path(), &plan(samples, 4.0));
        let api = api(folder.path());
        assert_eq!(get(&api, &map).await.json()["levels"], levels);
        let top = levels - 1;
        assert_eq!(
            get(&api, &format!("{map}/heights/{top}/0/0")).await.status,
            200
        );
        for beside in ["1/0", "0/1"] {
            let reply = get(&api, &format!("{map}/heights/{top}/{beside}")).await;
            assert_eq!(reply.code(), (404, "unknown_piece".into()), "{samples}");
        }
    }
}

#[tokio::test]
async fn a_rebuilt_part_changes_rev() {
    let folder = tempfile::tempdir().unwrap();
    let map = write(folder.path(), &plan(300, 4.0));
    let api = api(folder.path());
    let rev = async || {
        get(&api, &map).await.json()["rev"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let old = rev().await;
    let asked = format!("{map}/heights/0/0/0?rev={old}");
    let before = get(&api, &asked).await;
    assert_eq!(before.keep(), "public, max-age=31536000, immutable");

    write(folder.path(), &plan(280, 4.0));
    let after = get(&api, &asked).await;
    assert_eq!((after.status.as_u16(), after.keep()), (200, "no-cache"));
    assert_ne!(after.body, before.body);
    assert_ne!(rev().await, old);
}

#[tokio::test]
async fn each_map_error_has_its_code() {
    let folder = tempfile::tempdir().unwrap();
    let map = write(folder.path(), &plan(300, 4.0));
    let api = api(folder.path());
    let version = "01".repeat(20);
    for (path, status, code) in [
        ("/api/maps/..".to_owned(), 400, "bad_request"),
        ("/api/maps/%2e%2e%2f".to_owned(), 400, "bad_request"),
        ("/api/maps/other".to_owned(), 404, "unknown_map"),
        (format!("/api/maps/other/{version}"), 404, "unknown_map"),
        (
            format!("/api/maps/round/{}", "02".repeat(20)),
            404,
            "unknown_map",
        ),
        (
            format!("/api/maps/round/{}", &version[1..]),
            400,
            "bad_request",
        ),
        (format!("{map}/heights/9/0/0"), 404, "unknown_piece"),
        (format!("{map}/heights/0/2/0"), 404, "unknown_piece"),
        (
            format!("{map}/heights/0/0/4294967295"),
            404,
            "unknown_piece",
        ),
        (format!("{map}/heights/0/-1/0"), 400, "bad_request"),
        (format!("{map}/shapes/0/2/0"), 404, "unknown_piece"),
        (format!("{map}/rocks/2/0"), 404, "unknown_piece"),
        (format!("{map}/heights/0"), 404, "unknown_path"),
    ] {
        let reply = get(&api, &path).await;
        assert_eq!(reply.code(), (status, code.into()), "{path}");
        assert_eq!(reply.keep(), "no-cache", "{path}");
    }
}

/// A row of the shapes.
#[derive(Debug, Clone, PartialEq)]
struct Shape {
    kind: String,
    whole: bool,
    class: String,
    width: f32,
    name: String,
    points: Vec<[f32; 2]>,
    rings: Vec<u32>,
}

impl Shape {
    /// The size of an area, without its holes.
    fn size(&self) -> f32 {
        let ends = self.rings.iter().skip(1).copied();
        let ends = ends.chain([u32::try_from(self.points.len()).unwrap()]);
        let size = |(from, to): (&u32, u32)| {
            let ring = &self.points[*from as usize..to as usize];
            let next = ring.iter().cycle().skip(1);
            let twice = ring
                .iter()
                .zip(next)
                .map(|(a, b)| a[0] * b[1] - b[0] * a[1]);
            (twice.sum::<f32>() / 2.0).abs()
        };
        let sizes: Vec<f32> = self.rings.iter().zip(ends).map(size).collect();
        2.0 * sizes[0] - sizes.iter().sum::<f32>()
    }
}

async fn shapes(api: &Router, path: &str) -> Vec<Shape> {
    let mut found = Vec::new();
    for rows in get(api, path).await.rows() {
        let names: Vec<_> = rows
            .schema()
            .fields()
            .iter()
            .map(|f| f.name().clone())
            .collect();
        let want = ["kind", "whole", "class", "width", "name", "points", "rings"];
        assert_eq!(names, want);
        let text = |c: usize, i| rows.column(c).as_string::<i32>().value(i).to_owned();
        for i in 0..rows.num_rows() {
            let points = rows.column(5).as_list::<i32>().value(i);
            let points = points.as_primitive::<Float32Type>().values();
            let rings = rows.column(6).as_list::<i32>().value(i);
            found.push(Shape {
                kind: text(0, i),
                whole: rows.column(1).as_boolean().value(i),
                class: text(2, i),
                width: rows.column(3).as_primitive::<Float32Type>().value(i),
                name: text(4, i),
                points: points.chunks(2).map(|p| [p[0], p[1]]).collect(),
                rings: rings.as_primitive::<UInt32Type>().values().to_vec(),
            });
        }
    }
    found
}

/// The shapes of a level, those in more than one piece once.
async fn level(api: &Router, map: &str, level: u8) -> Vec<Shape> {
    let mut found: Vec<Shape> = Vec::new();
    let side = 3_u32.div_ceil(1 << level);
    for (x, y) in (0..side).flat_map(|x| (0..side).map(move |y| (x, y))) {
        for shape in shapes(api, &format!("{map}/shapes/{level}/{x}/{y}")).await {
            if !(shape.whole && found.contains(&shape)) {
                found.push(shape);
            }
        }
    }
    found
}

fn count(shapes: &[Shape], kind: &str, class: &str) -> usize {
    let same = |s: &&Shape| s.kind == kind && s.class == class;
    shapes.iter().filter(same).count()
}

#[tokio::test]
async fn forest_follows_the_density_between_corners() {
    let folder = tempfile::tempdir().unwrap();
    let map = write(folder.path(), &plan(600, 4.0));
    let mut forest = shapes(&api(folder.path()), &format!("{map}/shapes/0/0/0")).await;
    let east = shapes(&api(folder.path()), &format!("{map}/shapes/0/1/0")).await;
    forest.extend(east);
    let north = shapes(&api(folder.path()), &format!("{map}/shapes/0/0/1")).await;
    forest.extend(north);
    forest.retain(|s| s.kind == "forest");
    let mut sizes: Vec<f32> = forest.iter().map(Shape::size).collect();
    sizes.sort_by(f32::total_cmp);
    // Two corners of 1.5: each goes a third of the 32 m into the cells round it, a diamond.
    let one = 2.0 * (32.0_f32 / 3.0).powi(2);
    // Two of 2.5, joined: a diamond of 0.6 cells each, and the rest of the cell between them
    // but for its two empty corners.
    let joined = 2.0 * 1.5 * (0.6_f32 * 32.0).powi(2) + 32.0 * 32.0 - (0.4_f32 * 32.0).powi(2);
    // 5 x 5 cells and half a cell round them, without its corners and the hole.
    let large = 160.0 * 160.0 + 4.0 * 160.0 * 16.0 + 4.0 * 128.0 - 512.0;
    let want = [one, one, joined, large];
    assert_eq!(sizes.len(), want.len(), "{sizes:?}");
    for (size, want) in sizes.iter().zip(want) {
        assert!((size - want).abs() < 1.0, "{sizes:?}, not {want}");
    }
    assert!(forest.iter().any(|s| s.rings.len() == 2));
}

#[tokio::test]
async fn a_building_on_a_border_is_whole_in_every_piece_it_touches() {
    let folder = tempfile::tempdir().unwrap();
    let map = write(folder.path(), &plan(600, 4.0));
    let api = api(folder.path());
    let mut on_the_corner = Vec::new();
    for piece in ["0/0", "1/0", "0/1", "1/1"] {
        let found = shapes(&api, &format!("{map}/shapes/0/{piece}")).await;
        let building = found.into_iter().find(|s| s.kind == "building").unwrap();
        on_the_corner.push(building);
    }
    let first = on_the_corner[0].clone();
    assert!(first.whole && first.points.len() == 4, "{first:?}");
    assert_eq!(on_the_corner, vec![first; 4]);
}

#[tokio::test]
async fn coarse_levels_leave_out_small_things() {
    let folder = tempfile::tempdir().unwrap();
    let map = write(folder.path(), &plan(600, 4.0));
    let api = api(folder.path());
    let top = write(
        folder.path(),
        &MapPlan {
            name: "large".into(),
            ..plan(1100, 4.0)
        },
    );
    for (map, at, small, tracks, rocks) in [
        (&map, 0, true, true, 2),
        (&map, 1, false, true, 1),
        (&map, 2, false, false, 1),
        (&top, 3, false, false, 0),
    ] {
        let found = level(&api, map, at).await;
        let some = |kind, class| count(&found, kind, class) > 0;
        assert_eq!(
            (some("building", ""), some("wall", "")),
            (small, small),
            "{at}"
        );
        assert_eq!(
            (some("road", "track"), some("road", "path")),
            (tracks, tracks),
            "{at}"
        );
        assert_eq!(count(&found, "rock", ""), rocks, "{at}");
        assert!(some("road", "main") && some("road", "runway"), "{at}");
        assert!(some("forest", "") && some("water", ""), "{at}");
        assert_eq!(count(&found, "place", ""), 3, "{at}");
    }
    let mut exact = Vec::new();
    for piece in ["0/1", "1/1"] {
        exact.extend(shapes(&api, &format!("{map}/rocks/{piece}")).await);
    }
    assert_eq!(count(&exact, "rock", ""), 3);
}

#[tokio::test]
async fn a_map_without_a_part_serves_the_others() {
    const NO_ROCKS: &[SharedPart] = &[SharedPart::Rocks, SharedPart::RockAreas];
    let folder = tempfile::tempdir().unwrap();
    let api = api(folder.path());
    let without = |without| MapPlan {
        without,
        ..plan(600, 4.0)
    };
    let map = write(folder.path(), &without(NO_ROCKS));
    let found = level(&api, &map, 0).await;
    assert_eq!(
        (count(&found, "rock", ""), count(&found, "building", "")),
        (0, 20)
    );
    assert_eq!(shapes(&api, &format!("{map}/rocks/1/1")).await, []);

    let folder = tempfile::tempdir().unwrap();
    let api = self::api(folder.path());
    let map = write(folder.path(), &without(&[SharedPart::Heights]));
    assert_eq!(count(&level(&api, &map, 0).await, "building", ""), 20);
    let reply = get(&api, &format!("{map}/heights/0/0/0")).await;
    assert_eq!(reply.code(), (404, "unknown_piece".into()));
}

#[tokio::test]
async fn a_map_that_is_still_being_copied_is_not_kept() {
    let folder = tempfile::tempdir().unwrap();
    let map = write(folder.path(), &plan(300, 4.0));
    let files = std::fs::read_dir(folder.path().join(&map["/api/maps/".len()..])).unwrap();
    let mut files = files.map(|file| file.unwrap().path());
    let roads = files.find(|f| {
        f.file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("roads.")
    });
    let (roads, away) = (roads.unwrap(), folder.path().join("away"));
    let api = api(folder.path());
    let ask = async || {
        let details = get(&api, &map).await.json();
        let rev = details["rev"].as_str().unwrap();
        shapes(&api, &format!("{map}/shapes/1/0/0?rev={rev}")).await
    };
    std::fs::rename(&roads, &away).unwrap();
    assert_eq!(count(&ask().await, "road", "main"), 0);
    std::fs::rename(&away, &roads).unwrap();
    assert_eq!(count(&ask().await, "road", "main"), 1);
}

#[tokio::test]
async fn a_place_name_is_served_as_it_is() {
    let folder = tempfile::tempdir().unwrap();
    let map = write(folder.path(), &plan(600, 4.0));
    let found = level(&api(folder.path()), &map, 2).await;
    let mut names: Vec<&str> = found
        .iter()
        .filter(|s| s.kind == "place")
        .map(|s| &*s.name)
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["<b>Hill</b>", "Müllerhöhe", "Застава"]);
}
