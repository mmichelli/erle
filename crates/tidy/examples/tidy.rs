//! `cargo run --release -p erle-tidy --example tidy <folder of the model> [casual|prose] [qwen3|parakeet]
//! < lines`: each line, and what becomes of it.

fn main() -> Result<(), String> {
    let folder = std::env::args().nth(1).ok_or("which folder is the model in?")?;
    let clock = std::time::Instant::now();
    let ears = |name| std::env::args().nth(2).map(|style| erle_tidy::Ears { name, style: if style == "prose" { "prose" } else { "casual" } });
    let name = if std::env::args().nth(3).as_deref() == Some("parakeet") { "parakeet" } else { "qwen3" };
    let tidy = match ears(name) {
        Some(cuts) => erle_tidy::Tidy::with(folder.as_ref(), cuts, erle_tidy::Ears { name: "parakeet", style: "prose" })?,
        None => erle_tidy::Tidy::open(folder.as_ref())?,
    };
    eprintln!("opened in {} ms", clock.elapsed().as_millis());
    for line in std::io::stdin().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let clock = std::time::Instant::now();
        let out = tidy.tidy(&line)?;
        println!("{line}\n  {out}\n  {:.0} ms", clock.elapsed().as_secs_f64() * 1000.0);
    }
    Ok(())
}
