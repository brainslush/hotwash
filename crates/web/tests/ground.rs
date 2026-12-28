//! What a view of the map needs, and how its ground looks.
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]
#![expect(clippy::cast_precision_loss, reason = "tests: small numbers")]
#![expect(clippy::float_cmp, reason = "tests: borders are exact numbers")]

use hotwash_web::{
    contour_step, contours, exact_rocks, paint, Camera, Grid, Look, PieceHeights, PieceId, Screen,
};
use proptest::prelude::*;

const SCREEN: Screen = Screen {
    width: 1024.0,
    height: 512.0,
};

/// The pieces of level 0 in a view of a map 600 samples of 4 m wide, 1 m a pixel.
fn seen(middle: [f64; 2], on: Screen) -> Vec<(u32, u32)> {
    let grid = Grid::new(2400.0, 4.0, 3).unwrap();
    let wide_m = on.width.min(on.height);
    let pieces = grid.in_view(Camera { middle, wide_m }, on);
    pieces.iter().map(|p| (p.x, p.y)).collect()
}

/// The server's reply for a piece whose samples have these heights in metres; the first is at -1.
fn reply(height: impl Fn(i32, i32) -> f32) -> Vec<u8> {
    let mut bytes = Vec::new();
    for row in -1..258 {
        let mut before = 0_i16;
        for col in -1..258 {
            #[expect(clippy::cast_possible_truncation, reason = "small heights")]
            let here = (height(col, row) * 10.0).round() as i16;
            bytes.extend(here.wrapping_sub(before).to_le_bytes());
            before = here;
        }
    }
    bytes
}

#[test]
fn the_level_fits_the_zoom() {
    for (spacing_m, levels, metres_per_pixel, level) in [
        (4.0, 4, 0.3, 0),
        (4.0, 4, 4.5, 0),
        (4.0, 4, 4.6, 1),
        (4.0, 4, 9.0, 1),
        (4.0, 4, 18.0, 2),
        (4.0, 4, 100.0, 3),
        (7.5, 5, 8.4, 0),
        (7.5, 5, 8.5, 1),
    ] {
        let grid = Grid::new(8192.0, spacing_m, levels).unwrap();
        assert_eq!(
            grid.level(metres_per_pixel),
            level,
            "{spacing_m} {metres_per_pixel}"
        );
    }
}

#[test]
fn only_pieces_in_view_are_wanted() {
    // A piece is 1024 m wide; the view is 1024 x 512 m.
    let mut middle = seen([1200.0, 1500.0], SCREEN);
    assert_eq!(middle[0], (1, 1));
    middle.sort_unstable();
    assert_eq!(middle, [(0, 1), (1, 1)]);
    assert_eq!(seen([0.0, 0.0], SCREEN), [(0, 0)]);
    assert_eq!(seen([2400.0, 2400.0], SCREEN), [(2, 2), (1, 2)]);
    assert_eq!(seen([-600.0, 100.0], SCREEN), []);
    assert_eq!(seen([100.0, 3500.0], SCREEN), []);
    assert_eq!(seen([f64::NAN, 100.0], SCREEN), []);
    let phone = Screen {
        width: 400.0,
        height: 1100.0,
    };
    assert_eq!(seen([500.0, 1000.0], phone), [(0, 0), (0, 1)]);
}

proptest! {
    #[test]
    fn a_wanted_piece_touches_the_view_and_lies_on_the_map(
        x in -9000.0..19000.0, y in -9000.0..19000.0, wide_m in 1.0..60000.0,
        width in 1.0..3000.0, height in 1.0..3000.0, spacing_m in 1.0..30.0,
        samples in 1_u32..9000,
    ) {
        let size_m = f64::from(samples) * spacing_m;
        let levels = (1..20).find(|l| samples <= 256 << (l - 1)).unwrap();
        let grid = Grid::new(size_m, spacing_m, levels).unwrap();
        let (camera, on) = (Camera { middle: [x, y], wide_m }, Screen { width, height });
        let half = [width, height].map(|side| side * camera.metres_per_pixel(on) / 2.0 + 0.001);
        for piece in grid.in_view(camera, on) {
            let place = grid.place(piece);
            for (from, at, half) in [(place.west, x, half[0]), (place.south, y, half[1])] {
                prop_assert!(from <= at + half && from + place.side_m >= at - half);
                prop_assert!(from < size_m);
            }
            prop_assert!(place.samples.iter().all(|n| (1..=257).contains(n)));
        }
        let place = grid.place(grid.whole());
        prop_assert!(place.side_m >= size_m - 0.001);
    }
}

#[test]
fn no_map_has_a_grid_like_this() {
    for (size_m, spacing_m, levels) in [
        (0.0, 4.0, 1),
        (f64::NAN, 4.0, 1),
        (100.0, 0.0, 1),
        (100.0, -4.0, 1),
        (1e30, 1.0, 4),
        (100.0, 4.0, 0),
        (100.0, 4.0, 40),
    ] {
        assert!(
            Grid::new(size_m, spacing_m, levels).is_err(),
            "{size_m} {spacing_m} {levels}"
        );
    }
}

#[test]
fn a_piece_of_the_wrong_length_is_refused() {
    let whole = reply(|_, _| 1.0);
    assert!(PieceHeights::parse(&whole).is_ok());
    assert!(PieceHeights::parse(&whole[2..]).is_err());
    assert!(PieceHeights::parse(&[]).is_err());
}

/// The south-west piece of a map 300 samples of 4 m wide, and the one east of it.
fn two_pieces() -> [hotwash_web::PiecePlace; 2] {
    let grid = Grid::new(1200.0, 4.0, 2).unwrap();
    [0, 1].map(|x| grid.place(PieceId { level: 0, x, y: 0 }))
}

#[test]
fn the_ground_is_lit_from_the_north_west_and_ends_with_the_map() {
    let [here, east] = two_pieces();
    // A ridge from south to north, sea west of it.
    let ridge = |col: i32, _| match col {
        ..20 => -5.0,
        20..100 => (col - 20) as f32,
        _ => (180 - col).max(0) as f32,
    };
    let heights = PieceHeights::parse(&reply(ridge)).unwrap();
    let pixel = |picture: &[u8], col: usize, row: usize| {
        let at = ((255 - row) * 256 + col) * 4;
        [0, 1, 2, 3].map(|i| i32::from(picture[at + i]))
    };
    let dark = paint(&heights, &here, Look::Dark);
    let [sea, west, east_side, level] = [5, 60, 140, 200].map(|col| pixel(&dark, col, 7));
    assert!(sea[2] > sea[0], "the sea is blue: {sea:?}");
    assert!(west[0] > level[0] && level[0] > east_side[0]);
    let game = paint(&heights, &here, Look::Game);
    assert_ne!(pixel(&game, 5, 7), pixel(&game, 200, 7));

    // 44 samples are left for the second piece.
    let end = paint(&heights, &east, Look::Dark);
    assert_eq!([43, 44].map(|col| pixel(&end, col, 7)[3]), [255, 0]);
}

/// The ends of bits of line.
fn ends(bits: &[f32]) -> impl Iterator<Item = [f32; 2]> + '_ {
    assert_eq!(bits.len() % 4, 0);
    bits.as_chunks().0.iter().copied()
}

#[test]
fn contour_lines_lie_on_their_height() {
    // A cone of 120 m, half a metre a metre steep.
    let height = |x: f32, y: f32| 120.0 - (x - 512.0).hypot(y - 512.0) / 2.0;
    let sample = |col: i32, row: i32| height(col as f32 * 4.0, row as f32 * 4.0);
    let heights = PieceHeights::parse(&reply(sample)).unwrap();
    let lines = contours(&heights, &two_pieces()[0], 10);
    for (bits, step, never) in [(&lines.thin, 10.0, 50.0), (&lines.strong, 50.0, 0.0)] {
        assert_ne!(bits.len(), 0);
        for [x, y] in ends(bits) {
            let at = height(x, y);
            let line = (at / step).round() * step;
            assert!((at - line).abs() < 0.15 && line > 0.0, "{at} m at {x}, {y}");
            assert!(never == 0.0 || line % never != 0.0);
        }
    }
    assert_ne!(lines.coast.len(), 0);
    assert!(ends(&lines.coast).all(|[x, y]| height(x, y).abs() < 0.15));
}

#[test]
fn lines_of_neighbouring_pieces_meet() {
    let places = two_pieces();
    let on_the_border = [(0, places[0]), (1, places[1])].map(|(x, place): (i32, _)| {
        let height = |col: i32, row: i32| (((x * 256 + col) * 3 + row * 5) % 97) as f32;
        let heights = PieceHeights::parse(&reply(height)).unwrap();
        let lines = contours(&heights, &place, 5);
        let all = ends(&lines.thin).chain(ends(&lines.strong));
        let mut ends: Vec<u32> = all
            .filter(|e| e[0] == 1024.0)
            .map(|e| e[1].to_bits())
            .collect();
        // A line through a sample ends there in more than one cell.
        ends.sort_unstable();
        ends.dedup();
        ends
    });
    assert!(on_the_border[0].len() > 100);
    assert_eq!(on_the_border[0], on_the_border[1]);
    // The second piece has 44 samples on the map, so its last cell ends at 299 * 4 m.
    let heights = PieceHeights::parse(&reply(|_, row| row as f32)).unwrap();
    let lines = contours(&heights, &places[1], 5);
    assert_eq!(ends(&lines.thin).map(|e| e[0]).fold(0.0, f32::max), 1196.0);
}

#[test]
fn the_steps_follow_the_zoom() {
    let zooms = [0.59, 0.6, 1.99, 2.0, 4.49, 4.5, 8.9, 9.0, 19.9, 20.0, 90.0];
    let steps = [2, 5, 5, 10, 10, 20, 20, 50, 50, 100, 100];
    assert_eq!(zooms.map(contour_step), steps);
    assert_eq!([0.99, 1.0].map(exact_rocks), [true, false]);
}
