//! Map packs on disk, in the layout of the packs themselves:
//! `<folder>/<terrain>/<version>/index.json`.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use arma_terrain_pack::{
    Area, Checksum, FlatPart, Heights, Pack, PackError, PartKey, SharedPart, Terrain, TerrainName,
};

use crate::read::guarded;
use crate::{Stamp, StoreError};

/// A folder of map packs.
#[derive(Debug)]
pub struct Maps {
    folder: PathBuf,
}

impl Maps {
    /// The packs in `folder`. It need not be there yet.
    #[must_use]
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// The versions there are of a terrain, the one extended last first. A folder that is no
    /// usable pack is only logged.
    ///
    /// # Errors
    /// [`StoreError::Io`] when the folder cannot be read.
    pub fn versions(&self, terrain: &TerrainName) -> Result<Vec<Checksum>, StoreError> {
        let entries = match std::fs::read_dir(self.folder.join(terrain.as_str())) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries?,
        };
        let mut found: Vec<(SystemTime, String, Checksum)> = Vec::new();
        for entry in entries {
            let name = entry?.file_name();
            let Some(name) = name.to_str() else { continue };
            let Ok(version) = name.parse::<Checksum>() else {
                continue;
            };
            match self.get(terrain, version) {
                Ok(Some(map)) => found.push((map.extended, name.to_owned(), version)),
                Ok(None) => {}
                Err(e) => tracing::warn!("no usable map pack {terrain}/{name}: {e}"),
            }
        }
        found.sort_by(|a, b| (&b.0, &a.1).cmp(&(&a.0, &b.1)));
        Ok(found.into_iter().map(|(_, _, version)| version).collect())
    }

    /// The pack of a terrain's version, as it is now.
    ///
    /// # Errors
    /// [`StoreError::Pack`] when it is there and cannot be used.
    pub fn get(&self, terrain: &TerrainName, version: Checksum) -> Result<Option<Map>, StoreError> {
        let dir = self.folder.join(terrain.as_str()).join(version.to_string());
        let map = match Map::open(&dir) {
            Err(StoreError::Pack(PackError::Io { source, .. }))
                if source.kind() == ErrorKind::NotFound =>
            {
                return Ok(None)
            }
            map => map?,
        };
        let held = map.terrain();
        Ok((held.name() == terrain && held.version() == version).then_some(map))
    }
}

/// A map pack, with the parts it had when it was opened. A part built again is a new file, so what
/// is read fits [`Map::stamp`].
#[derive(Debug)]
pub struct Map {
    pack: Pack,
    stamp: Stamp,
    extended: SystemTime,
}

impl Map {
    fn open(dir: &Path) -> Result<Self, StoreError> {
        let pack = Pack::open(dir)?;
        let extended = std::fs::metadata(dir.join("index.json"))?.modified()?;
        let stamp = stamp(&pack);
        Ok(Self {
            pack,
            stamp,
            extended,
        })
    }

    /// The terrain, its version and size.
    #[must_use]
    pub fn terrain(&self) -> &Terrain {
        self.pack.index().terrain()
    }

    /// The state of its parts. Another state has another stamp.
    #[must_use]
    pub fn stamp(&self) -> &Stamp {
        &self.stamp
    }

    /// Whether its parts are still in that state. If not, what was read may not fit the stamp:
    /// a pack that is being copied has an index before it has all its files.
    #[must_use]
    pub fn unchanged(&self) -> bool {
        stamp(&self.pack) == self.stamp
    }

    /// Whether it has the part.
    #[must_use]
    pub fn has(&self, part: SharedPart) -> bool {
        self.pack.part(&part.key()).is_ok()
    }

    /// The heights of the whole terrain, if it has them.
    ///
    /// # Errors
    /// What went wrong with the file.
    pub fn heights(&self) -> Result<Option<Heights>, StoreError> {
        let Some(path) = self.file(&SharedPart::Heights.key())? else {
            return Ok(None);
        };
        guarded(|| Ok(Some(Heights::read(&path)?)))
    }

    /// The shapes of a part whose box touches the area; none when it does not have the part.
    ///
    /// # Errors
    /// What went wrong with the file.
    pub fn shapes<T: FlatPart>(&self, area: &Area) -> Result<Vec<T>, StoreError> {
        let Some(path) = self.file(&PartKey::new(T::NAME, T::VERSION)?)? else {
            return Ok(Vec::new());
        };
        guarded(|| Ok(T::read_area(&path, area)?))
    }

    fn file(&self, key: &PartKey) -> Result<Option<PathBuf>, StoreError> {
        match self.pack.part(key) {
            Err(PackError::Missing(_)) => Ok(None),
            path => Ok(Some(path?)),
        }
    }
}

/// The parts the index lists and which of them can be read now.
fn stamp(pack: &Pack) -> Stamp {
    let parts = pack.index().parts().map(|part| {
        let there = pack.part(part.key()).is_ok();
        format!("{} {} {there}", part.key(), part.sha256())
    });
    Stamp::new(parts.collect::<Vec<_>>().join("\n"))
}
