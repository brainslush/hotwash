//! What the program tells its user, all of it on stderr.

use std::path::Path;
use std::time::Instant;

use arma_terrain_bake::{Report, Step};
use arma_terrain_pack::{Gap, GapReason};

/// How many lines a list gets at most.
const LISTED: usize = 10;

/// One line per part.
pub struct Progress(Instant);

impl Progress {
    pub fn new() -> Self {
        Self(Instant::now())
    }

    pub fn show(&mut self, step: Step) {
        match step {
            Step::Building(_) => self.0 = Instant::now(),
            Step::Built(part) => {
                let took = self.0.elapsed().as_secs_f32();
                eprintln!("{:<14}built  {took:>6.1} s", part.key().name());
            }
            Step::Kept(part) => eprintln!("{:<14}kept", part.key().name()),
        }
    }
}

/// Tells what the pack lacks and why.
pub fn warn(report: &Report) {
    // A dedicated server has only blank ones. They would hide the models that a mod would bring.
    let (pictures, mut holes): (Vec<&Gap>, Vec<&Gap>) =
        report.gaps.iter().partition(|gap| is_picture(&gap.path));
    holes.sort_by_key(|gap| gap.why != GapReason::Missing);
    if !holes.is_empty() {
        eprintln!(
            "warning: {} files of the game are missing or damaged, the map has holes there",
            holes.len()
        );
        list(holes.iter().map(|gap| {
            let why = match (gap.why, report.unreadable.get(&gap.path)) {
                (_, Some(why)) => why,
                (GapReason::Missing, _) => "missing",
                (GapReason::Unreadable, _) => "unreadable",
            };
            format!("{}: {why}", gap.path)
        }));
        if holes.iter().any(|gap| gap.why == GapReason::Missing) {
            eprintln!("Is a mod missing? Name each with --mod.");
        }
    }
    if !pictures.is_empty() {
        eprintln!(
            "{} map pictures are missing or blank, as on a dedicated server",
            pictures.len()
        );
    }
    if !report.gaps.is_empty() {
        eprintln!("The pack's index.json lists them all.");
    }
    if !report.skipped.is_empty() {
        eprintln!("warning: {} PBOs could not be read", report.skipped.len());
        let skipped = report.skipped.iter();
        list(skipped.map(|s| format!("{}: {}", s.file.display(), s.why)));
    }
    for (part, rows) in &report.left_out {
        eprintln!("{part}: {rows} left out, they have no valid shape");
    }
    if report.no_forest_grid {
        eprintln!("forest: the world file does not say where forest is");
    }
}

fn is_picture(path: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|end| end.eq_ignore_ascii_case("paa"))
}

/// The first lines, then how many more there are.
fn list(lines: impl ExactSizeIterator<Item = String>) {
    let more = lines.len().saturating_sub(LISTED);
    for line in lines.take(LISTED) {
        eprintln!("  {line}");
    }
    if more > 0 {
        eprintln!("  and {more} more");
    }
}
