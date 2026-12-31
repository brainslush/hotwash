//! Joining a treatment the server saw with what the medic's machine tells of it
//! (`docs/format.md`, "Treatments").

use hotwash::treat::{Seen, Told, Treated, Treats, What};
use proptest::prelude::*;

const PATIENT: u32 = 1;
const ANNA: u32 = 2;
const BEN: u32 = 3;

fn seen(t: i64, medic: Option<u32>, what: What, part: Option<&str>) -> Seen {
    Seen {
        t,
        unit: PATIENT,
        medic,
        what,
        item: None,
        part: part.map(Into::into),
    }
}

/// Anna's treatment of three seconds, from machine 5.
fn told(end: i64, what: What, part: &str, done: bool) -> Told {
    Told {
        machine: 5,
        arrived: end + 700,
        start: end - 3000,
        end,
        unit: PATIENT,
        medic: ANNA,
        what,
        item: Some("ACE_item".into()),
        part: Some(part.into()),
        done,
    }
}

/// Time, medic, part, done, whether a machine told it.
type Row = (i64, Option<u32>, Option<String>, bool, bool);

fn rows(rows: Vec<Treated>) -> Vec<Row> {
    rows.into_iter()
        .map(|r| (r.t, r.medic, r.part, r.done, r.from.is_some()))
        .collect()
}

fn row(t: i64, medic: Option<u32>, part: Option<&str>, done: bool, is_told: bool) -> Row {
    (t, medic, part.map(Into::into), done, is_told)
}

/// Name, what the server saw, what the medics' machines told, the rows.
type Case = (&'static str, Vec<Seen>, Vec<Told>, Vec<Row>);

fn check(cases: impl IntoIterator<Item = Case>) {
    for (name, entries, messages, expected) in cases {
        let mut treats = Treats::default();
        for s in entries {
            treats.seen(s);
        }
        for m in messages {
            treats.told(m);
        }
        assert_eq!(rows(treats.ready(6000, true).rows), expected, "{name}");
    }
}

#[test]
fn a_treatment_is_written_once() {
    use What::{Bandage, Cpr, Stitch, Tourniquet};
    let leg = Some("leftleg");
    let anna = Some(ANNA);
    let cases = [
        (
            "nobody tells",
            vec![seen(5400, anna, Bandage, leg)],
            vec![],
            vec![row(5400, anna, leg, true, false)],
        ),
        (
            "both know it",
            vec![seen(5400, anna, Bandage, None)],
            vec![told(5000, Bandage, "leftleg", true)],
            vec![row(5000, anna, leg, true, true)],
        ),
        (
            "it had no effect",
            vec![],
            vec![told(5000, Tourniquet, "leftleg", true)],
            vec![],
        ),
        (
            "broken off",
            vec![],
            vec![told(5000, Bandage, "leftleg", false)],
            vec![row(5000, anna, leg, false, true)],
        ),
        (
            "the heart beat before the end",
            vec![],
            vec![told(5000, Cpr, "body", false)],
            vec![],
        ),
        (
            "stitching broken off after two wounds",
            vec![seen(3000, None, Stitch, leg), seen(4500, None, Stitch, leg)],
            vec![told(5000, Stitch, "leftleg", false)],
            vec![
                row(3000, anna, leg, true, true),
                row(4500, anna, leg, true, true),
            ],
        ),
        (
            "the medic is gone or shares his name",
            vec![seen(5400, None, Bandage, leg)],
            vec![told(5000, Bandage, "leftleg", true)],
            vec![row(5000, anna, leg, true, true)],
        ),
        (
            "another medic",
            vec![seen(5400, Some(BEN), Bandage, leg)],
            vec![told(5000, Bandage, "leftleg", true)],
            vec![row(5400, Some(BEN), leg, true, false)],
        ),
        (
            "another part",
            vec![seen(5400, anna, Bandage, leg)],
            vec![told(5000, Bandage, "rightleg", true)],
            vec![row(5400, anna, leg, true, false)],
        ),
        (
            "two medics at once",
            vec![
                seen(5400, Some(BEN), Bandage, leg),
                seen(5400, anna, Bandage, leg),
            ],
            vec![told(5000, Bandage, "leftleg", true)],
            vec![
                row(5400, Some(BEN), leg, true, false),
                row(5000, anna, leg, true, true),
            ],
        ),
        (
            "four in a row, each seen late",
            (1..=4)
                .map(|i| seen(i * 1000 + 700, anna, Bandage, leg))
                .collect(),
            (1..=4)
                .map(|i| told(i * 1000, Bandage, "leftleg", true))
                .collect(),
            (1..=4)
                .map(|i| row(i * 1000, anna, leg, true, true))
                .collect(),
        ),
    ];
    check(cases);
}

#[test]
fn no_medic_is_better_than_a_wrong_one() {
    use What::{Bandage, Stitch};
    let leg = Some("leftleg");
    let anna = Some(ANNA);
    let cases = [
        (
            "another medic's removal, broken off",
            vec![seen(5400, None, What::TourniquetOff, leg)],
            vec![told(5000, What::TourniquetOff, "leftleg", false)],
            vec![row(5400, None, leg, true, false)],
        ),
        (
            "another medicine",
            vec![Seen {
                item: Some("ACE_other".into()),
                ..seen(5400, None, What::Medicine, None)
            }],
            vec![told(5000, What::Medicine, "leftarm", true)],
            vec![row(5400, None, None, true, false)],
        ),
        (
            "a nameless entry before the medic's own",
            vec![
                seen(5300, None, Bandage, leg),
                seen(5400, anna, Bandage, leg),
            ],
            vec![told(5000, Bandage, "leftleg", true)],
            vec![
                row(5300, None, leg, true, false),
                row(5000, anna, leg, true, true),
            ],
        ),
        (
            "stitched on by another",
            vec![seen(3000, None, Stitch, leg), seen(6500, None, Stitch, leg)],
            vec![
                told(5000, Stitch, "leftleg", false),
                Told {
                    medic: BEN,
                    ..told(9000, Stitch, "leftleg", true)
                },
            ],
            vec![
                row(3000, anna, leg, true, true),
                row(6500, Some(BEN), leg, true, true),
            ],
        ),
        (
            "a time out of this world",
            vec![seen(5400, None, Stitch, leg)],
            vec![Told {
                start: i64::MIN,
                end: i64::MAX,
                ..told(5000, Stitch, "leftleg", true)
            }],
            vec![row(5400, anna, leg, true, true)],
        ),
    ];
    check(cases);
}

#[test]
fn a_message_after_the_decision_adds_no_row() {
    let mut treats = Treats::default();
    treats.seen(seen(5400, Some(ANNA), What::Bandage, None));
    assert_eq!(treats.ready(15_399, false).rows, []);
    assert_eq!(treats.ready(15_400, false).rows.len(), 1);
    treats.told(told(5000, What::Bandage, "leftleg", true));
    let late = treats.ready(30_000, false);
    assert_eq!((late.rows, late.dropped), (vec![], vec![5]));
}

fn what() -> impl Strategy<Value = What> {
    prop_oneof![
        Just(What::Bandage),
        Just(What::Stitch),
        Just(What::Cpr),
        Just(What::TourniquetOff)
    ]
}

fn part() -> impl Strategy<Value = &'static str> {
    prop_oneof![Just("leftleg"), Just("body")]
}

#[derive(Debug, Clone)]
enum Step {
    Seen(Seen),
    Told(Told),
    Ready(i64),
}

fn step() -> impl Strategy<Value = Step> {
    let medic = prop::option::of(2_u32..4);
    prop_oneof![
        (0_i64..40_000, medic, what(), prop::option::of(part()))
            .prop_map(|(t, medic, what, part)| Step::Seen(seen(t, medic, what, part))),
        (0_i64..40_000, what(), part(), any::<bool>())
            .prop_map(|(end, what, part, done)| Step::Told(told(end, what, part, done))),
        (0_i64..60_000).prop_map(Step::Ready),
    ]
}

proptest! {
    #[test]
    fn never_more_rows_than_were_seen_or_broken_off(steps in prop::collection::vec(step(), 0..40)) {
        let mut treats = Treats::default();
        let (mut expected, mut written) = (0, 0);
        for step in steps {
            match step {
                Step::Seen(s) => {
                    expected += 1;
                    treats.seen(s);
                }
                Step::Told(m) => {
                    expected += usize::from(m.what == What::Bandage && !m.done);
                    treats.told(m);
                }
                Step::Ready(now) => written += treats.ready(now, false).rows.len(),
            }
        }
        written += treats.ready(0, true).rows.len();
        prop_assert_eq!(written, expected);
    }
}
