//! `cargo run --release -p erle-tidy --example tidy <folder of the model> < lines`: each line, and
//! what becomes of it.

fn main() -> Result<(), String> {
    let folder = std::env::args().nth(1).ok_or("which folder is the model in?")?;
    let clock = std::time::Instant::now();
    let tidy = erle_tidy::Tidy::open(folder.as_ref())?;
    eprintln!("opened in {} ms", clock.elapsed().as_millis());
    for line in std::io::stdin().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let clock = std::time::Instant::now();
        let out = tidy.tidy(&line)?;
        println!("{line}\n  {out}\n  {:.0} ms", clock.elapsed().as_secs_f64() * 1000.0);
    }
    Ok(())
}
