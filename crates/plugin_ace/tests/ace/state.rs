//! How a man is at a moment, and what of it is on the map and the timeline.

use hotwash_plugin_ace::{Ace, Story};
use hotwash_plugin_api::view_core::SampleGap;
use hotwash_plugin_api::{Now, Plugin, Settings, State, SymbolName, ThingId, Tone};

use crate::common::{t, Body, Run};

const WELL: Body = (0, 2, 0.0, false, [0; 4]);

fn now(run: &Run, ms: i64) -> String {
    Story::of(&run.tables()).unwrap().now(2, t(ms))
}

fn with(body: Body) -> Run {
    Run {
        bodies: Some(vec![(9000, 2, 0.9, true, [63; 4]), body]),
        ..Run::default()
    }
}

#[test]
fn what_he_has_now() {
    for (body, want) in [
        (WELL, "well"),
        ((0, 2, 0.04, false, [0; 4]), "bleeding slowly"),
        ((0, 2, 0.05, false, [0; 4]), "bleeding moderately"),
        ((0, 2, 0.25, false, [0; 4]), "bleeding heavily"),
        ((0, 2, 0.5, false, [0; 4]), "bleeding massively"),
        (
            (0, 2, 0.0, false, [0, 0, 0, 1]),
            "open wounds, not bleeding",
        ),
        (
            (0, 2, 0.3, true, [0b01_0100, 0b10_0000, 0b10_1000, 2]),
            "cardiac arrest, bleeding heavily, tourniquet on the left arm and left leg, \
             broken right leg, splint on the right arm and right leg",
        ),
    ] {
        assert_eq!(now(&with(body), 5000), want, "{body:?}");
    }
    let mut run = with((2000, 2, 0.3, false, [0; 4]));
    assert_eq!(now(&run, 1999), "well", "nothing said of him yet");
    run.out = vec![(3000, 2, true)];
    assert_eq!(now(&run, 3000), "unconscious, bleeding heavily");
    run.kills = vec![(4000, 2, 4)];
    assert_eq!(now(&run, 4000), "dead");
}

#[test]
fn of_a_run_without_his_state_it_says_only_whether_he_is_awake() {
    let run = Run {
        out: vec![(3000, 2, true)],
        ..Run::default()
    };
    assert_eq!(now(&run, 2999), "awake");
    assert_eq!(now(&run, 3000), "unconscious");
}

#[test]
fn who_has_lost_blood_is_not_well() {
    for (blood, want) in [(6.0, "well"), (5.9, "awake"), (5.0, "low blood")] {
        let mut run = with(WELL);
        run.vitals = vec![(1000, 2, [blood, 80.0, 80.0, 120.0, 0.0], None)];
        assert_eq!(now(&run, 5000), want, "{blood} l");
        run.out = vec![(3000, 2, true)];
        let is_low = want == "low blood";
        let out = ["unconscious", "unconscious, low blood"][usize::from(is_low)];
        assert_eq!(now(&run, 5000), out, "{blood} l");
    }
}

#[test]
fn vitals_are_told_while_they_are_fresh() {
    let mut run = Run {
        vitals: vec![
            (100_000, 2, [4.06, 118.4, 60.0, 95.0, 0.5], None),
            (200_000, 2, [5.0, 80.0, 80.0, 120.0, 0.0], Some(91.0)),
        ],
        bodies: Some(Vec::new()),
        ..Run::default()
    };
    let vitals = |run: &Run, ms| Story::of(&run.tables()).unwrap().vitals(2, t(ms));
    let old = "Blood 4.1 l, pulse 118, 95/60 (40 s ago)";
    assert_eq!(vitals(&run, 99_999), None);
    assert_eq!(vitals(&run, 140_000).as_deref(), Some(old));
    assert_eq!(vitals(&run, 140_001), None);
    let new = "Blood 5.0 l, pulse 80, 120/80, oxygen 91 % (1 s ago)";
    assert_eq!(vitals(&run, 201_999).as_deref(), Some(new));
    run.kills = vec![(201_000, 2, 4)];
    assert_eq!(vitals(&run, 201_999), None);
}

/// A man, his signs, and whether he lies.
type Beside = (ThingId, Vec<(SymbolName, Tone)>, bool);

fn signs(run: &Run, ms: i64, chosen: &str) -> Vec<Beside> {
    let tables = run.tables();
    let scene = Ace.scene(&tables, SampleGap::default()).unwrap();
    let settings = Settings::new(&Ace.options(&tables), [("signs", chosen)]);
    let changes = scene.changes(&Now::new(t(ms), 1.0, &[], &settings));
    let change = |change: hotwash_plugin_api::Change| {
        let lies = matches!(change.symbol, Some((State::Unconscious, _)));
        (change.thing, change.signs, lies)
    };
    changes.into_iter().map(change).collect()
}

#[test]
fn a_man_who_bleeds_or_is_in_cardiac_arrest_has_a_sign() {
    let run = Run {
        bodies: Some(vec![
            (1000, 1, 0.0, false, [0, 0, 0, 1]),
            (1000, 2, 0.1, false, [0; 4]),
            (2000, 2, 0.1, true, [0; 4]),
            (1000, 3, 0.1, false, [0; 4]),
        ]),
        out: vec![(2000, 2, true)],
        kills: vec![(1500, 3, 4)],
        ..Run::default()
    };
    let (two, three) = (ThingId::Man(2), ThingId::Man(3));
    let bleeds = (SymbolName::new("ace.bleeding"), Tone::Warning);
    let arrest = (SymbolName::new("ace.arrest"), Tone::Bad);
    let first = [(two, vec![bleeds], false), (three, vec![bleeds], false)];
    // Without a word in the address they are on.
    assert_eq!(signs(&run, 1000, ""), first);
    assert_eq!(signs(&run, 1000, "off"), []);
    assert_eq!(signs(&run, 2000, ""), [(two, vec![arrest, bleeds], true)]);
    assert_eq!(signs(&run, 2000, "off"), [(two, vec![], true)]);
}

#[test]
fn the_card_tells_what_is_worst() {
    let run = Run {
        bodies: Some(vec![
            (1000, 2, 0.1, true, [0; 4]),
            (62_000, 2, 0.3, true, [0; 4]),
        ]),
        out: vec![(1000, 2, true)],
        ..Run::default()
    };
    let scene = Ace.scene(&run.tables(), SampleGap::default()).unwrap();
    let settings = Settings::default();
    let card = scene.brief(&Now::new(t(70_000), 1.0, &[], &settings), ThingId::Man(2));
    let card: Vec<String> = card
        .iter()
        .map(|f| format!("{}: {}", f.label, f.text))
        .collect();
    let want = [
        "Unconscious since: 00:01",
        "Cardiac arrest: since 00:01",
        "Bleeding: heavily",
    ];
    assert_eq!(card, want);
}

#[test]
fn a_player_who_goes_down_is_marked_on_the_timeline() {
    let run = Run {
        out: vec![
            (10_000, 2, true),
            // ACE says it again.
            (11_000, 2, true),
            (12_000, 3, true),
            // Dora plays him from 30 s on.
            (20_000, 4, true),
            (25_000, 4, false),
            (40_000, 4, true),
        ],
        ..Run::default()
    };
    let marks = Ace.marks(&run.tables()).unwrap();
    let marks: Vec<_> = marks.iter().map(|mark| (mark.t.ms(), mark.tone)).collect();
    assert_eq!(marks, [(10_000, Tone::Warning), (40_000, Tone::Warning)]);
}
