//! The program is replaced while it runs, as apt does it: the new one takes over by itself.
#![cfg(target_os = "linux")]
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

fn until(what: &str, limit: u64, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(limit), "waited too long: {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Not left running when the test fails.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn what_is_put_in_its_place_takes_over_and_what_was_asked_is_answered_first() {
    let home = tempfile::tempdir().unwrap();
    let at = home.path().join("erle");
    std::fs::copy(env!("CARGO_BIN_EXE_erle"), &at).unwrap();
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut erle = Running(Command::new(&at)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap())
        .env("HOME", home.path())
        .env("ERLE_KEY", "a-key-for-the-test")
        .env("ERLE_PORT", port.to_string())
        .spawn()
        .unwrap());
    let there = || TcpStream::connect(("127.0.0.1", port));
    until("it listens", 30, || there().is_ok());

    // Half a request: it is being asked something while it is replaced.
    let mut asked = there().unwrap();
    let body = "I definately want to come";
    write!(asked, "POST /check HTTP/1.1\r\nHost: x\r\nX-Erle-Key: a-key-for-the-test\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", body.len()).unwrap();

    let new = home.path().join("erle.new");
    std::fs::write(&new, "#!/bin/sh\necho \"$$ $ERLE_PORT\" > \"$HOME/new\"\n").unwrap();
    std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::rename(&new, &at).unwrap();

    until("it takes no more", 40, || there().is_err());
    assert!(!home.path().join("new").exists(), "it left in the middle of a question");
    asked.write_all(body.as_bytes()).unwrap();
    let mut answer = String::new();
    asked.read_to_string(&mut answer).unwrap();
    assert!(answer.contains("definitely"), "{answer}");

    until("the new one runs", 20, || erle.0.try_wait().unwrap().is_some());
    // The same process, with the same settings.
    assert_eq!(std::fs::read_to_string(home.path().join("new")).unwrap().trim(), format!("{} {port}", erle.0.id()));
}
