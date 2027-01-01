//! How long a check takes: cargo run --release -p erle-writing --example speed [folder of the typing model]

use erle_core::names::Table;
use erle_tidy::typing::{Fix, Typing};
use erle_writing::{Reads, Writing};
use std::time::Instant;

struct Here(Typing);

impl Reads for Here {
    fn read(&self, text: &str) -> Option<Vec<Fix>> {
        self.0.fixes(text).ok()
    }
}

fn room() -> String {
    let told = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    told.lines().find(|line| line.starts_with("VmRSS:")).unwrap_or_default().to_string()
}

fn time<T>(what: &str, times: u32, mut act: impl FnMut() -> T) {
    let mut all: Vec<_> = (0..times).map(|_| { let from = Instant::now(); act(); from.elapsed() }).collect();
    all.sort();
    println!("{what:<44} {:>9.2?} middle {:>9.2?} most   {}", all[all.len() / 2], all[all.len() - 1], room());
}

fn main() {
    let names = Table::default();
    let line = "She went to the shop becouse it was late, and hows it going with teh dog?";
    let paragraph = [line; 8].join(" ");
    let page = [paragraph.as_str(); 12].join("\n\n");
    time("the first load of the dictionary and the rules", 1, Writing::default);
    time("another load", 20, Writing::default);
    for (what, text) in [("a line", line), ("a paragraph", &paragraph), ("a page", &page)] {
        time(&format!("{what}, rules loaded each time"), 10, || Writing::default().check(text, &names, None));
        let mut kept = Writing::default();
        time(&format!("{what}, rules kept"), 10, || kept.check(text, &names, None));
        let found = kept.check(text, &names, None).0;
        time(&format!("{what}, as it is told"), 10, || erle_writing::told(text, &found));
    }
    let Some(folder) = std::env::args().nth(1) else { return };
    let typing = Here(Typing::open(folder.as_ref()).expect("the model opens"));
    let mut kept = Writing::default();
    for (what, text) in [("a line", line), ("a paragraph", &paragraph), ("a page", &page)] {
        time(&format!("{what}, with the model"), 5, || kept.check(text, &names, Some(&typing)));
    }
}
