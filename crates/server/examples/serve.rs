//! Serves a folder of finished runs on this machine only, to try the API by hand
//! (`mise run serve <folder> [port]`). It has no plugins, so it shows the core tables. The
//! viewer's program (#15) replaces it.

use std::error::Error;
use std::net::Ipv4Addr;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let folder = args.next().ok_or("usage: serve <folder of runs> [port]")?;
    let port = args.next().map_or(Ok(8080), |port| port.parse())?;
    let runs = hotwash_store::Runs::new(folder.into(), Duration::from_secs(10));
    println!("{} finished runs", runs.list()?.len());
    let api = hotwash_server::router(runs, Vec::new(), "serve");
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    println!("http://{}/api/runs", listener.local_addr()?);
    axum::serve(listener, api).await?;
    Ok(())
}
