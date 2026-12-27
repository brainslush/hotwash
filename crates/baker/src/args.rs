//! The command line.

use std::path::PathBuf;

use clap::Parser;

/// Bakes one terrain of Arma 3 into a map pack.
///
/// Parts that are there and still right are kept. The last line, on stdout, is the pack's folder.
#[derive(Debug, Parser)]
#[command(version)]
pub struct Args {
    /// The game's folder, the one with `addons` in it
    #[arg(long, value_name = "FOLDER")]
    pub game: PathBuf,
    /// A mod or Creator DLC, once for each, in the server's order
    #[arg(long = "mod", value_name = "FOLDER")]
    pub mods: Vec<PathBuf>,
    /// The terrain's class name, such as Altis
    #[arg(long, value_name = "NAME")]
    pub world: String,
    /// The folder that holds the map packs
    #[arg(long, value_name = "FOLDER")]
    pub packs: PathBuf,
}
