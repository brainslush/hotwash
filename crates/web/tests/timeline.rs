//! The marks on the timeline.
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]

use hotwash_plugin_api::view_core::MissionTime;
use hotwash_plugin_api::{Mark, Side, Tone};
use hotwash_web::joined_marks;

const WEST: Tone = Tone::Side(Side::West);
const EAST: Tone = Tone::Side(Side::East);

fn time(ms: i64) -> MissionTime {
    MissionTime::try_from(ms).unwrap()
}

/// Marks of a run of 100 s on a timeline 1000 px wide: 100 ms are a pixel.
fn joined(marks: &[(i64, Tone)]) -> Vec<(f64, Tone)> {
    let mark = |&(ms, tone): &(i64, Tone)| Mark { t: time(ms), tone };
    let marks: Vec<_> = marks.iter().map(mark).collect();
    joined_marks(&marks, time(0), time(100_000), 1000.0)
}

#[test]
fn a_mark_stands_at_its_time() {
    let all = joined(&[(100_000, EAST), (50_000, WEST), (0, WEST)]);
    assert_eq!(all, [(0.0, WEST), (0.5, WEST), (1.0, EAST)]);
}

#[test]
fn marks_that_would_touch_are_one() {
    assert_eq!(joined(&[(50_000, WEST), (50_200, WEST)]), [(0.5, WEST)]);
    assert_eq!(
        joined(&[(50_000, WEST), (50_200, EAST)]),
        [(0.5, Tone::Plain)]
    );
    assert_eq!(joined(&[(50_000, WEST), (50_300, EAST)]).len(), 2);
    let chain: Vec<_> = (0..90).map(|i| (i * 100, WEST)).collect();
    assert_eq!(joined(&chain).len(), 30, "one for each 3 px");
}

#[test]
fn a_run_without_length_has_no_marks() {
    let mark = [Mark {
        t: time(5000),
        tone: WEST,
    }];
    assert_eq!(joined_marks(&mark, time(5000), time(5000), 1000.0), []);
    assert_eq!(joined_marks(&mark, time(0), time(9000), 0.0), []);
    assert_eq!(joined_marks(&mark, time(6000), time(9000), 1000.0), []);
    assert_eq!(joined_marks(&mark, time(0), time(4000), 1000.0), []);
}
