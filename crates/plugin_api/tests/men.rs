//! Who is who.
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]

use std::sync::Arc;

use hotwash_plugin_api::arrow_array::{
    ArrayRef, BooleanArray, Int64Array, RecordBatch, StringArray, UInt32Array,
};
use hotwash_plugin_api::view_core::MissionTime;
use hotwash_plugin_api::{Men, Tables};

/// Dora plays the AI man 4, then Egon takes over from her in one look of the recorder.
fn tables() -> Tables {
    let man: ArrayRef = Arc::new(UInt32Array::from(vec![1, 4]));
    let name: ArrayRef = Arc::new(StringArray::from(vec!["Anna", "Dimitri"]));
    let player: ArrayRef = Arc::new(BooleanArray::from(vec![true, false]));
    let units =
        RecordBatch::try_from_iter([("u", man), ("name", name), ("player", player)]).unwrap();
    let t: ArrayRef = Arc::new(Int64Array::from(vec![30_000, 60_000, 60_000, 90_000]));
    let man: ArrayRef = Arc::new(UInt32Array::from(vec![4, 4, 4, 4]));
    let name: ArrayRef = Arc::new(StringArray::from(vec!["Dora", "Egon", "Dora", "Egon"]));
    let what: ArrayRef = Arc::new(StringArray::from(vec!["take", "take", "leave", "leave"]));
    let columns = [("t", t), ("unit", man), ("name", name), ("op", what)];
    let players = RecordBatch::try_from_iter(columns).unwrap();
    let mut tables = Tables::default();
    tables.insert("core.unit".into(), vec![units]);
    tables.insert("core.player".into(), vec![players]);
    tables
}

#[test]
fn a_man_has_the_name_of_the_player_in_him() {
    let men = Men::of(&tables()).unwrap();
    let t = |ms: i64| MissionTime::try_from(ms).unwrap();
    for (ms, name, player) in [
        (29_999, "Dimitri", None),
        (30_000, "Dora", Some("Dora")),
        (60_000, "Egon", Some("Egon")),
        (90_000, "Dimitri", None),
    ] {
        assert_eq!(men.name(4, t(ms)), Some(name), "at {ms}");
        assert_eq!(men.player(4, t(ms)), player, "at {ms}");
    }
    assert_eq!(men.player(1, t(0)), Some("Anna"));
    assert_eq!(men.name(99, t(0)), None);
}
