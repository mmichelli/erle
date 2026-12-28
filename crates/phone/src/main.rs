//! What the phone does itself, with no laptop and no network. The app starts this and writes one
//! question a line, in JSON; each gets one line back.
//!
//!   {"names": "ingred = Ingrid"}   how the writer spells: used from here on    {}
//!   {"typing": "/a/folder"}        where the model for typing is, once          {}
//!   {"check": "teh river"}         what may be wrong in it, as `/check` says   {"found": [...]}
//!
//! What is checked can come from any app, so none of it is kept, written down or logged.

use erle_core::check::{self, Checker, Found, Kind};
use erle_core::names::Table;
use erle_tidy::typing::{Fix, Slip, Typing};
use serde_json::{json, Value};
use std::io::{BufRead, Write};

#[derive(Default)]
struct Phone {
    checker: Checker,
    names: Table,
    typing: Option<Typing>,
}

fn main() -> std::io::Result<()> {
    let mut phone = Phone::default();
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        writeln!(out, "{}", phone.answer(&line?))?;
        out.flush()?;
    }
    Ok(())
}

impl Phone {
    fn answer(&mut self, line: &str) -> Value {
        let asked: Value = serde_json::from_str(line).unwrap_or_default();
        let text = |key: &str| asked.get(key).and_then(Value::as_str);
        if let Some(told) = text("names") {
            self.names = Table::parse(told);
        }
        if let Some(folder) = text("typing") {
            // Without it the dictionary and the rules still work.
            self.typing = Typing::open(folder.as_ref()).ok();
        }
        let Some(words) = text("check") else { return json!({}) };
        let mut found = self.checker.check(words, &self.names);
        self.checker.forget();
        if let Some(fixes) = self.typing.as_ref().and_then(|t| t.fixes(words).ok()) {
            found = self.checker.with_typing(words, found, fixes.into_iter().map(as_found).collect(), &self.names);
        }
        // The dictionary asks a question about each word. The wave has asked it already.
        found.iter_mut().filter(|f| f.kind == Kind::Spelling).for_each(|f| f.why = "Spelling".into());
        json!({"found": check::told(&found)})
    }
}

fn as_found(fix: Fix) -> Found {
    let (kind, why) = match fix.slip {
        Slip::Spelling => (Kind::Spelling, "Spelling"),
        Slip::Alike => (Kind::Grammar, "Sounds the same"),
        Slip::Other => (Kind::Grammar, "Another word"),
        Slip::Space => (Kind::Marks, "Two words"),
        Slip::Mark => (Kind::Marks, "Apostrophe"),
        Slip::Comma => (Kind::Marks, "Comma"),
    };
    Found { start: fix.start, end: fix.end, kind, why: why.into(), offers: vec![fix.to], sure: true }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_what_the_laptop_finds_and_spells_names_as_the_writer_does() {
        let mut phone = Phone::default();
        let mut ask = |line: Value| phone.answer(&line.to_string());
        let found = ask(json!({"check": "We hold teh deals"}));
        assert_eq!((found["found"][0]["start"].as_u64(), found["found"][0]["offers"][0].as_str()), (Some(8), Some("the")));
        assert_eq!(ask(json!({"names": "ingred = Ingrid"})), json!({}));
        assert_eq!(ask(json!({"check": "I met ingred"}))["found"][0]["offers"], json!(["Ingrid"]));
        assert_eq!(ask(json!({"typing": "/nowhere"})), json!({}));
        assert_eq!(phone.answer("not json"), json!({}));
    }
}
