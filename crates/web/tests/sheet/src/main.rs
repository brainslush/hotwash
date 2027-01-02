//! The picture sheet: every kind of layer, tone, symbol and state in both looks, on a made-up map.
//!
//! It is a test (`mise run check:browser`) and what a person looks at (`mise run sheet`). It is
//! not an example: nothing may be copied from it into the viewer. Built for the browser it is the
//! page, built for this machine the server of the page and its maps.

#[cfg(target_arch = "wasm32")]
mod page;
#[cfg(target_arch = "wasm32")]
mod run;
#[cfg(target_arch = "wasm32")]
mod scene;
#[cfg(target_arch = "wasm32")]
mod tables;

#[cfg(target_arch = "wasm32")]
fn main() {
    page::start();
}

/// Serves the built page, two made-up maps and a made-up run on this machine only:
/// `hotwash_sheet <page> <port> [folder of map packs] [folder of runs]`. With a folder, what is in
/// it is served instead.
#[cfg(not(target_arch = "wasm32"))]
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    use hotwash_server::Foreign;
    use hotwash_synth::{write_fight, write_map, MapPlan};

    let usage = "usage: hotwash_sheet <built page> <port> [folder of map packs] [folder of runs]";
    let mut args = std::env::args().skip(1);
    let page = args.next().ok_or(usage)?;
    let port: u16 = args.next().ok_or(usage)?.parse()?;
    let made_up = tempfile::tempdir()?;
    let maps = if let Some(folder) = args.next() {
        folder.into()
    } else {
        write_map(made_up.path(), &MapPlan::round("round"))?;
        let wide = MapPlan {
            samples: 520,
            spacing_m: 7.5,
            ..MapPlan::round("wide")
        };
        write_map(made_up.path(), &wide)?;
        made_up.path().to_owned()
    };
    let runs = if let Some(folder) = args.next() {
        folder.into()
    } else {
        let folder = made_up.path().join("runs");
        std::fs::create_dir(&folder)?;
        write_fight(&folder)?;
        folder
    };
    let runs = hotwash_store::Runs::new(runs, std::time::Duration::ZERO);
    let maps = hotwash_store::Maps::new(maps);
    let plugins: Vec<Box<dyn hotwash_plugin_api::Plugin>> = vec![
        Box::new(hotwash_plugin_core::Core),
        Box::new(hotwash_plugin_ace::Ace),
    ];
    let api = hotwash_server::router(runs, maps, plugins, Foreign::Shown, "sheet", None);
    let app = api.fallback_service(tower_http::services::ServeDir::new(page));
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).await?;
    println!("http://{}/?look=dark&map=round", listener.local_addr()?);
    axum::serve(listener, app).await?;
    Ok(())
}
