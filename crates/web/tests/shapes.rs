//! The map's shapes, read from replies made as the server makes them (`docs/api.md`).
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]

use std::sync::Arc;

use arrow_array::types::{Float32Type, UInt32Type};
use arrow_array::{ArrayRef, BooleanArray, Float32Array, ListArray, RecordBatch, StringArray};
use arrow_ipc::writer::StreamWriter;
use hotwash_web::{ShapeKind, Shapes, ShapesError};

type Row<'a> = (&'a str, bool, &'a str, &'a [f32], &'a [u32]);

const HOUSE: Row = ("building", true, "", &[0.0, 0.0, 9.0, 0.0, 9.0, 9.0], &[0]);
const LARGE: Row = ("rock", true, "", &[50.0, 0.0, 70.0, 0.0, 60.0, 9.0], &[0]);
const EXACT: Row = ("rock", true, "", &[51.0, 0.0, 69.0, 1.0, 60.0, 9.0], &[0]);
const ROAD: Row = ("road", false, "", &[0.0, 5.0, 9.0, 5.0], &[]);

fn columns(rows: &[Row]) -> Vec<(&'static str, ArrayRef)> {
    let text =
        |of: fn(&Row) -> String| Arc::new(StringArray::from_iter_values(rows.iter().map(of)));
    let points = rows.iter().map(|r| Some(r.3.iter().copied().map(Some)));
    let rings = rows.iter().map(|r| Some(r.4.iter().copied().map(Some)));
    vec![
        ("kind", text(|r| r.0.into())),
        (
            "whole",
            Arc::new(BooleanArray::from_iter(rows.iter().map(|r| Some(r.1)))),
        ),
        ("class", text(|_| "main".into())),
        ("width", Arc::new(Float32Array::from(vec![4.0; rows.len()]))),
        ("name", text(|r| r.2.into())),
        (
            "points",
            Arc::new(ListArray::from_iter_primitive::<Float32Type, _, _>(points)),
        ),
        (
            "rings",
            Arc::new(ListArray::from_iter_primitive::<UInt32Type, _, _>(rings)),
        ),
    ]
}

fn stream(columns: Vec<(&'static str, ArrayRef)>) -> Vec<u8> {
    let batch = RecordBatch::try_from_iter(columns).unwrap();
    let mut out = StreamWriter::try_new(Vec::new(), &batch.schema()).unwrap();
    out.write(&batch).unwrap();
    out.into_inner().unwrap()
}

fn piece(rows: &[Row]) -> Shapes {
    Shapes::parse(&stream(columns(rows))).unwrap()
}

#[test]
fn shapes_are_read_from_the_servers_reply() {
    let hole: Row = (
        "forest",
        false,
        "",
        &[0.0, 0.0, 9.0, 0.0, 9.0, 9.0, 5.0, 2.0, 7.0, 4.0, 6.0, 4.0],
        &[0, 3],
    );
    let place: Row = ("place", true, "Müllerhöhe", &[7.0, 8.0], &[]);
    let newer: Row = ("lamp", true, "", &[1.0, 2.0], &[]);
    let read = piece(&[hole, newer, place]);
    let [forest, place] = read.all() else {
        panic!("want two shapes, got {read:?}");
    };
    assert_eq!((forest.kind, forest.whole), (ShapeKind::Forest, false));
    assert_eq!(
        (forest.points[3], &forest.rings[..]),
        ([5.0, 2.0], &[0, 3][..])
    );
    assert_eq!((forest.width_m, &*forest.class), (4.0, "main"));
    assert_eq!(
        (&*place.name, &place.points[..]),
        ("Müllerhöhe", &[[7.0, 8.0]][..])
    );

    for missing in ["kind", "whole", "class", "width", "name", "points", "rings"] {
        let mut without = columns(&[ROAD]);
        without.retain(|(name, _)| *name != missing);
        let error = Shapes::parse(&stream(without)).unwrap_err();
        assert!(
            matches!(error, ShapesError::Column(name) if name == missing),
            "{error}"
        );
    }
    for (points, rings) in [
        (&[1.0, 2.0, 3.0][..], &[][..]),
        (&[], &[]),
        (&[1.0, f32::NAN], &[]),
        (&[0.0, 0.0, 9.0, 0.0, 9.0, 9.0], &[1]),
        (&[0.0, 0.0, 9.0, 0.0, 9.0, 9.0], &[0, 2]),
        (&[0.0, 0.0, 9.0, 0.0, 9.0, 9.0], &[0, 9]),
    ] {
        let bad: Row = ("water", false, "", points, rings);
        let error = Shapes::parse(&stream(columns(&[bad]))).unwrap_err();
        assert!(
            matches!(error, ShapesError::Points),
            "{points:?} {rings:?}: {error}"
        );
    }
    assert!(Shapes::parse(b"no stream").is_err());
}

#[test]
fn joined_pieces_have_a_whole_shape_once_and_one_kind_of_rocks() {
    let pieces = [piece(&[HOUSE, ROAD, LARGE]), piece(&[HOUSE, ROAD])];
    let kinds = |shapes: &Shapes| shapes.all().iter().map(|s| s.kind).collect::<Vec<_>>();
    let joined = Shapes::join(&pieces, None);
    let (house, road, rock) = (ShapeKind::Building, ShapeKind::Road, ShapeKind::Rock);
    assert_eq!(kinds(&joined), [house, road, rock, road]);

    let two: [Row; 2] = [
        ("place", true, "Old mill", &[7.0, 8.0], &[]),
        ("place", true, "Bay", &[7.0, 8.0], &[]),
    ];
    assert_eq!(kinds(&Shapes::join(&[piece(&two)], None)).len(), 2);

    let exact = [piece(&[EXACT]), piece(&[EXACT])];
    let joined = Shapes::join(&pieces, Some(exact.iter().collect()));
    assert_eq!(kinds(&joined), [house, road, road, rock]);
    assert_eq!(joined.all()[3], exact[0].all()[0]);
}
