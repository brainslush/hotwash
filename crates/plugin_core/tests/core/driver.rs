use hotwash_plugin_api::arrow_array::types::{Int64Type, UInt32Type};
use hotwash_plugin_api::{Plugin, Tables};
use hotwash_plugin_core::Core;

use crate::common::Run;

/// Time, vehicle, man.
fn rows(run: &Run) -> Vec<(i64, u32, u32)> {
    let mut tables = Tables::default();
    let made = Core.derive("core.driver", run).unwrap();
    tables.insert("core.driver".into(), vec![made]);
    let table = tables.table("core.driver").unwrap();
    let batch = table.batches().next().unwrap();
    let t = batch.numbers::<Int64Type>("t").unwrap();
    let vehicle = batch.numbers::<UInt32Type>("veh").unwrap();
    let man = batch.numbers::<UInt32Type>("man").unwrap();
    let row = |i| (t.value(i), vehicle.value(i), man.value(i));
    (0..batch.rows()).map(row).collect()
}

#[test]
fn who_drove_last() {
    let crew = |t, vehicle, crew| (t, vehicle, [0.0, 0.0], crew);
    let run = Run {
        vehicle_samples: vec![
            crew(50_000, 7, r#"[[5,"driver"]]"#),
            crew(0, 7, "[]"),
            crew(10_000, 7, r#"[[1,"driver"]]"#),
            // The driver is he who drives, wherever he stands in the list.
            crew(20_000, 7, r#"[[2,"cargo"],[1,"driver"]]"#),
            // A passenger who stays is no driver.
            crew(30_000, 7, r#"[[2,"cargo"]]"#),
            crew(40_000, 7, "[]"),
            // Nobody can drive a static gun: who was in it last counts.
            crew(5000, 8, r#"[[3,"gunner"]]"#),
            crew(15_000, 8, "[]"),
            crew(25_000, 8, r#"[[4,"gunner"]]"#),
            crew(5000, 9, r"[[3,"),
        ],
        ..Run::default()
    };
    let want = [(5000, 8, 3), (10_000, 7, 1), (25_000, 8, 4), (50_000, 7, 5)];
    assert_eq!(rows(&run), want);
}
