//! Which folders of an install hold PBOs.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const ADDONS: &str = "addons";
/// The add-ons the game always loads. Creator DLCs are not among them.
const ALWAYS: [&str; 12] = [
    "argo",
    "aow",
    "curator",
    "enoch",
    "expansion",
    "heli",
    "jets",
    "kart",
    "mark",
    "orange",
    "tacops",
    "tank",
];

/// A folder that should be there.
#[derive(Debug, thiserror::Error)]
pub enum FolderError {
    /// It cannot be read.
    #[error("cannot read the folder {}: {why}", path.display())]
    Unreadable {
        /// The folder.
        path: PathBuf,
        /// What the system says.
        why: io::Error,
    },
    /// It has no such folder inside.
    #[error("there is no folder {name} in {}", path.display())]
    Without {
        /// The folder.
        path: PathBuf,
        /// The one inside.
        name: &'static str,
    },
}

/// What [`search`] finds.
#[derive(Debug, PartialEq, Eq)]
pub struct Folders {
    /// The folders to read PBOs from, in the order in which their files count: later ones win.
    pub search: Vec<PathBuf>,
    /// Mods without an `addons` folder, such as those with only an extension.
    pub without_addons: Vec<PathBuf>,
}

/// Finds the folders that hold PBOs.
///
/// First the game's own, then those of the add-ons it always loads, then the mods as given.
pub fn search(game: &Path, mods: &[PathBuf]) -> Result<Folders, FolderError> {
    let mut found = vec![inside(game, "dta")?, inside(game, ADDONS)?];
    for name in ALWAYS {
        if let Some(addon) = child(game, name)? {
            found.extend(child(&addon, ADDONS)?);
        }
    }
    let mut without_addons = Vec::new();
    for folder in mods {
        match child(folder, ADDONS)? {
            Some(addons) => found.push(addons),
            None => without_addons.push(folder.clone()),
        }
    }
    Ok(Folders {
        search: found,
        without_addons,
    })
}

fn inside(path: &Path, name: &'static str) -> Result<PathBuf, FolderError> {
    child(path, name)?.ok_or_else(|| FolderError::Without {
        path: path.to_owned(),
        name,
    })
}

/// The folder of this name in any case, since mods write `Addons` too.
fn child(path: &Path, name: &str) -> Result<Option<PathBuf>, FolderError> {
    let fail = |why| FolderError::Unreadable {
        path: path.to_owned(),
        why,
    };
    let mut found = None;
    for entry in fs::read_dir(path).map_err(fail)? {
        let entry = entry.map_err(fail)?;
        let same = entry.file_name().eq_ignore_ascii_case(name);
        if same && entry.path().is_dir() {
            // Of two, always the same one.
            found = found.max(Some(entry.path()));
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_own_folders_come_first_then_the_mods() {
        let dir = tempfile::tempdir().unwrap();
        for folder in [
            "game/addons",
            "game/dta",
            "game/tank/addons",
            "game/argo/Addons",
            "game/heli",
            "game/gm/addons",
            "game/@other/addons",
            "game/!Workshop/@mod/addons",
            "game/@b/Addons",
            "a/addons",
        ] {
            fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        let mods = ["game/@b", "a"].map(|m| dir.path().join(m));
        let found = search(&dir.path().join("game"), &mods).unwrap();
        let want = [
            "game/dta",
            "game/addons",
            "game/argo/Addons",
            "game/tank/addons",
            "game/@b/Addons",
            "a/addons",
        ];
        assert_eq!(found.search, want.map(|f| dir.path().join(f)));
    }
}
