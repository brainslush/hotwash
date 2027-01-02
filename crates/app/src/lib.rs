//! The viewer as a program: one `main` with a list of plugins is the server when it is built for
//! this machine, and the page when it is built for the browser. `docs/plugins.md` shows how to
//! make a build with plugins of your own.

#[cfg(not(target_arch = "wasm32"))]
mod config;
#[cfg(not(target_arch = "wasm32"))]
mod files;
#[cfg(not(target_arch = "wasm32"))]
mod health;
#[cfg(not(target_arch = "wasm32"))]
mod serve;

use std::fmt;

use hotwash_plugin_api::Plugin;

#[cfg(not(target_arch = "wasm32"))]
pub use config::{Config, ConfigError};
#[cfg(not(target_arch = "wasm32"))]
pub use files::FilesError;

/// Why the viewer does not run.
#[derive(thiserror::Error)]
#[non_exhaustive]
pub enum RunError {
    /// Two plugins of the build have the same name.
    #[error("two plugins of this build are named {name:?}")]
    SameName { name: &'static str },
    /// The arguments cannot be used.
    #[cfg(not(target_arch = "wasm32"))]
    #[error(transparent)]
    Config(#[from] ConfigError),
    /// The page cannot be served.
    #[cfg(not(target_arch = "wasm32"))]
    #[error(transparent)]
    Files(#[from] FilesError),
    /// The folder of the runs or of the maps cannot be read.
    #[cfg(not(target_arch = "wasm32"))]
    #[error("cannot read the folder {}: {source}", folder.display())]
    Folder {
        folder: std::path::PathBuf,
        source: std::io::Error,
    },
    /// Uploads are on, and a folder they need cannot be written to.
    #[cfg(not(target_arch = "wasm32"))]
    #[error(transparent)]
    Uploads(#[from] hotwash_server::NotWritable),
    /// The address cannot be used.
    #[cfg(not(target_arch = "wasm32"))]
    #[error("cannot listen on {address}: {source}")]
    Listen {
        address: std::net::SocketAddr,
        source: std::io::Error,
    },
    /// The viewer that was asked for its health does not answer with its page.
    #[cfg(not(target_arch = "wasm32"))]
    #[error("{address} does not answer as it should: {why}")]
    Unhealthy {
        address: std::net::SocketAddr,
        why: String,
    },
    /// The system does not let it serve.
    #[cfg(not(target_arch = "wasm32"))]
    #[error("the server does not start: {0}")]
    Server(std::io::Error),
}

/// The same as its text: that is what a `main` that returns it shows.
impl fmt::Debug for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// Runs the viewer with these plugins. On the server it reads what to serve from the arguments and
/// the environment, and serves until it is told to stop. In the browser it shows the page.
///
/// # Errors
/// [`RunError`] when it cannot start. In the browser it is thrown instead, so
/// that `index.html` can say that the viewer could not be loaded.
pub fn run(plugins: Vec<Box<dyn Plugin>>) -> Result<(), RunError> {
    #[cfg(target_arch = "wasm32")]
    {
        console_error_panic_hook::set_once();
        if let Err(why) = check_names(&plugins) {
            wasm_bindgen::throw_str(&why.to_string());
        }
        hotwash_web::start(plugins);
        Ok(())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        check_names(&plugins)?;
        serve::run(plugins)
    }
}

fn check_names(plugins: &[Box<dyn Plugin>]) -> Result<(), RunError> {
    for (i, plugin) in plugins.iter().enumerate() {
        let name = plugin.name();
        if plugins[..i].iter().any(|other| other.name() == name) {
            return Err(RunError::SameName { name });
        }
    }
    Ok(())
}
