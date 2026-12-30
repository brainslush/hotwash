//! Mission time for people.

/// `mm:ss`, and from one hour on `h:mm:ss`.
pub(crate) fn clock(ms: i64) -> String {
    let (minutes, seconds) = (ms / 60_000, ms / 1000 % 60);
    match minutes / 60 {
        0 => format!("{minutes:02}:{seconds:02}"),
        hours => format!("{hours}:{:02}:{seconds:02}", minutes % 60),
    }
}
