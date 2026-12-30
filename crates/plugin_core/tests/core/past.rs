#![expect(clippy::float_cmp, reason = "tests: whole metres and pixels")]

use hotwash_plugin_api::view_core::{MissionTime, SampleGap};
use hotwash_plugin_api::{Layer, Line, Now, Plugin, Settings, ThingId};
use hotwash_plugin_core::Core;

use crate::common::{lines, Run};

const FAR: f32 = 4.0;
const SQUAD: ThingId = ThingId::Group(1);

/// Six men of Alpha at the places of `at`, by man and second, for 400 s.
fn walking(at: impl Fn(u32, f32) -> [f32; 2]) -> Run {
    let mut run = Run {
        groups: vec![(1, "west", "Alpha"), (2, "west", "Bravo")],
        ..Run::default()
    };
    for man in 1..=6_u32 {
        run.men.push((man, 1, "west", "Bo", false));
        for (t, second) in (0..=400_000).step_by(5000).zip((0..=400_u16).step_by(5)) {
            run.samples.push((t, man, at(man, f32::from(second)), 0));
        }
    }
    run
}

/// They walk 1 m/s to the east together. From 100 s on men 5 and 6 go 2 m/s to the north instead.
fn flanking() -> Run {
    walking(|man, second| {
        let since = (second - 100.0).max(0.0);
        if man > 4 {
            [second.min(100.0), since * 2.0]
        } else {
            [second, 0.0]
        }
    })
}

fn layers(run: &Run, ms: i64, zoom: f32, picked: ThingId) -> Vec<Layer> {
    let layers = run.ask_picked(ms, zoom, &[picked], &[], |scene, now| scene.layers(now));
    layers.unwrap()
}

fn paths(layers: &[Layer]) -> Vec<Line> {
    [lines(layers, "paths"), lines(layers, "path-ends")].concat()
}

fn past(run: &Run, ms: i64, zoom: f32, picked: ThingId) -> Vec<Line> {
    paths(&layers(run, ms, zoom, picked))
}

/// Where the lines go over a place to the east (0) or north (1).
fn over(all: &[Line], axis: usize, m: f32) -> Vec<&Line> {
    let is_over = |line: &&Line| {
        let along = |ends: &[[f32; 3]]| {
            let (from, to) = (ends[0][axis], ends[1][axis]);
            from.min(to) < m && m < from.max(to)
        };
        line.points.windows(2).any(along)
    };
    all.iter().filter(is_over).collect()
}

/// Else the lines tell of nobody a person sees.
#[test]
fn the_path_ends_at_the_marker() {
    let run = flanking();
    for (zoom, markers) in [(FAR, 2), (2.0, 6)] {
        let layers = layers(&run, 305_000, zoom, SQUAD);
        let symbols = layers.iter().flat_map(|layer| match layer {
            Layer::Symbols(all) => all.entries(),
            _ => &[],
        });
        let places: Vec<_> = symbols.map(|symbol| symbol.place).collect();
        assert_eq!(places.len(), markers);
        let ends = lines(&layers, "path-ends");
        assert_eq!(ends.len(), markers, "one each at {zoom}");
        let is_at = |place: &[f32; 3]| ends.iter().any(|line| line.points[1] == *place);
        assert!(places.iter().all(is_at), "at {zoom}");
    }
}

#[test]
fn a_part_that_leaves_has_its_own_path() {
    let all = past(&flanking(), 305_000, FAR, SQUAD);
    let (main, flank) = (over(&all, 0, 255.0), over(&all, 1, 355.0));
    assert_eq!((main.len(), flank.len()), (1, 1));
    assert!(main[0].width_px > flank[0].width_px, "four men and two");
    // Before, each has his own men's way, which was the same.
    let before = over(&all, 0, 55.0);
    assert_eq!(before.len(), 2);
    assert!(before
        .iter()
        .all(|line| line.points.iter().all(|at| at[1] == 0.0 || at[0] > 90.0)));
    assert!(before[0].strength < main[0].strength);
}

/// Men 1 to 3 come from the south and 4 to 6 from the north; at 200 s they meet and go east.
#[test]
fn who_came_from_two_sides_has_two_branches() {
    let run = walking(|man, second| {
        let away = (200.0 - second).max(0.0) * 3.0;
        let north = if man > 3 { away } else { -away };
        [(second - 200.0).max(0.0), north]
    });
    let all = past(&run, 300_000, FAR, SQUAD);
    assert_eq!(over(&all, 0, 55.0).len(), 1, "together");
    assert_eq!(over(&all, 1, 305.0).len(), 1);
    assert_eq!(over(&all, 1, -305.0).len(), 1);
}

/// Men who part, meet and part again: looking back, the last parting before they met stays one.
#[test]
fn parts_do_not_join_again_looking_back() {
    let run = walking(|man, second| {
        let away = if (100.0..200.0).contains(&second) {
            50.0 - (second - 150.0).abs()
        } else {
            0.0
        };
        let north = away * 6.0;
        [second, if man > 3 { north } else { -north }]
    });
    let all = past(&run, 300_000, FAR, SQUAD);
    assert_eq!(over(&all, 0, 255.0).len(), 1);
    assert_eq!(over(&all, 0, 155.0).len(), 2);
    assert_eq!(
        over(&all, 0, 55.0).len(),
        2,
        "they were together, but as two"
    );
}

/// They have no marker while they ride.
#[test]
fn who_rode_together_is_one_part() {
    let mut run = walking(|_, second| [second, 0.0]);
    run.vehicles = vec![(7, "west")];
    let crew = r#"[[1,"driver"],[2,"cargo"],[3,"cargo"],[4,"cargo"],[5,"cargo"],[6,"cargo"]]"#;
    for sample in run.samples.iter_mut().filter(|sample| sample.0 < 200_000) {
        sample.3 = 7;
        if sample.1 == 1 {
            run.vehicle_samples.push((sample.0, 7, sample.2, crew));
        }
    }
    let all = past(&run, 300_000, FAR, SQUAD);
    assert_eq!(over(&all, 0, 255.0).len(), 1);
    assert_eq!(over(&all, 0, 105.0).len(), 1);
}

/// Where single men are shown, no line goes to the middle of them.
#[test]
fn closer_each_man_has_his_own_path() {
    let run = walking(|man, second| [second, if man > 3 { 30.0 } else { 0.0 }]);
    let all = past(&run, 300_000, 2.0, SQUAD);
    let is_level = |line: &Line| line.points.iter().all(|at| at[1] == line.points[0][1]);
    assert!(all.iter().all(is_level));
    assert_eq!(over(&all, 0, 255.0).len(), 6);
}

/// A click on a marker picks many men, and a path for each would be many lines on each other.
#[test]
fn the_picked_of_a_marker_share_a_path_brighter_than_its_own() {
    let run = flanking();
    let newest = |men: &[u32]| {
        let picked: Vec<_> = men.iter().copied().map(ThingId::Man).collect();
        let layers = run.ask_picked(305_000, FAR, &picked, &[], |scene, now| scene.layers(now));
        let all = paths(&layers.unwrap());
        let newest = over(&all, 0, 255.0).into_iter();
        let mut newest: Vec<_> = newest.map(|line| line.strength.get()).collect();
        newest.sort_by(f32::total_cmp);
        newest
    };
    assert_eq!(newest(&[1]), [0.5, 1.0]);
    assert_eq!(newest(&[1, 2]), [0.5, 1.0]);
    assert_eq!(newest(&[1, 2, 3, 4]), [1.0]);
}

#[test]
fn what_is_picked_has_five_minutes() {
    let mut run = flanking();
    let first = |zoom, thing| {
        let all = past(&run, 390_000, zoom, thing);
        let east = all.iter().map(|line| line.points[0][0]);
        east.reduce(f32::min)
    };
    let from = Some(90.0);
    for zoom in [FAR, 2.0, 1.0] {
        assert_eq!(first(zoom, SQUAD), from, "{zoom}");
        assert_eq!(first(zoom, ThingId::Man(1)), from, "{zoom}");
    }
    assert_eq!(first(FAR, ThingId::Group(2)), None);
    assert_eq!(first(FAR, ThingId::Man(99)), None);
    // Who fell, up to where he lies: at his last sample.
    run.kills = vec![(307_000, 1, 0, 0)];
    let all = past(&run, 390_000, FAR, ThingId::Man(1));
    let east = all
        .iter()
        .flat_map(|line| line.points.iter().map(|at| at[0]));
    assert_eq!(east.reduce(f32::max), Some(305.0));
}

#[test]
fn a_jump_breaks_the_line() {
    let mut run = flanking();
    for sample in run.samples.iter_mut().filter(|sample| sample.0 >= 200_000) {
        sample.2[1] += 5000.0;
    }
    let all = past(&run, 300_000, FAR, ThingId::Man(1));
    let north = all
        .iter()
        .flat_map(|line| line.points.iter().map(|at| at[1]));
    assert_eq!(north.reduce(f32::min), Some(5000.0), "only since then");
}

#[test]
fn no_line_goes_to_who_jumped_out_of_a_cluster() {
    let mut run = flanking();
    let jumps = |sample: &&mut (i64, u32, [f32; 2], u32)| sample.1 == 4 && sample.0 >= 205_000;
    for sample in run.samples.iter_mut().filter(jumps) {
        sample.2[0] += 5000.0;
    }
    let all = past(&run, 207_000, FAR, SQUAD);
    assert_eq!(over(&all, 0, 2500.0), Vec::<&Line>::new());
}

/// It comes later than the men, and a server may not make it.
#[test]
fn without_the_table_there_is_no_path() {
    let run = flanking();
    let tables = run.tables_it(|read| read.table != "core.way");
    let scene = Core.scene(&tables, SampleGap::default()).unwrap();
    let settings = Settings::new(&Core.options(&tables), []);
    let t = MissionTime::try_from(300_000).unwrap();
    let now = Now::new(t, FAR, &[SQUAD], &settings);
    assert_eq!(paths(&scene.layers(&now).unwrap()), []);
}
