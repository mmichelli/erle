//! What the phone does itself, with no laptop and no network. The app starts this and writes one
//! question a line, in JSON; each gets one line back.
//!
//!   {"names": "ingred = Ingrid"}   how the writer spells: used from here on    {}
//!   {"check": "teh river"}         what may be wrong in it, as `/check` says   {"found": [...]}
//!
//! What is checked can come from any app, so none of it is kept, written down or logged.

use erle_core::check::{self, Checker};
use erle_core::names::Table;
use serde_json::{json, Value};
use std::io::{BufRead, Write};

fn main() -> std::io::Result<()> {
    let (mut checker, mut names) = (Checker::default(), Table::parse(""));
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        writeln!(out, "{}", answer(&line?, &mut checker, &mut names))?;
        out.flush()?;
    }
    Ok(())
}

fn answer(line: &str, checker: &mut Checker, names: &mut Table) -> Value {
    let asked: Value = serde_json::from_str(line).unwrap_or_default();
    let text = |key: &str| asked.get(key).and_then(Value::as_str);
    if let Some(told) = text("names") {
        *names = Table::parse(told);
    }
    let Some(words) = text("check") else { return json!({}) };
    let found = checker.check(words, names);
    checker.forget();
    json!({"found": check::told(&found)})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_what_the_laptop_finds_and_spells_names_as_the_writer_does() {
        let (mut checker, mut names) = (Checker::default(), Table::parse(""));
        let mut ask = |line: Value| answer(&line.to_string(), &mut checker, &mut names);
        let found = ask(json!({"check": "We hold teh deals"}));
        assert_eq!((found["found"][0]["start"].as_u64(), found["found"][0]["offers"][0].as_str()), (Some(8), Some("the")));
        assert_eq!(ask(json!({"names": "ingred = Ingrid"})), json!({}));
        assert_eq!(ask(json!({"check": "I met ingred"}))["found"][0]["offers"], json!(["Ingrid"]));
        assert_eq!(answer("not json", &mut checker, &mut names), json!({}));
    }
}
