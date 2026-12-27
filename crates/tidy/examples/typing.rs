//! Lines in, and the same lines with the typing put right:  typing <folder> < lines
use erle_tidy::typing::Typing;
use std::io::BufRead;

fn main() -> Result<(), String> {
    let typing = Typing::open(std::path::Path::new(&std::env::args().nth(1).ok_or("which folder?")?))?;
    let began = std::time::Instant::now();
    let mut lines = 0u32;
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let mut chars: Vec<char> = line.chars().collect();
        for fix in typing.fixes(&line)?.into_iter().rev() {
            chars.splice(fix.start..fix.end, fix.to.chars());
        }
        println!("{}", chars.into_iter().collect::<String>());
        lines += 1;
    }
    eprintln!("{} ms a line", began.elapsed().as_millis() / u128::from(lines.max(1)));
    Ok(())
}
