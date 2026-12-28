//! Names of runs and tables. Both are used as names of files and folders, so a parsed one is
//! always a single plain path component.

/// A name that is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NameError {
    /// Not letters, digits, `.`, `_`, `-`, or starting with `.`.
    #[error("{0:?} is not a run id")]
    Run(String),
    /// Not `<plugin>.<kind>` in `[a-z0-9_]`.
    #[error("{0:?} is not a table name")]
    Table(String),
}

/// A run's id, the name of its folder.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RunId(String);

impl RunId {
    /// The id as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for RunId {
    type Error = NameError;

    fn try_from(text: &str) -> Result<Self, NameError> {
        let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-');
        if text.is_empty() || text.starts_with('.') || !text.bytes().all(plain) {
            return Err(NameError::Run(text.to_owned()));
        }
        Ok(Self(text.to_owned()))
    }
}

/// A table's name, `<plugin>.<kind>`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TableName(String);

impl TableName {
    /// The whole name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The plugin it belongs to.
    #[must_use]
    pub fn namespace(&self) -> &str {
        self.0.split_once('.').map_or("", |(plugin, _)| plugin)
    }
}

impl TryFrom<&str> for TableName {
    type Error = NameError;

    fn try_from(text: &str) -> Result<Self, NameError> {
        let word = |s: &str| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        };
        match text.split_once('.') {
            Some((plugin, kind)) if word(plugin) && word(kind) => Ok(Self(text.to_owned())),
            _ => Err(NameError::Table(text.to_owned())),
        }
    }
}
