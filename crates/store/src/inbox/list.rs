//! The list a sender begins with: which files there will be.

use std::collections::BTreeMap;

use arma_terrain_pack::{Digest, PackIndex};
use serde_json::Value;

use super::InboxError;
use crate::TableName;

/// Files of one run or map at most.
const FILES: usize = 512;
/// Their bytes at most.
const BYTES: u64 = 2 << 30;

/// The files to come, by name. Each name is a plain one that belongs there.
#[derive(Debug, PartialEq)]
pub(super) struct List {
    files: BTreeMap<String, Listed>,
    /// Of a map: all its index says.
    index: Option<PackIndex>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Listed {
    pub(super) bytes: u64,
    pub(super) sha256: Digest,
}

impl List {
    /// The list of a run: `{"files": [{"name", "bytes", "sha256"}]}`.
    pub(super) fn of_run(text: &[u8]) -> Result<Self, InboxError> {
        let json: Value =
            serde_json::from_slice(text).map_err(|_| InboxError::List("this is no JSON"))?;
        let listed = json.get("files").and_then(Value::as_array);
        let listed = listed.ok_or(InboxError::List("there is no array `files`"))?;
        let files = listed.iter().map(|file| {
            entry(file).ok_or(InboxError::List(
                "a file needs `name`, `bytes` and `sha256`, 64 lower-case hex digits",
            ))
        });
        let list = Self::new(files.collect::<Result<_, _>>()?, None)?;
        if !list.files.keys().all(|name| belongs_to_a_run(name)) {
            return Err(InboxError::List(
                "a run has only run.json and <table>.parquet",
            ));
        }
        if !["run.json", "core.end.parquet"]
            .iter()
            .all(|name| list.files.contains_key(*name))
        {
            return Err(InboxError::List(
                "a finished run has run.json and core.end.parquet",
            ));
        }
        Ok(list)
    }

    pub(super) fn new(
        listed: Vec<(String, Listed)>,
        index: Option<PackIndex>,
    ) -> Result<Self, InboxError> {
        let count = listed.len();
        let sizes = listed.iter().map(|(_, file)| file.bytes);
        let sum = sizes.fold(0, u64::saturating_add);
        if count > FILES || sum > BYTES {
            return Err(InboxError::TooLarge);
        }
        if listed.iter().any(|(_, file)| file.bytes == 0) {
            return Err(InboxError::List("a file has no bytes"));
        }
        let files: BTreeMap<_, _> = listed.into_iter().collect();
        if files.len() < count {
            return Err(InboxError::List("a file is listed twice"));
        }
        Ok(Self { files, index })
    }

    pub(super) fn get(&self, name: &str) -> Option<Listed> {
        self.files.get(name).copied()
    }

    pub(super) fn files(&self) -> impl Iterator<Item = (&str, Listed)> {
        self.files.iter().map(|(name, file)| (name.as_str(), *file))
    }
}

fn entry(file: &Value) -> Option<(String, Listed)> {
    let name = file.get("name")?.as_str()?.to_owned();
    let bytes = file.get("bytes")?.as_u64()?;
    let sha256 = file.get("sha256")?.as_str()?.parse().ok()?;
    Some((name, Listed { bytes, sha256 }))
}

fn belongs_to_a_run(name: &str) -> bool {
    let table = name.strip_suffix(".parquet");
    name == "run.json" || table.is_some_and(|table| TableName::try_from(table).is_ok())
}
