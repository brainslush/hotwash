//! Runs and map packs that arrive in pieces, from a sender that is already trusted.
//!
//! An open upload lies beside the finished ones in a folder whose name begins with a dot, so nobody
//! sees it. It gets its real name in one step when all of it is there and right. Its list stays in
//! it as [`MARK`], which says that it came by upload: nothing without it is ever changed.

mod list;
mod map;

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use arma_terrain_pack::{Checksum, Digest, SharedPart, TerrainName};
use sha2::{Digest as _, Sha256};

use crate::run::stamp;
use crate::{Run, RunId};
use list::{List, Listed};

/// The list of an upload, in its folder.
const MARK: &str = ".uploaded";
/// Begins the name of an open upload's folder.
const OPEN: &str = ".upload-";
/// Begins the name of a folder that is being deleted.
const REMOVED: &str = ".removed-";
/// An open upload that nobody went on with for so long is given up.
const GIVEN_UP: Duration = Duration::from_hours(7 * 24);
/// Bytes of a run's id, which becomes part of a file name.
const ID: usize = 200;

/// What is uploaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A run.
    Run(RunId),
    /// The map pack of a terrain in a version.
    Map(TerrainName, Checksum),
}

/// A file that is wanted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// Its name.
    pub name: String,
    /// How many of its bytes are there.
    pub have: u64,
    /// How many it has.
    pub bytes: u64,
}

/// How far an upload is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    /// It is going on, and these are its files.
    Open(Vec<Held>),
    /// It is finished and can be seen.
    Shown,
}

/// Why something was not taken.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum InboxError {
    /// The list or a piece is not as it must be.
    #[error("{0}")]
    List(&'static str),
    /// More files or bytes than one upload may have.
    #[error("the upload is larger than allowed")]
    TooLarge,
    /// There is no open upload, or it has no such file.
    #[error("there is no such upload or file")]
    Unknown,
    /// Something else is there under this name.
    #[error("there is another one of this name")]
    Exists,
    /// It did not come by upload, so it is left alone.
    #[error("it did not come by upload")]
    NotUploaded,
    /// The piece does not begin where the file ends.
    #[error("the file has {have} bytes")]
    WrongPlace {
        /// How many bytes of the file are there.
        have: u64,
    },
    /// Files lack bytes.
    #[error("files are not complete")]
    Incomplete(Vec<Held>),
    /// Files had another digest than listed and are wanted again.
    #[error("files were not as listed")]
    WrongDigest(Vec<Held>),
    /// All is there, but the viewer cannot read it.
    #[error("{0}")]
    Unreadable(String),
    /// The file system.
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Where uploads arrive.
#[derive(Debug)]
pub struct Inbox {
    runs: PathBuf,
    maps: PathBuf,
    parts: Vec<SharedPart>,
    /// Held while something is done: one thing at a time.
    busy: Mutex<()>,
}

/// The folders of an upload.
struct Place {
    open: PathBuf,
    shown: PathBuf,
}

impl Place {
    /// Where a file of the upload is. A map that is updated has those that did not change.
    fn file(&self, name: &str, listed: Listed) -> io::Result<PathBuf> {
        let there = self.shown.join(name);
        // Only an update gets here with something shown.
        Ok(if length(&there)? == listed.bytes {
            there
        } else {
            self.open.join(name)
        })
    }

    /// Only a map that came by upload may be replaced, also when its list is one that only an older
    /// program could read. Nobody else changes it while the result lives.
    fn claim(&self, target: &Target, parts: &[SharedPart]) -> Result<File, InboxError> {
        match target {
            Target::Map(..) => map::claim(&self.open, &self.shown, parts),
            Target::Run(_) => Err(InboxError::Exists),
        }
    }

    fn came_by_upload(&self) -> bool {
        self.shown.join(MARK).is_file()
    }

    /// What is there of each file.
    fn held(&self, list: &List) -> Result<Vec<Held>, InboxError> {
        let one = |(name, listed): (&str, Listed)| {
            let have = length(&self.file(name, listed)?)?;
            Ok(Held {
                name: name.to_owned(),
                have: if have > listed.bytes { 0 } else { have },
                bytes: listed.bytes,
            })
        };
        list.files().map(one).collect()
    }

    /// Whether all of it is there in the sizes listed, and then in the digests. A file with
    /// another one is deleted.
    fn check_files(&self, list: &List) -> Result<(), InboxError> {
        let files = self.held(list)?;
        if !all_there(&files) {
            return Err(InboxError::Incomplete(files));
        }
        let mut wrong = false;
        for (name, listed) in list.files() {
            let path = self.file(name, listed)?;
            if digest(&path)? != listed.sha256 {
                fs::remove_file(path)?;
                wrong = true;
            }
        }
        if wrong {
            return Err(InboxError::WrongDigest(self.held(list)?));
        }
        Ok(())
    }
}

impl Inbox {
    /// Takes runs into the folder `runs` and map packs into `maps`, where [`crate::Runs`] and
    /// [`crate::Maps`] read them. Of a map only `parts` are wanted.
    #[must_use]
    pub fn new(runs: PathBuf, maps: PathBuf, parts: Vec<SharedPart>) -> Self {
        Self {
            runs,
            maps,
            parts,
            busy: Mutex::default(),
        }
    }

    /// Begins an upload with its list, or goes on with it if the list is the same. Another list
    /// starts it over.
    ///
    /// # Errors
    /// [`InboxError::List`], [`InboxError::TooLarge`], or [`InboxError::Exists`] when something
    /// else has the name.
    pub fn begin(&self, target: &Target, list: &[u8]) -> Result<Progress, InboxError> {
        let place = self.place(target)?;
        let text = list;
        let list = self.parse(target, text)?;
        let _busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        if there(&place.shown)? {
            let is_shown = || -> Result<bool, InboxError> {
                let shown = self.marked(target, &place.shown)?;
                Ok(shown.as_ref() == Some(&list) && all_there(&place.held(&list)?))
            };
            if is_shown()? {
                return Ok(Progress::Shown);
            }
            let _claim = place.claim(target, &self.parts)?;
            // An update that was cut short at its very end is complete now.
            if is_shown()? {
                delete(&place.open)?;
                return Ok(Progress::Shown);
            }
        }
        if self.marked(target, &place.open)?.as_ref() != Some(&list) {
            delete(&place.open)?;
            fs::create_dir_all(&place.open)?;
            write_whole(&place.open, MARK, text)?;
        }
        // After it, so that going on with an old one keeps it.
        File::open(&place.open)?.set_modified(SystemTime::now())?;
        // What is left of others must not stand in the way of this one.
        if let Err(why) = self.sweep_all() {
            tracing::warn!("cannot tidy up old uploads: {why}");
        }
        Ok(Progress::Open(place.held(&list)?))
    }

    /// Adds a piece to a file, where the last one ended. Nothing of a piece that fails stays.
    ///
    /// # Errors
    /// [`InboxError::Unknown`], [`InboxError::WrongPlace`], [`InboxError::List`] for more bytes
    /// than listed, or [`InboxError::Io`], such as a full disk.
    pub fn append(
        &self,
        target: &Target,
        file: &str,
        from: u64,
        piece: &[u8],
    ) -> Result<Progress, InboxError> {
        let place = self.place(target)?;
        let _busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let list = self
            .marked(target, &place.open)?
            .ok_or(InboxError::Unknown)?;
        let listed = list.get(file).ok_or(InboxError::Unknown)?;
        let path = place.file(file, listed)?;
        let (have, longer) = match length(&path)? {
            have if have > listed.bytes => (0, true),
            have => (have, false),
        };
        if from != have {
            return Err(InboxError::WrongPlace { have });
        }
        let size = u64::try_from(piece.len()).unwrap_or(u64::MAX);
        if have.saturating_add(size) > listed.bytes {
            return Err(InboxError::List("the file has more bytes than listed"));
        }
        let mut to = File::options().append(true).create(true).open(&path)?;
        if longer {
            to.set_len(0)?;
        }
        if let Err(why) = to.write_all(piece) {
            // If this fails too, the digest shows it at the end.
            let _ = to.set_len(have);
            return Err(why.into());
        }
        Ok(Progress::Open(place.held(&list)?))
    }

    /// Checks all files and shows the run or map. Done already, it is no error.
    ///
    /// # Errors
    /// [`InboxError::Incomplete`], [`InboxError::WrongDigest`], [`InboxError::Unreadable`], or
    /// [`InboxError::Exists`] when something took the name meanwhile. The upload stays open.
    pub fn finish(&self, target: &Target) -> Result<Progress, InboxError> {
        let place = self.place(target)?;
        let _busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(list) = self.marked(target, &place.open)? else {
            let shown = self.marked(target, &place.shown)?;
            return shown.map(|_| Progress::Shown).ok_or(InboxError::Unknown);
        };
        let update = there(&place.shown)?;
        let _claim = if update {
            Some(place.claim(target, &self.parts)?)
        } else {
            None
        };
        place.check_files(&list)?;
        if let Target::Run(id) = target {
            check_run(id, &place.open)?;
        }
        for (name, listed) in list.files() {
            File::open(place.file(name, listed)?)?.sync_all()?;
        }
        if update {
            map::update(&list, &place.open, &place.shown)?;
            delete(&place.open)?;
            return Ok(Progress::Shown);
        }
        if let Target::Map(..) = target {
            map::write_index(&place.open, &fs::read(place.open.join(MARK))?)?;
        }
        File::open(&place.open)?.sync_all()?;
        rename(&place.open, &place.shown)?;
        Ok(Progress::Shown)
    }

    /// Takes a run out, complete or not. That there is none is no error.
    ///
    /// # Errors
    /// [`InboxError::NotUploaded`] when it did not come by upload.
    pub fn remove(&self, run: &RunId) -> Result<(), InboxError> {
        let place = self.place(&Target::Run(run.clone()))?;
        let _busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        if there(&place.shown)? {
            if !place.came_by_upload() {
                return Err(InboxError::NotUploaded);
            }
            // Out of sight in one step, then file by file.
            let removed = self.runs.join(format!("{REMOVED}{}", run.as_str()));
            delete(&removed)?;
            rename(&place.shown, &removed)?;
            delete(&removed)?;
        }
        delete(&place.open)
    }

    /// Deletes the uploads nobody went on with for a week, and what is left of removed runs.
    ///
    /// # Errors
    /// [`InboxError::Io`].
    pub fn sweep(&self) -> Result<(), InboxError> {
        let _busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        self.sweep_all()
    }

    fn sweep_all(&self) -> Result<(), InboxError> {
        sweep(&self.runs)?;
        for terrain in fs::read_dir(&self.maps)? {
            let terrain = terrain?.path();
            if terrain.is_dir() {
                sweep(&terrain)?;
            }
        }
        Ok(())
    }

    fn parse(&self, target: &Target, list: &[u8]) -> Result<List, InboxError> {
        match target {
            Target::Run(_) => List::of_run(list),
            Target::Map(terrain, version) => List::of_map(list, terrain, *version, &self.parts),
        }
    }

    /// The list in a folder that came by upload, `None` for any other and when there is none.
    fn marked(&self, target: &Target, folder: &Path) -> Result<Option<List>, InboxError> {
        match fs::read(folder.join(MARK)) {
            // One that an older program took and this one does not is as good as none.
            Ok(text) => Ok(self.parse(target, &text).ok()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn place(&self, target: &Target) -> Result<Place, InboxError> {
        match target {
            Target::Run(id) if id.as_str().len() > ID => {
                Err(InboxError::List("the run's id is too long"))
            }
            Target::Run(id) => Ok(Place {
                open: self.runs.join(format!("{OPEN}{}", id.as_str())),
                shown: self.runs.join(id.as_str()),
            }),
            Target::Map(terrain, version) => {
                let terrain = self.maps.join(terrain.as_str());
                Ok(Place {
                    open: terrain.join(format!("{OPEN}{version}")),
                    shown: terrain.join(version.to_string()),
                })
            }
        }
    }
}

/// Writes a file so that it is there as a whole or not at all.
fn write_whole(folder: &Path, name: &str, content: &[u8]) -> io::Result<()> {
    let temporary = folder.join(format!(".{name}.tmp"));
    let mut file = File::create(&temporary)?;
    file.write_all(content)?;
    file.sync_all()?;
    fs::rename(temporary, folder.join(name))
}

fn all_there(files: &[Held]) -> bool {
    files.iter().all(|file| file.have == file.bytes)
}

/// Whether the run can be read with all its tables.
fn check_run(id: &RunId, folder: &Path) -> Result<(), InboxError> {
    let unreadable = |why: String| Err(InboxError::Unreadable(why));
    let state = stamp(folder).map_err(|e| InboxError::Unreadable(e.to_string()))?;
    match Run::open(id.clone(), folder.to_owned(), state) {
        Err(why) => unreadable(why.to_string()),
        Ok(run) => match run.first_broken() {
            Some(table) => unreadable(format!("the table {} cannot be read", table.as_str())),
            None => Ok(()),
        },
    }
}

fn digest(path: &Path) -> io::Result<Digest> {
    let mut file = File::open(path)?;
    let mut sum = Sha256::new();
    let mut buffer = vec![0; 1 << 16];
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(Digest::new(sum.finalize().into())),
            n => sum.update(&buffer[..n]),
        }
    }
}

fn there(path: &Path) -> io::Result<bool> {
    path.try_exists()
}

fn length(path: &Path) -> io::Result<u64> {
    match fs::metadata(path) {
        Ok(meta) => Ok(meta.len()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(0),
        Err(e) => Err(e),
    }
}

/// Renames a folder so that it stays renamed when the machine stops.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)?;
    match to.parent() {
        Some(parent) => File::open(parent)?.sync_all(),
        None => Ok(()),
    }
}

/// Deletes a folder, if there is one.
fn delete(folder: &Path) -> Result<(), InboxError> {
    match fs::remove_dir_all(folder) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

fn sweep(folder: &Path) -> Result<(), InboxError> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let begins = |with: &str| starts_with(&entry.file_name(), with);
        if begins(REMOVED) || begins(OPEN) && given_up(&entry.path())? {
            delete(&entry.path())?;
        }
    }
    Ok(())
}

fn starts_with(name: &OsStr, with: &str) -> bool {
    name.as_encoded_bytes().starts_with(with.as_bytes())
}

/// Whether neither the folder nor a file in it changed for too long.
fn given_up(folder: &Path) -> io::Result<bool> {
    let mut last = fs::metadata(folder)?.modified()?;
    for entry in fs::read_dir(folder)? {
        last = last.max(entry?.metadata()?.modified()?);
    }
    // A time to come is not long ago.
    Ok(last.elapsed().is_ok_and(|ago| ago > GIVEN_UP))
}
