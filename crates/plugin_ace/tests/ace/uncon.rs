//! Who is unconscious, and when.

use std::collections::BTreeMap;

use hotwash_format::Version;
use hotwash_plugin_ace::Ace;
use hotwash_plugin_api::view_core::{MissionTime, SampleGap};
use hotwash_plugin_api::{
    activate, Fact, Now, Off, Plugin, RunTables, Settings, State, SymbolBook, Tables, ThingId,
};

use crate::common::Run;

/// Man 2 is out from 100 to 130 s and again after an hour. Man 6 is out from 110 s and killed at 120 s; ACE
/// says of the dead man at 125 s that he is out.
fn run() -> Tables {
    let run = Run {
        // ACE says it again at 105 s; that is no new beginning.
        out: vec![
            (100_000, 2, true),
            (105_000, 2, true),
            (110_000, 6, true),
            (125_000, 6, true),
            (130_000, 2, false),
            (3_661_000, 2, true),
        ],
        kills: vec![(120_000, 6, 0)],
        ..Run::default()
    };
    run.tables()
}

/// Who is out at a time, and what is told about him.
fn out(ms: i64) -> Vec<(ThingId, Vec<String>)> {
    let scene = Ace.scene(&run(), SampleGap::default()).unwrap();
    let settings = Settings::default();
    let now = Now::new(MissionTime::try_from(ms).unwrap(), 1.0, &[], &settings);
    let told = |thing| {
        let picked = [thing];
        let facts = scene.about(&Now::new(now.t(), 1.0, &picked, &settings));
        let facts = facts.iter().map(|f| format!("{}: {}", f.label, f.text));
        facts.collect()
    };
    let changes = scene.changes(&now);
    assert!(changes.iter().all(|c| c
        .symbol
        .is_some_and(|(state, _)| state == State::Unconscious)));
    changes.iter().map(|c| (c.thing, told(c.thing))).collect()
}

#[test]
fn a_man_is_out_until_he_wakes_or_dies() {
    let (two, six) = (ThingId::Man(2), ThingId::Man(6));
    for (ms, want) in [
        (99_999, &[][..]),
        (100_000, &[(two, "01:40")]),
        (110_000, &[(two, "01:40"), (six, "01:50")]),
        (119_999, &[(two, "01:40"), (six, "01:50")]),
        (120_000, &[(two, "01:40")]),
        (129_999, &[(two, "01:40")]),
        (130_000, &[]),
        (3_661_000, &[(two, "1:01:01")]),
    ] {
        let told = |since| vec![format!("Unconscious since: {since}")];
        let want: Vec<_> = want.iter().map(|(man, t)| (*man, told(t))).collect();
        assert_eq!(out(ms), want, "at {ms}");
    }
    let scene = Ace.scene(&run(), SampleGap::default()).unwrap();
    let settings = Settings::default();
    let told = |ms, picked: &[ThingId]| {
        let t = MissionTime::try_from(ms).unwrap();
        scene.about(&Now::new(t, 1.0, picked, &settings)).len()
    };
    assert_eq!(told(130_000, &[two]), 0);
    assert_eq!(told(110_000, &[two, six]), 0, "of several it says nothing");
    let t = MissionTime::try_from(110_000).unwrap();
    let card = |thing| scene.brief(&Now::new(t, 1.0, &[two], &settings), thing);
    let since = |fact: &Fact| format!("{}: {}", fact.label, fact.text);
    let six: Vec<_> = card(six).iter().map(since).collect();
    assert_eq!(
        six,
        ["Unconscious since: 01:50"],
        "also of who is not picked"
    );
    assert_eq!(card(ThingId::Man(1)), []);
}

#[test]
fn without_ace_it_is_off_and_says_why() {
    let core = BTreeMap::from([("core".to_owned(), Version { major: 1, minor: 0 })]);
    let run = RunTables::new(["core.kill".to_owned()], &core);
    let why = Off::Missing { table: "ace.uncon" };
    assert_eq!(activate(&Ace, &run), Err(why));
}

#[test]
fn its_symbols_are_valid_ones() {
    let (book, errors) = SymbolBook::new(&[&Ace]);
    assert_eq!((book.shapes().len(), errors), (3, vec![]));
}
