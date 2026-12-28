//! Which map packs there are and what is read from them.
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]

use std::fs::File;
use std::path::Path;
use std::time::{Duration, SystemTime};

use hotwash_store::{Area, Building, Maps, Rock, RockArea, SharedPart, Terrain, TerrainName};
use hotwash_synth::{write_map, MapPlan};

fn round(version: u8) -> MapPlan {
    MapPlan {
        version,
        ..MapPlan::round("round")
    }
}

/// Makes a pack look as if it was extended so many hours ago.
fn age(packs: &Path, terrain: &Terrain, hours: u64) {
    let index = terrain.folder(packs).join("index.json");
    let then = SystemTime::now() - Duration::from_secs(hours * 3600);
    let file = File::options().write(true).open(index).unwrap();
    file.set_modified(then).unwrap();
}

#[test]
fn a_pack_is_found_by_terrain_and_version() {
    let packs = tempfile::tempdir().unwrap();
    let older = write_map(packs.path(), &round(9)).unwrap();
    let newer = write_map(packs.path(), &round(1)).unwrap();
    let broken = write_map(packs.path(), &round(5)).unwrap();
    age(packs.path(), &older, 5);
    age(packs.path(), &newer, 1);
    std::fs::write(broken.folder(packs.path()).join("index.json"), "{").unwrap();
    std::fs::write(packs.path().join("round/notes.txt"), "no pack").unwrap();

    let maps = Maps::new(packs.path().to_owned());
    // The game writes the name as it likes.
    let name = TerrainName::new("Round").unwrap();
    let versions = maps.versions(&name).unwrap();
    assert_eq!(versions, [newer.version(), older.version()]);
    let map = maps.get(&name, older.version()).unwrap().unwrap();
    assert_eq!(map.terrain(), &older);

    let other = TerrainName::new("other").unwrap();
    assert_eq!(maps.versions(&other).unwrap(), []);
    assert!(maps.get(&other, older.version()).unwrap().is_none());
    let nowhere = Maps::new(packs.path().join("nowhere"));
    assert_eq!(nowhere.versions(&name).unwrap(), []);
}

#[test]
fn a_missing_part_is_empty_not_an_error() {
    let packs = tempfile::tempdir().unwrap();
    let plan = MapPlan {
        without: &[SharedPart::Rocks],
        ..round(1)
    };
    let terrain = write_map(packs.path(), &plan).unwrap();
    let maps = Maps::new(packs.path().to_owned());
    let map = maps
        .get(terrain.name(), terrain.version())
        .unwrap()
        .unwrap();
    let all = Area::new(0.0, 0.0, terrain.size_m(), terrain.size_m()).unwrap();
    assert!(!map.has(SharedPart::Rocks) && map.has(SharedPart::RockAreas));
    assert_eq!(map.shapes::<Rock>(&all).unwrap(), []);
    assert_eq!(map.shapes::<RockArea>(&all).unwrap().len(), 2);
    assert_eq!(map.shapes::<Building>(&all).unwrap().len(), 20);
    assert_eq!(map.heights().unwrap().unwrap().cols(), plan.samples);
}

#[test]
fn the_stamp_changes_with_a_rebuilt_part() {
    let packs = tempfile::tempdir().unwrap();
    let maps = Maps::new(packs.path().to_owned());
    let stamp = |plan: &MapPlan| {
        let terrain = write_map(packs.path(), plan).unwrap();
        let map = maps.get(terrain.name(), terrain.version()).unwrap();
        map.unwrap().stamp().clone()
    };
    let before = stamp(&round(1));
    assert_eq!(stamp(&round(1)), before);
    let fewer = MapPlan {
        buildings: 3,
        ..round(1)
    };
    assert_ne!(stamp(&fewer), before);
}

#[test]
fn a_part_that_arrives_later_changes_the_stamp() {
    let packs = tempfile::tempdir().unwrap();
    let terrain = write_map(packs.path(), &round(1)).unwrap();
    let files = std::fs::read_dir(terrain.folder(packs.path())).unwrap();
    let mut files = files.map(|file| file.unwrap().path());
    let roads = files.find(|f| {
        f.file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("roads.")
    });
    let (roads, away) = (roads.unwrap(), packs.path().join("away"));
    let maps = Maps::new(packs.path().to_owned());
    let open = || {
        maps.get(terrain.name(), terrain.version())
            .unwrap()
            .unwrap()
    };

    // As in the middle of a copy that began with the index.
    std::fs::rename(&roads, &away).unwrap();
    let half = open();
    assert!(half.unchanged());
    std::fs::rename(&away, &roads).unwrap();
    assert!(!half.unchanged());
    assert_ne!(open().stamp(), half.stamp());
}
