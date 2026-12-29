//! The marks on the timeline.

use hotwash_plugin_api::view_core::MissionTime;
use hotwash_plugin_api::{Mark, Tone};

/// Marks closer than this would touch.
const APART_PX: f64 = 3.0;

/// Where on the timeline the marks stand, from 0 to 1, the first one first.
///
/// Marks that would touch are one, at the place of the first; it is [`Tone::Plain`] if their
/// tones differ. Marks outside the run are left out.
#[must_use]
pub fn joined_marks(
    marks: &[Mark],
    t0: MissionTime,
    end: MissionTime,
    width_px: f64,
) -> Vec<(f64, Tone)> {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a mission is no 285 000 years long"
    )]
    let since = |t: MissionTime| (t.ms() - t0.ms()) as f64;
    if end <= t0 || width_px <= 0.0 {
        return Vec::new();
    }
    let inside = marks.iter().filter(|mark| (t0..=end).contains(&mark.t));
    let mut inside: Vec<&Mark> = inside.collect();
    inside.sort_by_key(|mark| mark.t);
    let mut joined: Vec<(f64, Tone)> = Vec::new();
    for mark in inside {
        let at = since(mark.t) / since(end);
        match joined.last_mut() {
            // Measured from the first of them, so that a long row does not become one mark.
            // Rounded, since 3 px may come out as a little less.
            Some((first, tone)) if ((at - *first) * width_px * 1e6).round() < APART_PX * 1e6 => {
                if *tone != mark.tone {
                    *tone = Tone::Plain;
                }
            }
            _ => joined.push((at, mark.tone)),
        }
    }
    joined
}
