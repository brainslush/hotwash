//! What the program needs to take uploads.
#![cfg(unix)]

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::process::Command;

#[test]
fn uploads_need_folders_that_can_be_written_to() {
    let folder = tempfile::tempdir().unwrap();
    let of = |name: &str| folder.path().join(name);
    for name in ["runs", "maps"] {
        fs::create_dir(of(name)).unwrap();
    }
    fs::set_permissions(of("maps"), Permissions::from_mode(0o555)).unwrap();
    // It always ends, since there is no page.
    let says = |key: &str| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_hotwash-view"));
        command.env("HOTWASH_RUNS", of("runs"));
        command.env("HOTWASH_MAPS", of("maps"));
        command.env("HOTWASH_PAGE", of("page"));
        command.env("HOTWASH_UPLOAD_KEY", key);
        let output = command.output().unwrap();
        assert_eq!(output.status.code(), Some(1));
        String::from_utf8(output.stderr).unwrap()
    };
    let key = "ed25519:6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=";
    let (maps, page) = (of("maps"), of("page"));
    let with = says(key);
    assert!(with.contains("cannot write"), "{with}");
    assert!(with.contains(maps.to_str().unwrap()), "{with}");
    let without = says("");
    assert!(without.contains(page.to_str().unwrap()), "{without}");
    assert_eq!(fs::read_dir(of("runs")).unwrap().count(), 0);
}
