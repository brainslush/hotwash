//! Serves a folder of finished runs and one of map packs on this machine only, to try the API by hand
//! (`mise run serve <runs> <maps> [port] [--all-tables]`). It has no plugins, so it shows the core tables, and those of all
//! plugins with `--all-tables`. The
//! viewer's program (#15) replaces it.

use std::error::Error;
use std::net::Ipv4Addr;
use std::time::Duration;

use hotwash_server::Foreign;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let (all_tables, args): (Vec<_>, Vec<_>) = std::env::args()
        .skip(1)
        .partition(|arg| arg == "--all-tables");
    let mut args = args.into_iter();
    let usage = "usage: serve <folder of runs> <folder of map packs> [port] [--all-tables]";
    let foreign = if all_tables.is_empty() {
        Foreign::Hidden
    } else {
        eprintln!("serving tables of plugins this build does not know; only for your own machine");
        Foreign::Shown
    };
    let folder = args.next().ok_or(usage)?;
    let maps = hotwash_store::Maps::new(args.next().ok_or(usage)?.into());
    let port = args.next().map_or(Ok(8080), |port| port.parse())?;
    let runs = hotwash_store::Runs::new(folder.into(), Duration::from_secs(10));
    println!("{} finished runs", runs.list()?.len());
    let api = hotwash_server::router(runs, maps, Vec::new(), foreign, "serve");
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    println!("http://{}/api/runs", listener.local_addr()?);
    axum::serve(listener, api).await?;
    Ok(())
}
