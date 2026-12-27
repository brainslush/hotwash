//! Repository tooling: `cargo run -q --locked -p xtask -- <arch-check | test-changed [nextest args]>`.

mod arch;
mod changed;

use std::collections::{BTreeMap, BTreeSet};
use std::process::{Command, ExitCode};

use arch::Links;
use changed::Selection;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("arch-check") => arch_check(),
        Some("test-changed") => test_changed(&args[1..]),
        _ => {
            eprintln!("usage: xtask arch-check | xtask test-changed [nextest args]");
            return ExitCode::from(2);
        }
    };
    result.unwrap_or_else(|e| {
        eprintln!("xtask: {e}");
        ExitCode::from(2)
    })
}

fn arch_check() -> Result<ExitCode, String> {
    let mut found = arch::violations(&workspace()?.links);
    found.extend(arch::renderer_leaks(&source_files()?));
    for v in &found {
        eprintln!("{v}");
    }
    Ok(if found.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// The tracked and new files that could name a JavaScript package, as (path, text); this tool,
/// which names them in its rules, left out.
fn source_files() -> Result<Vec<(String, String)>, String> {
    let root = git(&["rev-parse", "--show-toplevel"])?;
    let root = std::path::Path::new(root.trim());
    let list = git(&[
        "-C",
        &root.to_string_lossy(),
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "--",
        "*.rs",
        "*.js",
        "*.jsx",
        "*.mjs",
        "*.cjs",
        "*.ts",
        "*.tsx",
        "*.mts",
        "*.html",
        "*package.json",
    ])?;
    let mut files = Vec::new();
    for path in list.lines().filter(|p| !p.starts_with("xtask/")) {
        match std::fs::read_to_string(root.join(path)) {
            Ok(text) => files.push((path.to_owned(), text)),
            // Deleted but not yet committed.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{path}: {e}")),
        }
    }
    Ok(files)
}

/// Runs nextest for the crates changed since the fork point with `main` and their dependents.
fn test_changed(extra: &[String]) -> Result<ExitCode, String> {
    let ws = workspace()?;
    let selection = match changed_files() {
        Ok(files) => {
            let files: Vec<&str> = files.iter().map(String::as_str).collect();
            changed::select(&files, &ws.dirs, &ws.test_links)
        }
        Err(e) => {
            eprintln!("test-changed: {e}; running every crate");
            Selection::All
        }
    };
    let mut nextest = Command::new(cargo());
    nextest.args(["nextest", "run", "--locked", "--no-tests=pass"]);
    match &selection {
        Selection::All => {
            eprintln!("test-changed: every crate");
            nextest.arg("--workspace");
        }
        Selection::Crates(c) if c.is_empty() => {
            eprintln!("test-changed: no crate changed");
            return Ok(ExitCode::SUCCESS);
        }
        Selection::Crates(c) => {
            eprintln!(
                "test-changed: {}",
                c.iter().cloned().collect::<Vec<_>>().join(", ")
            );
            for k in c {
                nextest.args(["-p", k]);
            }
        }
    }
    let status = nextest
        .args(extra)
        .status()
        .map_err(|e| format!("cargo nextest: {e}"))?;
    Ok(match status.code() {
        Some(0) => ExitCode::SUCCESS,
        Some(c) => ExitCode::from(u8::try_from(c).unwrap_or(1)),
        None => ExitCode::FAILURE,
    })
}

/// Paths changed since the fork point with `main`: commits, staged, unstaged and untracked.
fn changed_files() -> Result<Vec<String>, String> {
    let base = git(&["merge-base", "main", "HEAD"])?;
    let mut files = git(&["diff", "--name-only", "--no-renames", base.trim()])?;
    files.push_str(&git(&["ls-files", "--others", "--exclude-standard"])?);
    Ok(files.lines().map(str::to_owned).collect())
}

fn git(args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .args(args)
        .output()
        .map_err(|e| format!("git {}: {e}", args[0]))?;
    if !out.status.success() {
        return Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    String::from_utf8(out.stdout).map_err(|e| format!("git {}: {e}", args[0]))
}

fn cargo() -> String {
    std::env::var("CARGO").unwrap_or_else(|_| "cargo".into())
}

/// The workspace crates as `cargo metadata` sees them.
struct Workspace {
    /// Each crate's normal and build dependencies.
    links: BTreeMap<String, Links>,
    /// Its dependencies on other workspace crates, dev dependencies included: what its tests
    /// build against.
    test_links: BTreeMap<String, BTreeSet<String>>,
    /// Each crate's folder, relative to the workspace root.
    dirs: BTreeMap<String, String>,
}

fn workspace() -> Result<Workspace, String> {
    let out = Command::new(cargo())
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
    let root = meta["workspace_root"]
        .as_str()
        .ok_or("cargo metadata: no workspace root")?;
    let packages = meta["packages"]
        .as_array()
        .ok_or("cargo metadata: no packages")?;
    let names: BTreeSet<&str> = packages.iter().filter_map(|p| p["name"].as_str()).collect();
    let mut ws = Workspace {
        links: BTreeMap::new(),
        test_links: BTreeMap::new(),
        dirs: BTreeMap::new(),
    };
    for p in packages {
        let name = p["name"]
            .as_str()
            .ok_or("cargo metadata: a package without a name")?;
        let deps: Vec<(&str, bool)> = p["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|d| Some((d["name"].as_str()?, d["kind"].as_str() == Some("dev"))))
            .collect();
        let pick = |dev: bool, own: bool| {
            deps.iter()
                .filter(|(d, is_dev)| (dev || !is_dev) && names.contains(d) == own)
                .map(|(d, _)| (*d).to_owned())
                .collect()
        };
        let links = Links {
            own: pick(false, true),
            outside: pick(false, false),
            native: p["dependencies"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|d| d["kind"].as_str() != Some("dev"))
                .filter(|d| d["target"].as_str() != Some("cfg(target_arch = \"wasm32\")"))
                .filter_map(|d| d["name"].as_str())
                .filter(|d| !names.contains(d))
                .map(str::to_owned)
                .collect(),
        };
        ws.links.insert(name.to_owned(), links);
        ws.test_links.insert(name.to_owned(), pick(true, true));
        let manifest = p["manifest_path"]
            .as_str()
            .ok_or("cargo metadata: a package without a manifest")?;
        let dir = manifest
            .strip_prefix(root)
            .and_then(|m| m.strip_suffix("/Cargo.toml"))
            .map_or("", |m| m.trim_start_matches('/'));
        ws.dirs.insert(name.to_owned(), dir.to_owned());
    }
    Ok(ws)
}
