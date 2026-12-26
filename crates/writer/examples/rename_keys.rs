//! One-time: renames the part metadata keys `aar.*` to `hotwash.*` in a run recorded before the
//! rename. `cargo run -p hotwash_writer --example rename_keys -- <run_dir>`

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(dir) = std::env::args().nth(1).map(PathBuf::from) else {
        eprintln!("usage: rename_keys <run_dir>");
        return ExitCode::from(2);
    };
    match hotwash_writer::rename_legacy_keys(&dir) {
        Ok(n) => {
            println!("{n} files rewritten in {}", dir.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("rename_keys: {e}");
            ExitCode::FAILURE
        }
    }
}
