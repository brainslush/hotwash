//! How the program is told what to serve.
#![cfg(not(target_arch = "wasm32"))]
use std::path::Path;

use hotwash_plugin_core::Core;
use hotwash_view::{Config, ConfigError, RunError};

const ALL: [&str; 6] = ["--runs", "r", "--maps", "m", "--page", "p"];

fn parse(args: &[&str], env: &[(&str, &str)]) -> Result<Config, ConfigError> {
    let env = |name: &str| {
        let found = env.iter().find(|(key, _)| *key == name);
        found.map(|(_, value)| (*value).to_owned())
    };
    Config::parse(args.iter().map(|arg| (*arg).to_owned()), env)
}

#[test]
fn an_argument_wins_over_the_environment() {
    let env = [
        ("HOTWASH_RUNS", "/env/runs"),
        ("HOTWASH_MAPS", "/env/maps"),
        ("HOTWASH_PAGE", "/env/page"),
        ("HOTWASH_ADDRESS", "0.0.0.0:80"),
    ];
    let config = parse(&["--maps", "/arg/maps"], &env).unwrap();
    assert_eq!(config.runs(), Path::new("/env/runs"));
    assert_eq!(config.maps(), Path::new("/arg/maps"));
    assert_eq!(config.page(), Path::new("/env/page"));
    assert_eq!(config.address().to_string(), "0.0.0.0:80");
    // Without any, only this machine sees it.
    let config = parse(&ALL, &[]).unwrap();
    assert_eq!(config.address().to_string(), "127.0.0.1:8080");
}

#[test]
fn what_is_wrong_is_named() {
    let empty = [("HOTWASH_MAPS", "")];
    for (args, says) in [
        (&["--runs", "r"][..], "--maps"),
        (&["--runs"], "--runs"),
        (&["--port", "80"], "--port"),
        (&["--address", "here"], "here"),
    ] {
        let why = parse(args, &empty).unwrap_err().to_string();
        assert!(why.contains(says), "{args:?}: {why}");
    }
}

#[test]
fn an_upload_key_is_an_argument_or_a_variable() {
    // Of the private keys that are 32 bytes of 7 and of 8.
    let keys = [
        "ed25519:6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=",
        "ed25519:E5j2LG0aRXxRumpLXz29L2n8qTIWIY3ImX5Ba9F9k8o=",
    ];
    let key = |args: &[&str], variable: &str| {
        let args = [&ALL[..], args].concat();
        let config = parse(&args, &[("HOTWASH_UPLOAD_KEY", variable)]);
        config.map(|config| config.upload_key().cloned())
    };
    let [first, second] = keys.map(|key| Some(key.parse().unwrap()));
    assert_eq!(key(&[], ""), Ok(None));
    assert_eq!(key(&[], keys[0]), Ok(first));
    assert_eq!(key(&["--upload-key", keys[1]], keys[0]), Ok(second));
    let wrong = key(&[], "secret").unwrap_err();
    assert_eq!(wrong, ConfigError::UploadKey);
    assert!(!wrong.to_string().contains("secret"));
}

#[test]
fn all_tables_is_no_environment_variable() {
    let env = [("HOTWASH_ALL_TABLES", "1"), ("HOTWASH_FOREIGN", "1")];
    assert!(!parse(&ALL, &env).unwrap().shows_all_tables());
    let args = [&ALL[..], &["--all-tables"]].concat();
    assert!(parse(&args, &[]).unwrap().shows_all_tables());
}

#[test]
fn two_plugins_of_one_name_are_refused() {
    let why = hotwash_view::run(vec![Box::new(Core), Box::new(Core)]);
    assert!(matches!(why, Err(RunError::SameName { name: "core" })));
}

#[test]
fn the_documented_build_is_ours() {
    let docs = include_str!("../../../docs/plugins.md");
    assert!(docs.contains(include_str!("../src/main.rs")));
}
