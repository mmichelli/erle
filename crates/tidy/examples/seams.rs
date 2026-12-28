//! What the typing model knows of the places between words, for `scripts/commas.py`.
//!
//! Lines in: a digit for each word, or `-` to leave its place out, a tab, and the words. Out: for
//! each place its digit and the numbers, four bytes each.
use erle_tidy::typing::Typing;
use std::io::{BufRead, BufWriter, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let typing = Typing::open(std::path::Path::new(&std::env::args().nth(1).ok_or("which folder?")?))?;
    let mut out = BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let (asked, text) = line.split_once('\t').ok_or("a line without a tab")?;
        let words: Vec<&str> = text.split_whitespace().collect();
        for (digit, sees) in asked.bytes().zip(typing.seams(&words)?).filter(|(digit, _)| *digit != b'-') {
            for n in std::iter::once(f32::from(digit - b'0')).chain(sees) {
                out.write_all(&n.to_le_bytes())?;
            }
        }
    }
    Ok(())
}
