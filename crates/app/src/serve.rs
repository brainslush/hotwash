//! The server's side of the program.

use std::future::IntoFuture as _;
use std::io::IsTerminal as _;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use axum::http::{HeaderMap, Uri};
use axum::routing::get;
use hotwash_plugin_api::Plugin;
use hotwash_server::{Foreign, Uploads};
use hotwash_store::{Maps, Runs};

use crate::config::{address_to_ask, USAGE};
use crate::files::Files;
use crate::{health, Config, RunError};

/// How long the list of runs may be old.
const LOOK_AGAIN: Duration = Duration::from_secs(10);

/// Serves until it is told to stop.
pub(crate) fn run(plugins: Vec<Box<dyn Plugin>>) -> Result<(), RunError> {
    let args = std::env::args_os().skip(1);
    let args: Vec<String> = args.map(|arg| arg.to_string_lossy().into_owned()).collect();
    if args.iter().any(|arg| arg == "--help") {
        println!("{USAGE}");
        return Ok(());
    }
    let env = |name: &str| std::env::var(name).ok();
    if args.iter().any(|arg| arg == "--health") {
        let others = args.into_iter().filter(|arg| arg != "--health");
        return health::ask(address_to_ask(others, env)?);
    }
    let config = Config::parse(args, env)?;
    tracing_subscriber::fmt()
        // A container's log is no terminal.
        .with_ansi(std::io::stdout().is_terminal())
        .with_max_level(tracing::Level::INFO)
        .init();
    let runtime = tokio::runtime::Runtime::new().map_err(RunError::Server)?;
    runtime.block_on(serve(&config, plugins))
}

async fn serve(config: &Config, plugins: Vec<Box<dyn Plugin>>) -> Result<(), RunError> {
    for folder in [config.runs(), config.maps()] {
        std::fs::read_dir(folder).map_err(|source| RunError::Folder {
            folder: folder.to_owned(),
            source,
        })?;
    }
    let (runs, maps) = (config.runs().to_owned(), config.maps().to_owned());
    let uploads = config.upload_key().cloned();
    let uploads = uploads.map(|key| Uploads::new(key, runs.clone(), maps.clone()));
    if let Some(uploads) = &uploads {
        uploads.prepare()?;
        tracing::info!("taking uploads");
    }
    let files = Arc::new(Files::read(config.page())?);
    let foreign = if config.shows_all_tables() {
        Foreign::Shown
    } else {
        Foreign::Hidden
    };
    let page = get(move |uri: Uri, headers: HeaderMap| {
        let files = files.clone();
        async move { files.reply(uri.path(), &headers) }
    });
    let runs = Runs::new(runs, LOOK_AGAIN);
    let maps = Maps::new(maps);
    let app = hotwash_server::router(runs, maps, plugins, foreign, &build(), uploads);
    let app = app.fallback_service(page);
    let address = config.address();
    let listener = tokio::net::TcpListener::bind(address).await;
    let listener = listener.map_err(|source| RunError::Listen { address, source })?;
    let address = listener.local_addr().map_err(RunError::Server)?;
    tracing::info!("listening on http://{address}");
    tokio::select! {
        end = axum::serve(listener, app).into_future() => end.map_err(RunError::Server),
        () = told_to_stop() => Ok(()),
    }
}

/// Waits for Ctrl+C, or for what stops a container.
async fn told_to_stop() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        if let Ok(mut end) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = end.recv() => {}
            }
            return;
        }
    }
    // Without a way to be told, it runs until it is killed.
    if tokio::signal::ctrl_c().await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// Names this build. Clients ask again for what plugins derived when it changes, and a plugin may
/// change without any version: so the program's own file counts.
fn build() -> String {
    let version = env!("CARGO_PKG_VERSION");
    let of_file = |path: &Path| {
        let about = std::fs::metadata(path).ok()?;
        let since = about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        Some(format!("{} {}", about.len(), since.as_millis()))
    };
    let file = std::env::current_exe().ok().and_then(|path| of_file(&path));
    format!("hotwash-view {version} {}", file.unwrap_or_default())
}
