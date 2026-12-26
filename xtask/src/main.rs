//! Repository tooling: `cargo run -q --locked -p xtask -- arch-check`.

mod arch;

use std::collections::{BTreeMap, BTreeSet};
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("arch-check") {
        arch_check()
    } else {
        eprintln!("usage: xtask arch-check");
        ExitCode::from(2)
    }
}

fn arch_check() -> ExitCode {
    let links = match workspace_links() {
        Ok(l) => l,
        Err(e) => {
            eprintln!("arch-check: {e}");
            return ExitCode::from(2);
        }
    };
    let found = arch::violations(&links);
    for v in &found {
        eprintln!("{v}");
    }
    if found.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Each workspace crate and its normal and build dependencies on other workspace crates.
fn workspace_links() -> Result<BTreeMap<String, BTreeSet<String>>, String> {
    let out = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["metadata", "--format-version", "1", "--no-deps", "--locked"])
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "cargo metadata: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let meta: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata output: {e}"))?;
    let packages = meta["packages"]
        .as_array()
        .ok_or("cargo metadata: no packages")?;
    let names: BTreeSet<String> = packages
        .iter()
        .filter_map(|p| p["name"].as_str().map(str::to_owned))
        .collect();
    let mut links = BTreeMap::new();
    for p in packages {
        let name = p["name"]
            .as_str()
            .ok_or("cargo metadata: a package without a name")?;
        let deps = p["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|d| d["kind"].as_str() != Some("dev"))
            .filter_map(|d| d["name"].as_str())
            .filter(|d| names.contains(*d))
            .map(str::to_owned)
            .collect();
        links.insert(name.to_owned(), deps);
    }
    Ok(links)
}
