//! What is different about map packs: the list is the pack's own index, and one that is there can be
//! updated.

use std::collections::BTreeSet;
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::Path;
use std::time::Duration;

use arma_terrain_pack::{Checksum, PackIndex, PartEntry, SharedPart, TerrainName};

use super::list::{List, Listed};
use super::{write_whole, InboxError, MARK};

const INDEX: &str = "index.json";
/// So long the files of the map before stay, for those who still read it.
const STILL_READ: Duration = Duration::from_hours(24);

impl List {
    /// The list of a map, its `index.json`. Of the files it names only those of `parts` are wanted.
    pub(super) fn of_map(
        text: &[u8],
        terrain: &TerrainName,
        version: Checksum,
        parts: &[SharedPart],
    ) -> Result<Self, InboxError> {
        let index =
            PackIndex::parse(text).map_err(|_| InboxError::List("this is no index of a pack"))?;
        let about = index.terrain();
        if about.name() != terrain || about.version() != version {
            return Err(InboxError::List(
                "the index is of another terrain or version",
            ));
        }
        let wanted = parts.iter().filter_map(|part| index.part(&part.key()));
        let wanted = wanted.map(|part| {
            let (bytes, sha256) = (part.bytes(), part.sha256());
            (part.file().to_owned(), Listed { bytes, sha256 })
        });
        let wanted = wanted.collect();
        Self::new(wanted, Some(index))
    }
}

/// Writes the index as it came. A part whose file is not there counts as not there.
pub(super) fn write_index(folder: &Path, text: &[u8]) -> io::Result<()> {
    write_whole(folder, INDEX, text)
}

/// Keeps others from changing a map that is there while it is updated, for as long as the result
/// lives. A map that did not come by upload, or that a baker added to since, is left alone.
///
/// An update that ended between its index and its mark gets its mark.
pub(super) fn claim(open: &Path, shown: &Path, parts: &[SharedPart]) -> Result<File, InboxError> {
    if !shown.join(MARK).is_file() {
        return Err(InboxError::Exists);
    }
    // The lock of a pack's writers.
    let mut lock = File::options();
    let lock = lock.create(true).append(true).open(shown.join(".lock"))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Err(InboxError::Exists),
        Err(TryLockError::Error(why)) => return Err(why.into()),
    }
    let index = read(&shown.join(INDEX))?.ok_or(InboxError::Exists)?;
    if has_more(shown, &index, parts)? {
        return Err(InboxError::Exists);
    }
    if Some(&index) != read(&shown.join(MARK))?.as_ref() {
        if read(&open.join(MARK))?.as_ref() != Some(&index) {
            return Err(InboxError::Exists);
        }
        write_whole(shown, MARK, &index)?;
    }
    Ok(lock)
}

/// Whether there are files of parts that uploads do not bring. A baker adds them without a change
/// of the index, since that names all parts from the start.
fn has_more(shown: &Path, index: &[u8], parts: &[SharedPart]) -> io::Result<bool> {
    let Ok(index) = PackIndex::parse(index) else {
        return Ok(false);
    };
    let ours = parts.iter().filter_map(|part| index.part(&part.key()));
    let ours: BTreeSet<&str> = ours.map(PartEntry::file).collect();
    for part in index.parts().filter(|part| !ours.contains(part.file())) {
        if shown.join(part.file()).try_exists()? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Puts the files and the index of an upload in place of those of the map that is there, which
/// must be claimed. At every moment the index names files that are there.
pub(super) fn update(list: &List, open: &Path, shown: &Path) -> Result<(), InboxError> {
    let text = fs::read(open.join(MARK))?;
    let before = fs::read(shown.join(INDEX))?;
    let updated = fs::metadata(shown.join(MARK))?.modified()?;
    for (name, _) in list.files() {
        let new = open.join(name);
        if new.try_exists()? {
            fs::rename(new, shown.join(name))?;
        }
    }
    File::open(shown)?.sync_all()?;
    write_index(shown, &text)?;
    // Last: with the old list the upload is still open, and a second finish completes it.
    write_whole(shown, MARK, &text)?;
    if updated.elapsed().is_ok_and(|ago| ago > STILL_READ) {
        if let Err(why) = delete_left(shown, [&before, &text]) {
            tracing::warn!("cannot delete old files of a map: {why}");
        }
    }
    Ok(())
}

/// Deletes the files that neither the map before nor the new one names.
fn delete_left(shown: &Path, indexes: [&[u8]; 2]) -> io::Result<()> {
    let [Ok(before), Ok(new)] = indexes.map(PackIndex::parse) else {
        return Ok(());
    };
    let named = before.parts().chain(new.parts()).map(PartEntry::file);
    let named: BTreeSet<&str> = named.collect();
    for entry in fs::read_dir(shown)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with('.') && name != INDEX && !named.contains(&*name) {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}
