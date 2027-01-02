//! The folder of runs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::run::{not_live, stamp, NotARun};
use crate::{Run, RunId, StoreError};

/// The finished runs in a folder. It looks again by itself, so runs come and go while it is used.
#[derive(Debug)]
pub struct Runs {
    folder: PathBuf,
    look_again: Duration,
    seen: Mutex<Seen>,
}

#[derive(Debug, Default)]
struct Seen {
    at: Option<Instant>,
    runs: BTreeMap<RunId, Arc<Run>>,
    /// Folders that are no runs, and the reason logged for each.
    refused: BTreeMap<RunId, String>,
}

impl Runs {
    /// The runs in `folder`, laid out as the recorder writes them. What was seen counts for
    /// `look_again`.
    #[must_use]
    pub fn new(folder: PathBuf, look_again: Duration) -> Self {
        Self {
            folder,
            look_again,
            seen: Mutex::default(),
        }
    }

    /// All finished runs, the newest first.
    ///
    /// # Errors
    /// [`StoreError::Io`] when the folder cannot be read. A folder in it that is not a finished
    /// run is left out, and the reason logged once.
    pub fn list(&self) -> Result<Vec<Arc<Run>>, StoreError> {
        let mut runs: Vec<Arc<Run>> = self.with_seen(|runs| runs.values().cloned().collect())?;
        runs.sort_by(|a, b| {
            let key = |r: &Run| (r.info().started_utc.clone(), r.id().clone());
            key(b).cmp(&key(a))
        });
        Ok(runs)
    }

    /// One finished run, `None` when there is none of this id.
    ///
    /// # Errors
    /// [`StoreError::Io`] when the folder cannot be read.
    pub fn get(&self, id: &RunId) -> Result<Option<Arc<Run>>, StoreError> {
        self.with_seen(|runs| runs.get(id).cloned())
    }

    /// The next question looks at the folder again, however old the last look is.
    pub fn look_now(&self) {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        seen.at = None;
    }

    fn with_seen<T>(
        &self,
        take: impl FnOnce(&BTreeMap<RunId, Arc<Run>>) -> T,
    ) -> Result<T, StoreError> {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        if seen.at.is_none_or(|at| at.elapsed() >= self.look_again) {
            seen.look(&self.folder)?;
            seen.at = Some(Instant::now());
        }
        Ok(take(&seen.runs))
    }
}

impl Seen {
    fn look(&mut self, folder: &Path) -> Result<(), StoreError> {
        let mut before = std::mem::take(&mut self.runs);
        let refused = std::mem::take(&mut self.refused);
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(id) = name.to_str().and_then(|n| RunId::try_from(n).ok()) else {
                continue;
            };
            if !entry.path().is_dir() {
                continue;
            }
            match look_at(&id, entry.path(), before.remove(&id)) {
                Ok(found) => {
                    self.runs.insert(id, found);
                }
                Err(why) => {
                    let why = why.to_string();
                    if refused.get(&id) != Some(&why) {
                        tracing::warn!(run = id.as_str(), "not a finished run: {why}");
                    }
                    self.refused.insert(id, why);
                }
            }
        }
        Ok(())
    }
}

/// The run as it is now; one whose files did not change is not read again.
fn look_at(id: &RunId, dir: PathBuf, before: Option<Arc<Run>>) -> Result<Arc<Run>, NotARun> {
    not_live(&dir)?;
    let now = stamp(&dir)?;
    match before {
        Some(run) if *run.stamp() == now => Ok(run),
        _ => Ok(Arc::new(Run::open(id.clone(), dir, now)?)),
    }
}
