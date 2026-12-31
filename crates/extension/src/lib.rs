//! The recorder's extension: the SQF-facing commands ([`commands`]), the push batch
//! ([`batch`]), clients' rows ([`client`]), treatments ([`treat`]), the movement rule ([`capture`]) and the writer thread ([`sink`]).

pub mod batch;
pub mod capture;
pub mod client;
pub mod commands;
pub mod sink;
pub mod sqf;
pub mod treat;

use arma_rs::{arma, Extension};

/// `<crate version>+<git hash>[-dirty]`, the hash and flag from `build.rs`.
fn version() -> String {
    let dirty = if env!("HOTWASH_DIRTY") == "true" {
        "-dirty"
    } else {
        ""
    };
    format!(
        "{}+{}{dirty}",
        env!("CARGO_PKG_VERSION"),
        env!("HOTWASH_GIT")
    )
}

/// The extension with its commands.
#[must_use]
pub fn extension() -> Extension {
    commands::add(Extension::build().command("version", version)).finish()
}

#[arma]
fn init() -> Extension {
    extension()
}

#[cfg(test)]
mod tests {
    use super::init;

    #[test]
    fn version_reports_the_crate_version() {
        let ext = init().testing();
        let (output, code) = ext.call("version", None);
        assert_eq!(code, 0);
        assert!(
            output.starts_with(env!("CARGO_PKG_VERSION")),
            "unexpected version {output}"
        );
    }
}
