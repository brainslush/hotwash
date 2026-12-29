//! Rows of any table as texts, a page at a time.
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]

use std::sync::Arc;

use arrow_array::types::{Float32Type, UInt32Type};
use arrow_array::{
    ArrayRef, BooleanArray, Float32Array, Float64Array, Int64Array, ListArray, RecordBatch,
    StringArray, UInt32Array,
};
use hotwash_web::TablePage;

fn numbers(from: i64, to: i64) -> RecordBatch {
    let n: ArrayRef = Arc::new(Int64Array::from_iter_values(from..to));
    RecordBatch::try_from_iter([("n", n)]).unwrap()
}

#[test]
fn a_page_has_100_rows() {
    let batches = [numbers(0, 120), numbers(120, 250)];
    for (asked, page, from, to) in [
        (0, 0, 0, 100),
        (1, 1, 100, 200),
        (2, 2, 200, 250),
        (9, 2, 200, 250),
    ] {
        let shown = TablePage::new(&batches, asked);
        let place = (shown.page(), shown.pages(), shown.all_rows());
        assert_eq!(place, (page, 3, 250));
        let want: Vec<_> = (from..to).map(|n| vec![Some(n.to_string())]).collect();
        assert_eq!(shown.rows(), want, "page {asked}");
    }
    let empty = TablePage::new(&[numbers(0, 0)], 3);
    assert_eq!((empty.page(), empty.pages(), empty.all_rows()), (0, 1, 0));
    assert_eq!(empty.columns(), ["n"]);
}

#[test]
fn every_type_of_the_format_has_a_text() {
    let floats = [Some([Some(1.5), Some(-2.0)]), None];
    let ids = [Some([Some(7), Some(8)]), None];
    let columns: Vec<(&str, ArrayRef, &str)> = vec![
        (
            "I64",
            Arc::new(Int64Array::from(vec![Some(-61_000), None])),
            "-61000",
        ),
        (
            "U32",
            Arc::new(UInt32Array::from(vec![Some(4_000_000_000), None])),
            "4000000000",
        ),
        (
            "F32",
            Arc::new(Float32Array::from(vec![Some(0.1), None])),
            "0.1",
        ),
        (
            "F64",
            Arc::new(Float64Array::from(vec![Some(1234.5), None])),
            "1234.5",
        ),
        (
            "Bool",
            Arc::new(BooleanArray::from(vec![Some(true), None])),
            "true",
        ),
        (
            "Str",
            Arc::new(StringArray::from(vec![Some("Björn"), None])),
            "Björn",
        ),
        (
            "ListF32",
            Arc::new(ListArray::from_iter_primitive::<Float32Type, _, _>(floats)),
            "1.5, -2",
        ),
        (
            "ListU32",
            Arc::new(ListArray::from_iter_primitive::<UInt32Type, _, _>(ids)),
            "7, 8",
        ),
        (
            "Json",
            Arc::new(StringArray::from(vec![Some("[[1,\"driver\"]]"), None])),
            "[[1,\"driver\"]]",
        ),
    ];
    for (ty, column, want) in columns {
        let batch = RecordBatch::try_from_iter_with_nullable([(ty, column, true)]).unwrap();
        let page = TablePage::new(&[batch], 0);
        let rows = [vec![Some(want.to_owned())], vec![None]];
        assert_eq!(page.rows(), rows, "{ty}");
    }
}
