//! A whole viewer plugin on a made-up table; `docs/plugins.md` shows it.
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]

use std::sync::Arc;

use hotwash_plugin_api::arrow_array::types::{Float32Type, Int64Type};
use hotwash_plugin_api::arrow_array::{ArrayRef, Float32Array, Int64Array, ListArray, RecordBatch};
use hotwash_plugin_api::view_core::{MissionTime, SampleGap};
use hotwash_plugin_api::{
    Layer, LayerError, Lead, Lines, Load, Need, Plugin, Points, Read, Scene, TableError, Tables,
};

/// Shows each ping for two seconds.
struct Pings;

const SHOWN_MS: u32 = 2000;

impl Plugin for Pings {
    fn name(&self) -> &'static str {
        "demo"
    }

    fn reads(&self) -> &'static [Read] {
        &[
            Read {
                table: "demo.ping",
                major: 1,
                min_minor: 0,
                need: Need::Must,
                load: Load::Window(Lead::Ms(SHOWN_MS)),
            },
            Read {
                table: "demo.per_minute",
                major: 1,
                min_minor: 0,
                need: Need::May,
                load: Load::Whole,
            },
        ]
    }

    fn derived(&self) -> &'static [&'static str] {
        &["demo.per_minute"]
    }

    fn scene(&self, tables: &Tables, _: SampleGap) -> Result<Box<dyn Scene>, TableError> {
        let mut pings = Vec::new();
        for batch in tables.table("demo.ping")?.batches() {
            let t = batch.numbers::<Int64Type>("t")?;
            let x = batch.numbers::<Float32Type>("x")?;
            let y = batch.numbers::<Float32Type>("y")?;
            pings.extend((0..batch.rows()).map(|i| (t.value(i), [x.value(i), y.value(i), 0.0])));
        }
        Ok(Box::new(PingScene { pings }))
    }

    #[cfg(target_arch = "wasm32")]
    fn panel(
        &self,
        _whole: &Tables,
        t: leptos::prelude::ReadSignal<MissionTime>,
    ) -> Option<leptos::prelude::AnyView> {
        use leptos::prelude::*;
        Some(view! { <p>"Second " {move || t.get().ms() / 1000}</p> }.into_any())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn derive(
        &self,
        table: &str,
        run: &dyn hotwash_plugin_api::RunRead,
    ) -> Result<RecordBatch, hotwash_plugin_api::DeriveError> {
        use hotwash_plugin_api::DeriveError;
        let mut minutes: Vec<i64> = Vec::new();
        let mut pings = Tables::default();
        pings.insert("demo.ping".into(), run.columns("demo.ping", &["t"])?);
        for batch in pings.table("demo.ping")?.batches() {
            for t in batch.numbers::<Int64Type>("t")?.values() {
                let minute =
                    usize::try_from(t / 60_000).map_err(|e| DeriveError::failed(table, e))?;
                if minutes.len() <= minute {
                    minutes.resize(minute + 1, 0);
                }
                minutes[minute] += 1;
            }
        }
        let count: ArrayRef = Arc::new(Int64Array::from(minutes));
        RecordBatch::try_from_iter([("pings", count)]).map_err(|e| DeriveError::failed(table, e))
    }
}

/// One window's pings: when and where.
struct PingScene {
    pings: Vec<(i64, [f32; 3])>,
}

impl Scene for PingScene {
    fn layers(&self, t: MissionTime) -> Vec<Layer> {
        let shown = self
            .pings
            .iter()
            .filter(|(at, _)| (0..i64::from(SHOWN_MS)).contains(&(t.ms() - at)));
        let places: Vec<[f32; 3]> = shown.map(|(_, place)| *place).collect();
        let colours = vec![[255, 200, 40, 255]; places.len()];
        Points::new("pings", places, colours, 5.0)
            .map(Layer::Points)
            .into_iter()
            .collect()
    }
}

/// Pings at 1 s, 2.5 s and 61 s.
fn pings() -> RecordBatch {
    let t: ArrayRef = Arc::new(Int64Array::from(vec![1000, 2500, 61_000]));
    let x: ArrayRef = Arc::new(Float32Array::from(vec![1.0, 2.0, 3.0]));
    let y: ArrayRef = Arc::new(Float32Array::from(vec![10.0, 20.0, 30.0]));
    RecordBatch::try_from_iter([("t", t), ("x", x), ("y", y)]).unwrap()
}

fn tables(batches: Vec<RecordBatch>) -> Tables {
    let mut tables = Tables::default();
    tables.insert("demo.ping".into(), batches);
    tables
}

/// The places drawn at `ms`.
fn drawn(tables: &Tables, ms: i64) -> Vec<[f32; 3]> {
    let scene = Pings.scene(tables, SampleGap::default()).unwrap();
    let layers = scene.layers(MissionTime::try_from(ms).unwrap());
    let [Layer::Points(points)] = &layers[..] else {
        panic!("want one points layer, got {layers:?}");
    };
    points.places().to_vec()
}

#[test]
fn the_doc_shows_this_example() {
    let source = include_str!("example_plugin.rs");
    let doc = include_str!("../../../docs/plugins.md");
    let start = source.find("/// Shows each ping").unwrap();
    let end = source.find("/// Pings at 1 s").unwrap();
    assert!(
        doc.contains(source[start..end].trim()),
        "docs/plugins.md, Example: copy it from this file"
    );
}

#[test]
fn a_scene_draws_what_is_there_at_the_time() {
    let tables = tables(vec![pings()]);
    assert_eq!(drawn(&tables, 999), Vec::<[f32; 3]>::new());
    assert_eq!(
        drawn(&tables, 2600),
        vec![[1.0, 10.0, 0.0], [2.0, 20.0, 0.0]]
    );
    assert_eq!(drawn(&tables, 3000), vec![[2.0, 20.0, 0.0]]);
}

#[test]
fn an_empty_table_draws_nothing() {
    assert_eq!(drawn(&tables(vec![]), 1000), Vec::<[f32; 3]>::new());
}

#[test]
fn a_missing_column_or_another_type_is_an_error() {
    let x: ArrayRef = Arc::new(Int64Array::from(vec![1]));
    let t = x.clone();
    let batch = RecordBatch::try_from_iter([("t", t), ("x", x)]).unwrap();
    let tables = tables(vec![batch]);
    let batch = tables.table("demo.ping").unwrap().batches().next().unwrap();
    for column in ["x", "y"] {
        assert_eq!(
            batch.numbers::<Float32Type>(column).unwrap_err(),
            TableError::Column {
                table: "demo.ping".into(),
                column: column.into()
            }
        );
    }
}

#[test]
fn a_list_column_gives_each_rows_numbers() {
    let outline = [Some([Some(1.0), Some(2.0)]), Some([Some(3.0), Some(4.0)])];
    let poly: ArrayRef = Arc::new(ListArray::from_iter_primitive::<Float32Type, _, _>(outline));
    let batch = RecordBatch::try_from_iter([("poly", poly)]).unwrap();
    let tables = tables(vec![batch]);
    let batch = tables.table("demo.ping").unwrap().batches().next().unwrap();
    let second = batch.lists("poly").unwrap().value(1);
    let want: ArrayRef = Arc::new(Float32Array::from(vec![3.0, 4.0]));
    assert_eq!(&second, &want);
}

#[test]
fn points_and_lines_refuse_lists_of_different_length() {
    let place = [0.0; 3];
    let points = Points::new("p", vec![place], vec![], 1.0);
    assert_eq!(points.unwrap_err(), LayerError { id: "p" });
    let lines = Lines::new("l", vec![place], vec![], [0; 4]);
    assert_eq!(lines.unwrap_err(), LayerError { id: "l" });
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_derived_table_comes_from_the_runs_columns() {
    struct Run;
    impl hotwash_plugin_api::RunRead for Run {
        fn columns(
            &self,
            table: &str,
            columns: &[&str],
        ) -> Result<Vec<RecordBatch>, hotwash_plugin_api::DeriveError> {
            assert_eq!((table, columns), ("demo.ping", &["t"][..]));
            Ok(vec![pings()])
        }
    }
    let batch = Pings.derive("demo.per_minute", &Run).unwrap();
    let mut derived = Tables::default();
    derived.insert("demo.per_minute".into(), vec![batch]);
    let batch = derived
        .table("demo.per_minute")
        .unwrap()
        .batches()
        .next()
        .unwrap();
    assert_eq!(
        batch.numbers::<Int64Type>("pings").unwrap().values()[..],
        [2, 1]
    );
}
