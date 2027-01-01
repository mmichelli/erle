//! The helper the phone's app starts: one question a line, in JSON, and one line back. What it
//! answers is in `lib.rs`.

use std::io::{BufRead, Write};

fn main() -> std::io::Result<()> {
    let mut phone = erle_phone::Phone::default();
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        writeln!(out, "{}", phone.answer(&line?))?;
        out.flush()?;
    }
    Ok(())
}
