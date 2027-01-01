//! What the phone does itself, with no laptop and no network. The app starts this and writes one
//! question a line, in JSON; each gets one line back.
//!
//!   {"names": "ingred = Ingrid"}   how the writer spells: used from here on    {}
//!   {"typing": "/a/folder"}        where the model for typing is, once          {}
//!   {"check": "teh river"}         what may be wrong in it, as `/check` says   {"found": [...], "passives": [...]}
//!   {"turn": "It was broken.", "at": 3, "who": "Tom"}   the sentence with who did it    {"start", "end", "text"}
//!   {"others": "I am able.", "start": 5, "end": 9}      other words for one that is right    {"senses": [...]}
//!   {"learnt": [["runing", "running"], ...]}            what is worth remembering of them    {"lessons": [...]}
//!
//! What is checked can come from any app, so none of it is kept, written down or logged.

use erle_core::names::Table;
use erle_tidy::typing::{Fix, Typing};
use erle_writing::{Reads, Writing};
use serde_json::{json, Value};
use std::io::{BufRead, Write};

#[derive(Default)]
struct Phone {
    writing: Writing,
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
        let place = |key: &str| asked.get(key).and_then(Value::as_u64).unwrap_or_default() as usize;
        if let Some(words) = text("turn") {
            return erle_writing::turned(words, place("at"), text("who").unwrap_or_default());
        }
        if let Some(words) = text("others") {
            return erle_writing::others_told(words, place("start"), place("end"));
        }
        if let Some(pairs) = asked.get("learnt") {
            return erle_writing::learnt(pairs);
        }
        let Some(words) = text("check") else { return json!({}) };
        let here = self.typing.as_ref().map(Here);
        let (found, _) = self.writing.check(words, &self.names, here.as_ref().map(|h| h as &dyn Reads));
        erle_writing::told(words, &found)
    }
}

/// The model, where the app brought one.
struct Here<'a>(&'a Typing);

impl Reads for Here<'_> {
    fn read(&self, text: &str) -> Option<Vec<Fix>> {
        self.0.fixes(text).ok()
    }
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
        assert_eq!(phone.answer(r#"{"turn": "The cup was broken.", "at": 4, "who": "Tom"}"#)["text"], "Tom broke the cup.");
        assert_eq!(phone.answer(r#"{"others": "I am able.", "start": 5, "end": 9}"#)["senses"][0]["offers"][0], "capable");
        assert_eq!(phone.answer(r#"{"learnt": [["runing", "running"], ["stoped", "stopped"]]}"#)["lessons"][0]["name"], "Double the letter");
    }
}
