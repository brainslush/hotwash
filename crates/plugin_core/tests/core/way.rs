use hotwash_plugin_api::arrow_array::types::{Float32Type, Int64Type, UInt32Type};
use hotwash_plugin_api::arrow_array::{cast::AsArray, RecordBatch};
use hotwash_plugin_api::Plugin;
use hotwash_plugin_core::Core;

use crate::common::Run;

/// Time in s, number, east, and whether the way there is unbroken.
fn way(run: &Run) -> Vec<(i64, u32, f32, bool)> {
    let made: RecordBatch = Core.derive("core.way", run).unwrap();
    let column = |name| made.column_by_name(name).unwrap();
    let (t, id) = (column("t"), column("id"));
    let (x, joined) = (column("x"), column("joined"));
    let row = |i| {
        (
            t.as_primitive::<Int64Type>().value(i) / 1000,
            id.as_primitive::<UInt32Type>().value(i),
            x.as_primitive::<Float32Type>().value(i),
            joined.as_boolean().value(i),
        )
    };
    (0..made.num_rows()).map(row).collect()
}

/// Man 1 walks 1 m/s to the east from second 3 on, a sample each second.
fn walking() -> Run {
    let mut run = Run::two_groups();
    run.men.truncate(1);
    run.samples.clear();
    for (second, x) in (3..=40).zip(3_u8..) {
        run.samples.push((second * 1000, 1, [f32::from(x), 0.0], 0));
    }
    run
}

#[test]
fn the_way_has_everybody_alive_each_ten_seconds() {
    let mut run = walking();
    run.kills = vec![(30_000, 1, 5, 5)];
    assert_eq!(way(&run), [(10, 1, 10.0, false), (20, 1, 20.0, true)]);
    // He drives.
    run.vehicles = vec![(7, "west")];
    for second in (0..=40).step_by(5) {
        let sample = (second * 1000, 7, [500.0, 0.0], r#"[[1,"driver"]]"#);
        run.vehicle_samples.push(sample);
    }
    run.samples.iter_mut().for_each(|sample| sample.3 = 7);
    let mut all = way(&run);
    all.retain(|row| row.0 == 20);
    assert_eq!(all, [(20, 1, 500.0, true), (20, 7, 500.0, true)]);
}

#[test]
fn a_jump_is_not_joined() {
    let mut run = walking();
    for sample in run.samples.iter_mut().filter(|sample| sample.0 >= 25_000) {
        sample.2[0] += 200.0;
    }
    let all = way(&run);
    let joined: Vec<_> = all.iter().map(|row| (row.0, row.3)).collect();
    assert_eq!(joined[1..4], [(20, true), (30, false), (40, true)]);
}
