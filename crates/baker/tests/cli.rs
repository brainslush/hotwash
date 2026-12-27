//! The program from outside, on made-up terrains.
#![expect(clippy::unwrap_used, reason = "a test fails by panicking")]

use std::path::Path;
use std::process::{Command, Output};

use arma_terrain_testkit::oprw::Oprw;
use arma_terrain_testkit::pbo::put;
use arma_terrain_testkit::rap::rap;
use arma_terrain_testkit::rap::Rap::{Class, Set};
use arma_terrain_testkit::rap::Val::T;
use tempfile::TempDir;

/// A game with the world `Isle`, whose one model is in the mod `@houses`.
fn install() -> TempDir {
    install_with(vec![r"houses\a.p3d"])
}

/// The same with these models, and one picture for the map, which is missing.
fn install_with(models: Vec<&'static str>) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let isle = vec![Set("worldName", T(r"isle\isle.wrp"))];
    let icon = vec![Set("icon", T(r"a3\bunker_ca.paa"))];
    let control = Class("RscMapControl", "", vec![Class("Bunker", "", icon)]);
    let worlds = Class("CfgWorlds", "", vec![Class("Isle", "", isle)]);
    let place = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [5.0; 3]];
    let world = Oprw {
        objects: (0..).zip(&models).map(|(i, _)| (i + 1, i, place)).collect(),
        models,
        ..Oprw::default()
    };
    put(dir.path(), "game/dta/bin.pbo", "bin", &[("x", b"")]);
    let files: [(&str, &[u8]); 2] = [
        ("config.bin", &rap(&[worlds, control])),
        ("isle.wrp", &world.bytes()),
    ];
    put(dir.path(), "game/addons/isle.pbo", "isle", &files);
    // No model can be made up, so these are damaged.
    let names: Vec<_> = ('a'..='l').map(|c| format!("{c}.p3d")).collect();
    let damaged: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), &b"no"[..])).collect();
    put(dir.path(), "@houses/Addons/h.pbo", "houses", &damaged);
    dir
}

fn run(dir: &Path, arguments: &[&str]) -> (Option<i32>, String, String) {
    let program = env!("CARGO_BIN_EXE_hotwash-bake");
    let Output {
        status,
        stdout,
        stderr,
    } = Command::new(program)
        .current_dir(dir)
        .args(arguments)
        .output()
        .unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (status.code(), text(stdout), text(stderr))
}

fn bake(dir: &Path, world: &str, more: &[&str]) -> (Option<i32>, String, String) {
    let arguments = ["--game", "game", "--packs", "packs", "--world", world];
    run(dir, &[&arguments, more].concat())
}

#[test]
fn stdout_is_the_folder_of_the_pack() {
    let dir = install();
    let (code, out, err) = bake(dir.path(), "isle", &[]);
    assert_eq!(code, Some(0), "{err}");
    let folder = out.strip_suffix('\n').unwrap();
    assert!(dir.path().join(folder).join("index.json").exists());
    // The map has a hole, and the reader is told where.
    assert!(err.contains(r"houses\a.p3d"), "{err}");
}

#[test]
fn a_forgotten_mod_is_named() {
    let dir = install();
    let (code, folder, err) = bake(dir.path(), "isle", &["--mod", "@houses"]);
    assert_eq!(code, Some(0), "{err}");
    let (code, out, err) = bake(dir.path(), "isle", &[]);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    // The folder of this version of the terrain, not the one that holds all versions.
    for wanted in ["h.pbo", "--mod", folder.trim_end()] {
        assert!(err.contains(wanted), "{wanted}: {err}");
    }
}

#[test]
fn what_a_forgotten_mod_would_bring_is_listed_first() {
    let models = "abcdefghijklz".chars();
    let models = models.map(|m| &*format!(r"houses\{m}.p3d").leak());
    let dir = install_with(models.collect());
    let (_, _, err) = bake(dir.path(), "isle", &["--mod", "@houses"]);
    assert!(err.contains(r"houses\z.p3d: missing"), "{err}");
    // A dedicated server has no usable map pictures, so they are only counted.
    assert!(err.contains("1 map picture"), "{err}");
    assert!(!err.contains("bunker_ca"), "{err}");
}

#[test]
fn a_mod_without_addons_is_passed_over() {
    let dir = install();
    std::fs::create_dir(dir.path().join("@tool")).unwrap();
    let (code, _, err) = bake(dir.path(), "isle", &["--mod", "@tool"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(err.contains("@tool"), "{err}");
}

#[test]
fn a_folder_that_is_not_there_is_named() {
    let dir = install();
    let (code, out, err) = bake(dir.path(), "isle", &["--mod", "@lost"]);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert!(err.contains("@lost"), "{err}");
}

#[test]
fn an_unknown_world_lists_the_known_ones() {
    let dir = install();
    let (code, out, err) = bake(dir.path(), "atlantis", &[]);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert!(err.contains("Isle"), "{err}");
}

#[test]
fn wrong_arguments_exit_with_2() {
    let dir = install();
    for arguments in [&["--game", "game"][..], &["--nonsense"]] {
        assert_eq!(run(dir.path(), arguments).0, Some(2), "{arguments:?}");
    }
}
