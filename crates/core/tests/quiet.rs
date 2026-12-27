//! What is checked is not printed. The checker's own library has rules that print the words they
//! read, and the service runs it on whatever is written in any app: its log would hold them.

use erle_core::{check::check, names::Table};
use std::process::Command;

const LINES: &[&str] = &[
    "It sounds like just neglect all over, zebrafish.",
    "She seems like nice, zebrafish.",
    "I am looking forward to see the zebrafish.",
    "Ime the zebrafish is fine.",
    "It is a chicken and the egg problem, zebrafish.",
    "It is a chicken or egg situation with the zebrafish.",
];

#[test]
fn nothing_that_is_checked_is_printed() {
    if std::env::var_os("ERLE_CHECKS").is_some() {
        for line in LINES {
            check(line, &Table::default());
        }
        return;
    }
    let ran = Command::new(std::env::current_exe().unwrap()).args(["--nocapture", "--test-threads=1"]).env("ERLE_CHECKS", "1").output().unwrap();
    assert!(ran.status.success());
    let printed = String::from_utf8_lossy(&ran.stdout) + String::from_utf8_lossy(&ran.stderr);
    for word in ["🚨", "zebrafish", "sounds like", "gerund", "chicken", "span:"] {
        assert!(!printed.contains(word), "it printed {word}: {printed}");
    }
}
