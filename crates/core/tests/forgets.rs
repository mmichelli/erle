//! What is checked can come from any app. A checker that stays loaded and is told to forget has
//! none of it left, also not in the library that it asks.
#![cfg(target_os = "linux")]

use erle_core::{check::Checker, names::Table};

/// How many bytes of memory this program has.
fn room() -> usize {
    let told = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = told.lines().find(|line| line.starts_with("VmRSS:")).unwrap();
    line.split_whitespace().nth(1).unwrap().parse::<usize>().unwrap() * 1024
}

#[test]
fn what_was_read_is_gone_and_takes_no_room() {
    let mut checker = Checker::default();
    let names = Table::default();
    let mut read = |from: usize, to: usize| {
        for n in from..to {
            checker.check(&format!("My zebrafsh {n} swam, and I saw {n} of them go."), &names);
            checker.forget();
        }
    };
    read(0, 20);
    let before = room();
    read(20, 170);
    let more = room().saturating_sub(before) / 1_000_000;
    assert!(more < 10, "{more} MB more");
}
