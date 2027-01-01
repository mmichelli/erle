//! What the phone does itself, with no laptop and no network. The app starts `erle-phone` and
//! writes one question a line, in JSON; each gets one line back. `erle-desk` answers the same
//! lines with this, so the checking is the same everywhere.
//!
//!   {"names": "ingred = Ingrid"}   how the writer spells: used from here on    {}
//!   {"typing": "/a/folder"}        where the model for typing is, once          {}
//!   {"check": "teh river"}         what may be wrong in it, as `/check` says   {"found": [...], "passives": [...]}
//!   {"said": "um hello", "english": true}   what the phone's own ears heard, written as the writer would    {"text": "Hello"}
//!   {"turn": "It was broken.", "at": 3, "who": "Tom"}   the sentence with who did it    {"start", "end", "text"}
//!   {"others": "I am able.", "start": 5, "end": 9}      other words for one that is right    {"senses": [...]}
//!   {"learnt": [["runing", "running"], ...]}            what is worth remembering of them    {"lessons": [...]}
//!
//! What is checked can come from any app, so none of it is kept, written down or logged.

use erle_core::names::Table;
use erle_core::pipe::Cleaner;
use erle_tidy::typing::{Fix, Typing};
use erle_writing::{Reads, Writing};
use serde_json::{json, Value};

/// One writer's checking: how they spell, and the model for typing if there is one.
#[derive(Default)]
pub struct Phone {
    writing: Writing,
    names: Table,
    typing: Option<Typing>,
}

impl Phone {
    /// The line back for one line asked.
    pub fn answer(&mut self, line: &str) -> Value {
        self.told(&serde_json::from_str(line).unwrap_or_default())
    }

    /// The same, for a line that is read already.
    pub fn told(&mut self, asked: &Value) -> Value {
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
        if let Some(heard) = text("said") {
            let english = asked.get("english").and_then(Value::as_bool).unwrap_or_default();
            return json!({"text": erle_core::pipe::tidy(heard, &Sounds(english), &self.names).map(|(_, written)| written).unwrap_or_default()});
        }
        let Some(words) = text("check") else { return json!({}) };
        let here = self.typing.as_ref().map(Here);
        let (found, _) = self.writing.check(words, &self.names, here.as_ref().map(|h| h as &dyn Reads));
        erle_writing::told(words, &found)
    }
}

/// What the laptop's model for tidying does, as far as it goes without one: the sounds that are no
/// words in English go. In another language they can be words, so there nothing does.
struct Sounds(bool);

impl Cleaner for Sounds {
    fn clean(&self, heard: &str) -> Option<String> {
        if !self.0 {
            return None;
        }
        let (mut written, mut begins): (Vec<String>, bool) = (Vec::new(), false);
        for word in heard.split_whitespace() {
            let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
            if matches!(&bare.to_lowercase()[..], "um" | "umm" | "uh" | "uhh" | "uhm" | "erm") && word.trim_start_matches(bare).chars().all(|c| matches!(c, ',' | '.' | '…')) {
                begins |= bare.starts_with('U') || bare.starts_with('E');
                // "I came, um. Then" still ends there.
                if let Some(last) = written.last_mut().filter(|last| word.ends_with('.') && last.ends_with(|c: char| c.is_alphanumeric() || c == ',')) {
                    *last = format!("{}.", last.trim_end_matches(','));
                }
                continue;
            }
            let mut letters = word.chars();
            written.push(match letters.next() {
                Some(first) if begins => first.to_uppercase().chain(letters).collect(),
                _ => word.to_string(),
            });
            begins = false;
        }
        Some(written.join(" "))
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
    fn what_the_phone_heard_is_tidied_without_a_model() {
        let mut phone = Phone::default();
        phone.answer(&json!({"names": "ingred = Ingrid"}).to_string());
        let mut said = |heard: &str, english: bool| phone.answer(&json!({"said": heard, "english": english}).to_string())["text"].as_str().unwrap().to_string();
        assert_eq!(said("Um, I met ingred, uh, on Friday.", true), "I met Ingrid, on Friday.");
        assert_eq!(said("I came, um. Then I left.", true), "I came. Then I left.");
        assert_eq!(said("The umbrella is not um-proof.", true), "The umbrella is not um-proof.");
        assert_eq!(said("Wir kommen um acht.", false), "Wir kommen um acht.");
        assert_eq!(said("um", true), "um", "what is left is never nothing");
        assert_eq!(said("", true), "");
    }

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
