//! Lines in, and what is wrong in each:  slips <folder> < lines
//! The number of the line, the kind of slip, what stands there and what it becomes.
use erle_tidy::typing::Typing;
use std::io::BufRead;

fn main() -> Result<(), String> {
    let typing = Typing::open(std::path::Path::new(&std::env::args().nth(1).ok_or("which folder?")?))?;
    for (n, line) in std::io::stdin().lock().lines().enumerate() {
        let line = line.map_err(|e| e.to_string())?;
        let chars: Vec<char> = line.chars().collect();
        for fix in typing.fixes(&line)? {
            println!("{n}\t{:?}\t{}\t{}\t{}\t{}", fix.slip, fix.start, fix.end, chars[fix.start..fix.end].iter().collect::<String>(), fix.to);
        }
    }
    Ok(())
}
