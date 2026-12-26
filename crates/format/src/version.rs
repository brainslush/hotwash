//! Format versions and `run.json` (design 7.2).

use std::fmt;
use std::path::Path;

use crate::FormatError;

/// A version: a minor adds columns with defaults, a major is anything else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    /// Breaking changes.
    pub major: u16,
    /// Added columns.
    pub minor: u16,
}

/// The core format's version.
pub const FORMAT_VERSION: Version = Version { major: 1, minor: 0 };

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

impl std::str::FromStr for Version {
    type Err = FormatError;

    fn from_str(s: &str) -> Result<Self, FormatError> {
        let bad = || FormatError::Run(format!("version {s:?}, want <major>.<minor>"));
        let (a, b) = s.split_once('.').ok_or_else(bad)?;
        Ok(Self {
            major: a.parse().map_err(|_| bad())?,
            minor: b.parse().map_err(|_| bad())?,
        })
    }
}

/// The outcome of [`migrate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Migrated {
    /// The run's version.
    pub from: Version,
    /// This reader's version.
    pub to: Version,
}

/// Reads `run.json`'s `format` and refuses a newer major. There are no migrations yet, so an
/// older run is passed as is.
///
/// # Errors
/// [`FormatError::Newer`], [`FormatError::Io`] or [`FormatError::Run`] for a missing or
/// malformed `run.json`.
pub fn migrate(run_dir: &Path) -> Result<Migrated, FormatError> {
    let text = std::fs::read_to_string(run_dir.join("run.json"))?;
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| FormatError::Run(e.to_string()))?;
    let from: Version = json
        .get("format")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| FormatError::Run("no \"format\" string".into()))?
        .parse()?;
    if from.major > FORMAT_VERSION.major {
        return Err(FormatError::Newer {
            found: from,
            known: FORMAT_VERSION,
        });
    }
    Ok(Migrated {
        from,
        to: FORMAT_VERSION,
    })
}
