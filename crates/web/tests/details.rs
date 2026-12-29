//! A run's details, read from the server's reply (`docs/api.md`).
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]

use hotwash_plugin_api::view_core::SampleGap;
use hotwash_web::{RunDetails, RunSummary, TableInfo};
use proptest::prelude::*;

/// The example of the contract for one run.
fn example() -> &'static str {
    example_of("## One run")
}

fn example_of(heading: &str) -> &'static str {
    let doc = include_str!("../../../docs/api.md");
    let part = doc.split(heading).nth(1).unwrap();
    let json = part.split("```json\n").nth(1).unwrap();
    json.split("```").next().unwrap()
}

#[test]
fn the_documented_details_are_read() {
    let run = RunDetails::parse(example()).unwrap();
    assert_eq!(run.run(), "demo_night-20261120-190312");
    assert_eq!((run.world(), run.world_version()), ("VR", None));
    assert_eq!(run.mission(), "demo_night");
    assert_eq!(run.started_utc(), "2026-11-20T19:03:12Z");
    assert_eq!((run.t0().ms(), run.end().ms()), (90_000, 240_000));
    assert_eq!(run.gap(), SampleGap::from_seconds(5.0).unwrap());
    let core = run.plugins().iter().next().unwrap();
    assert_eq!((&**core.0, core.1.to_string()), ("core", "1.0".to_owned()));
    let table = |name: &str, rows, derived| TableInfo {
        name: name.to_owned(),
        rows,
        derived,
    };
    assert_eq!(run.tables().len(), 5);
    assert_eq!(run.tables()[3], table("core.player", Some(6), false));
    assert_eq!(run.tables()[4], table("viewer.count", None, true));
    assert_eq!(run.rev(), "9f2c61d07ab3");
}

#[test]
fn the_run_list_is_read() {
    let runs = RunSummary::parse_list(example_of("## Runs")).unwrap();
    let [run] = &runs[..] else {
        panic!("{runs:?}");
    };
    assert_eq!(run.run(), "demo_night-20261120-190312");
    assert_eq!((run.mission(), run.world()), ("demo_night", "VR"));
    assert_eq!(run.started_utc(), "2026-11-20T19:03:12Z");
    assert_eq!(run.length().ms(), 150_000);
    let negative = example_of("## Runs").replace("150000", "-1");
    assert!(RunSummary::parse_list(&negative).is_err());
}

#[test]
fn details_that_make_no_sense_are_refused() {
    for (right, wrong) in [
        ("\"gap_s\": 5.0", "\"gap_s\": 0"),
        ("\"end\": 240000", "\"end\": 89999"),
        ("\"t0\": 90000", "\"t0\": -1"),
        ("\"version\": \"1.0\"", "\"version\": \"one\""),
        ("\"rev\": \"9f2c61d07ab3\"", "\"rev\": null"),
        ("{", ""),
    ] {
        let json = example().replacen(right, wrong, 1);
        assert_ne!(json, example(), "{right} is not in the example");
        assert!(RunDetails::parse(&json).is_err(), "{wrong}");
    }
}

proptest! {
    #[test]
    fn no_reply_makes_it_panic(cut in 0..700_usize, put in "\\PC{0,8}") {
        let mut json = example().to_owned();
        let at = (0..=cut.min(json.len())).rev().find(|at| json.is_char_boundary(*at));
        json.insert_str(at.unwrap(), &put);
        let _ = RunDetails::parse(&json);
    }
}
