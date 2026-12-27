//! Which version of a terrain a run was played on.

use std::fmt;
use std::str::FromStr;

/// The version of a terrain: the SHA-1 at the end of the PBO that holds its world file.
///
/// A map pack of the terrain has the same version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldVersion(String);

/// A text that is not 40 hex digits.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} is no terrain version, want 40 hex digits")]
pub struct WorldVersionError(String);

impl FromStr for WorldVersion {
    type Err = WorldVersionError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
            Ok(Self(s.to_ascii_lowercase()))
        } else {
            Err(WorldVersionError(s.to_owned()))
        }
    }
}

impl fmt::Display for WorldVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
