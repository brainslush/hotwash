//! Bakes a terrain of Arma 3 into a map pack.

mod args;
mod folders;
mod output;

use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;

use arma_terrain::{GameConfig, GameFiles};
use arma_terrain_bake::{bake, BakeError, Request, PARTS};
use arma_terrain_pack::{pbo_checksum, TerrainName};
use clap::Parser as _;
use thread_priority::{set_current_thread_priority, ThreadPriority};

use crate::args::Args;
use crate::output::Progress;

const TOOL: &str = concat!("hotwash-bake ", env!("CARGO_PKG_VERSION"));

fn main() -> ExitCode {
    let args = Args::parse();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &Args) -> Result<(), Box<dyn Error>> {
    // The library starts no threads, so this is the whole program.
    if let Err(error) = set_current_thread_priority(ThreadPriority::Min) {
        eprintln!("warning: runs at normal priority: {error:?}");
    }
    let found = folders::search(&args.game, &args.mods)?;
    for folder in &found.without_addons {
        eprintln!("{}: has no addons, passed over", folder.display());
    }
    eprintln!("{}: reading the game's files", args.world);
    let files = GameFiles::open(&found.search)?;
    let request = Request {
        files: &files,
        models: &files,
        world: &args.world,
        packs: &args.packs,
        parts: &PARTS,
        tool: TOOL,
    };
    let mut progress = Progress::new();
    let baked = bake(&request, &mut |step| progress.show(step));
    if let Err(BakeError::Worse { pbos, .. }) = &baked {
        if !pbos.is_empty() {
            eprintln!("Is a mod missing? Name each with --mod.");
        }
        if let Some(folder) = pack_folder(args, &files) {
            eprintln!("The pack is {}", folder.display());
        }
    }
    let report = baked?;
    output::warn(&report);
    println!("{}", report.folder.display());
    Ok(())
}

/// The folder of the installed version of the terrain; `packs/<world>` holds other versions too.
fn pack_folder(args: &Args, files: &GameFiles) -> Option<PathBuf> {
    let world = GameConfig::read(files).ok()?.world(&args.world).ok()?;
    let version = pbo_checksum(files.holder(&world.wrp).ok()??).ok()?;
    let name = TerrainName::new(&world.name).ok()?;
    Some(args.packs.join(name.as_str()).join(version.to_string()))
}
