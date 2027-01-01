//! Not built yet: every question gets an answer with nothing in it.

use std::io::{BufRead, Write};

fn main() -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let asked: serde_json::Value = serde_json::from_str(&line?).unwrap_or_default();
        let mut answer = serde_json::json!({});
        if let Some(id) = asked.get("id") {
            answer["id"] = id.clone();
        }
        writeln!(out, "{answer}")?;
        out.flush()?;
    }
    Ok(())
}
