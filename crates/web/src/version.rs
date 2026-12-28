//! Which version of a map is shown.

/// How the map shown fits the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapNote {
    /// It is the version the run was played on.
    AsPlayed,
    /// It may differ: the run does not name its version, or there is no map of that one.
    OtherVersion,
    /// There is no map of the terrain.
    NoMap,
}

/// Picks the version the run was played on, else the first there is, which is the newest.
#[must_use]
pub fn choose(played: Option<&str>, there: &[String]) -> (Option<String>, MapNote) {
    let same = |version: &&String| played.is_some_and(|p| p.eq_ignore_ascii_case(version));
    if let Some(version) = there.iter().find(same) {
        return (Some(version.clone()), MapNote::AsPlayed);
    }
    match there.first() {
        Some(newest) => (Some(newest.clone()), MapNote::OtherVersion),
        None => (None, MapNote::NoMap),
    }
}
