//! Whether the program says rightly that it answers.
#![cfg(not(target_arch = "wasm32"))]
#![expect(clippy::unwrap_used, reason = "tests: a panic is the failure")]

use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::process::{Command, Output};
use std::thread;
use std::time::{Duration, Instant};

/// Who takes one request, and sends these pieces with a pause after each. Gives its port.
fn server(pieces: Vec<&'static str>, pause: Duration) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        let _ = client.read(&mut [0; 1024]);
        for piece in pieces {
            // The client may have gone.
            let _ = client.write_all(piece.as_bytes());
            thread::sleep(pause);
        }
    });
    port
}

/// A port nobody listens on.
fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

/// Asks with `--health`, with nothing said about runs, maps and page.
fn ask(variable: Option<String>, argument: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hotwash-view"));
    for name in ["RUNS", "MAPS", "PAGE", "ADDRESS"] {
        command.env_remove(format!("HOTWASH_{name}"));
    }
    command.arg("--health");
    command.envs(variable.map(|address| ("HOTWASH_ADDRESS", address)));
    command.args(
        argument
            .into_iter()
            .flat_map(|address| ["--address", address]),
    );
    command.output().unwrap()
}

#[test]
fn healthy_is_a_page_that_answers() {
    for (reply, code, says) in [
        ("HTTP/1.1 200 OK\r\n\r\n", 0, ""),
        ("HTTP/1.1 500 Internal Server Error\r\n\r\n", 1, "500"),
        ("", 1, "127.0.0.1"),
    ] {
        let port = server(vec![reply], Duration::ZERO);
        let output = ask(None, Some(&format!("127.0.0.1:{port}")));
        let why = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(code), "{reply:?}: {why}");
        assert!(why.contains(says), "{reply:?}: {why}");
    }
    let nobody = ask(None, Some(&format!("127.0.0.1:{}", free_port())));
    assert_eq!(nobody.status.code(), Some(1));
}

#[test]
fn an_open_address_is_asked_on_this_machine() {
    let ok = || server(vec!["HTTP/1.1 200 OK\r\n\r\n"], Duration::ZERO);
    let from_env = ask(Some(format!("0.0.0.0:{}", ok())), None);
    assert!(from_env.status.success(), "{from_env:?}");
    let other = format!("0.0.0.0:{}", free_port());
    let from_argument = ask(Some(other), Some(&format!("0.0.0.0:{}", ok())));
    assert!(from_argument.status.success(), "{from_argument:?}");
}

#[test]
fn who_never_answers_is_not_healthy() {
    let port = server(vec!["H"; 20], Duration::from_millis(500));
    let began = Instant::now();
    let output = ask(None, Some(&format!("127.0.0.1:{port}")));
    let took = began.elapsed().as_secs_f32();
    assert_eq!(output.status.code(), Some(1));
    assert!((2.5..5.0).contains(&took), "{took} s");
}
