use hotwash_plugin_api::arrow_array::types::{Float32Type, Int64Type, UInt32Type};
use hotwash_plugin_api::Tables;

use crate::common::Run;

/// Time, number, vehicle, man, place.
type Row = (i64, u32, bool, u32, [f32; 2]);

fn rows(run: &Run) -> Vec<Row> {
    let mut tables = Tables::default();
    tables.insert("core.fallen".into(), vec![run.fallen()]);
    let batch = tables
        .table("core.fallen")
        .unwrap()
        .batches()
        .next()
        .unwrap();
    let t = batch.numbers::<Int64Type>("t").unwrap();
    let id = batch.numbers::<UInt32Type>("id").unwrap();
    let vehicle = batch.flags("vehicle").unwrap();
    let man = batch.numbers::<UInt32Type>("man").unwrap();
    let x = batch.numbers::<Float32Type>("x").unwrap();
    let y = batch.numbers::<Float32Type>("y").unwrap();
    batch.numbers::<Float32Type>("h").unwrap();
    let row = |i| {
        let place = [x.value(i), y.value(i)];
        (
            t.value(i),
            id.value(i),
            vehicle.value(i),
            man.value(i),
            place,
        )
    };
    (0..batch.rows()).map(row).collect()
}

#[test]
fn a_man_lies_where_he_was_when_first_killed() {
    let run = Run {
        men: vec![(5, 1, "east", "Egon", false)],
        samples: vec![
            (80_000, 5, [10.0, 20.0], 0),
            (90_000, 5, [12.0, 20.0], 0),
            (92_000, 5, [99.0, 99.0], 0),
        ],
        kills: vec![(95_000, 5, 0, 0), (90_000, 5, 1, 1), (90_000, 0, 1, 1)],
        ..Run::default()
    };
    assert_eq!(rows(&run), [(90_000, 5, false, 5, [12.0, 20.0])]);
}

#[test]
fn a_wreck_keeps_the_first_man_of_its_last_crew() {
    let run = Run {
        vehicles: vec![(7, "east"), (8, "west"), (9, "west")],
        vehicle_samples: vec![
            (100_000, 7, [30.0, 50.0], r#"[[3,"driver"],[4,"cargo"]]"#),
            (140_000, 7, [40.0, 50.0], "[]"),
            (140_000, 8, [60.0, 50.0], "[]"),
        ],
        // Nobody knows where 9 was.
        kills: vec![(150_000, 7, 0, 0), (160_000, 8, 0, 0), (170_000, 9, 0, 0)],
        ..Run::default()
    };
    let want = [
        (150_000, 7, true, 3, [40.0, 50.0]),
        (160_000, 8, true, 0, [60.0, 50.0]),
    ];
    assert_eq!(rows(&run), want);
}

#[test]
fn a_run_without_kills_has_a_table_without_rows() {
    assert_eq!(rows(&Run::two_groups()), []);
}
