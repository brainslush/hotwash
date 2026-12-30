//! Which minutes of a run a moment needs.
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]

use hotwash_plugin_api::view_core::{MissionTime, SampleGap};
use hotwash_plugin_api::{Lead, Load, Need, Read};
use hotwash_web::{Span, Speed, There};

fn minute(n: i64) -> MissionTime {
    MissionTime::try_from(n * 60_000).unwrap()
}

fn read(load: Load) -> Read {
    Read {
        table: "a.b",
        major: 1,
        min_minor: 0,
        need: Need::Must,
        load,
    }
}

/// From minute 1 to minute 9, with a sample every 5 s.
fn span(loads: &[Load]) -> Span {
    let reads: Vec<_> = loads.iter().copied().map(read).collect();
    let gap = SampleGap::from_seconds(5.0).unwrap();
    Span::new(minute(1), minute(9), gap, &reads)
}

#[test]
fn a_scene_needs_the_minute_before() {
    let scene = |loads: &[Load], n| span(loads).minutes(minute(n), "a.b");
    let ms = |ms| Load::Window(Lead::Ms(ms));
    assert_eq!(scene(&[Load::Window(Lead::SampleGap)], 5), 4..=5);
    assert_eq!(scene(&[ms(2000)], 5), 4..=5);
    assert_eq!(scene(&[ms(2000), Load::Whole, ms(61_000)], 5), 3..=5);
    assert_eq!(scene(&[ms(61_000)], 2), 1..=2, "nothing before the run");
    assert_eq!(scene(&[Load::Whole], 5), 5..=5);
    assert_eq!(scene(&[ms(0)], 5), 5..=5);
}

#[test]
fn each_table_has_its_own_lead() {
    let of = |table, ms| Read {
        table,
        ..read(Load::Window(Lead::Ms(ms)))
    };
    let reads = [of("a.shots", 2000), of("a.way", 300_000)];
    let gap = SampleGap::from_seconds(5.0).unwrap();
    let span = Span::new(minute(1), minute(9), gap, &reads);
    assert_eq!(span.minutes(minute(8), "a.shots"), 7..=8);
    assert_eq!(span.minutes(minute(8), "a.way"), 3..=8);
    let mut needed = span.needed(minute(8), Speed::X1, |_| false);
    needed.sort_unstable();
    let shots = needed.iter().filter(|key| key.1 == "a.shots");
    assert!(shots.eq(&[(7, "a.shots"), (8, "a.shots")]));
    assert_eq!(needed.len(), 8);
}

#[test]
fn the_next_minutes_wait_for_the_own() {
    let span = span(&[Load::Window(Lead::SampleGap)]);
    let needed = |n, speed, here: &[u32]| {
        let needed = span.needed(minute(n), speed, |(m, _)| here.contains(&m));
        needed.into_iter().map(|(m, _)| m).collect::<Vec<_>>()
    };
    assert_eq!(needed(5, Speed::X10, &[]), [5, 4]);
    assert_eq!(needed(5, Speed::X10, &[5]), [5, 4]);
    assert_eq!(needed(5, Speed::X10, &[4, 5]), [5, 4, 6, 7]);
    assert_eq!(needed(5, Speed::X1, &[4, 5]), [5, 4, 6, 7]);
    assert_eq!(needed(1, Speed::X60, &[1]), [1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(
        needed(8, Speed::X60, &[7, 8]),
        [8, 7, 9],
        "none after the run"
    );
}

#[test]
fn what_a_plugin_must_have_comes_first() {
    let window = |table, need| Read {
        table,
        need,
        ..read(Load::Window(Lead::SampleGap))
    };
    let whole = read(Load::Whole);
    let men = window("a.men", Need::Must);
    let shots = window("a.shots", Need::May);
    // Another plugin cannot do without it.
    let both = [window("a.crew", Need::May), window("a.crew", Need::Must)];
    let gap = SampleGap::from_seconds(5.0).unwrap();
    let reads = [shots, whole, both[0], men, both[1]];
    let span = Span::new(minute(1), minute(9), gap, &reads);
    let must = [(5, "a.crew"), (5, "a.men"), (4, "a.crew"), (4, "a.men")];
    let may = [(5, "a.shots"), (4, "a.shots")];
    let of = |here: &[(u32, &'static str)]| {
        let is_here = |key| here.contains(&key);
        let there = span.there(minute(5), is_here);
        (there, span.needed(minute(5), Speed::X10, is_here))
    };
    assert_eq!(of(&must[..3]), (There::Nothing, must.to_vec()));
    let own = [&must[..], &may].concat();
    assert_eq!(of(&must), (There::Enough, own.clone()));
    let next = [6, 7].map(|m| [(m, "a.crew"), (m, "a.men"), (m, "a.shots")]);
    let all = [&own[..], &next.concat()].concat();
    assert_eq!(of(&own), (There::All, all));
}
