//! Spelling and grammar, checked here and nowhere else.
//!
//! This is what shows a count beside a field as you type. It has to be quick, and it must not
//! send what you type anywhere, so it is rules and a dictionary (Harper), not a model. It only
//! finds; nothing is changed until a suggestion is accepted.
//!
//! The style sheet comes first. A word you have said how to spell is never called a mistake, and
//! a word you have said is heard wrong is offered your spelling before any other.

use crate::names::Table;
use harper_core::linting::{Lint, LintGroup, LintKind, Linter, Suggestion};
use harper_core::spell::FstDictionary;
use harper_core::{Dialect, Document};
use std::collections::HashMap;
use std::sync::Arc;

/// What kind of thing was found, in the words the screen uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Spelling,
    Grammar,
    /// A capital, a comma, an apostrophe.
    Marks,
    /// From the style sheet: this is how you write it.
    Yours,
}

/// One thing found: where it is, what kind, why, and what could stand there.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// In characters, not bytes: what a text field counts in.
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
    pub why: String,
    pub offers: Vec<String>,
}

/// What was found, as it is told to a phone.
pub fn told(found: &[Found]) -> serde_json::Value {
    found.iter().map(|f| serde_json::json!({
        "start": f.start, "end": f.end, "why": f.why, "offers": f.offers,
        "kind": match f.kind { Kind::Spelling => "spelling", Kind::Grammar => "grammar", Kind::Marks => "marks", Kind::Yours => "yours" },
    })).collect()
}

/// Everything found in `text`, in the order it stands. Nothing of it is kept in memory.
pub fn check(text: &str, names: &Table) -> Vec<Found> {
    Checker::default().check(text, names)
}

/// For a window with a document open: the rules are loaded once, and a part that has not changed
/// is not checked again. It keeps what it has read, so the service must not hold one.
pub struct Checker {
    dict: Arc<FstDictionary>,
    rules: LintGroup,
    seen: HashMap<String, Vec<Found>>,
}

impl Default for Checker {
    fn default() -> Self {
        let dict = FstDictionary::curated();
        Self { rules: LintGroup::new_curated(dict.clone(), Dialect::British), dict, seen: HashMap::new() }
    }
}

impl Checker {
    /// Parts remembered before starting again: more than any document has.
    const MOST: usize = 5000;

    pub fn check(&mut self, text: &str, names: &Table) -> Vec<Found> {
        if !self.seen.contains_key(text) {
            if self.seen.len() >= Self::MOST {
                self.seen.clear();
            }
            let found = self.lint(text);
            self.seen.insert(text.to_string(), found);
        }
        let chars: Vec<char> = text.chars().collect();
        let word = |f: &Found| chars[f.start..f.end].iter().collect::<String>();
        let mut found = names.heard_in(text);
        for one in &self.seen[text] {
            // The style sheet has the last word: what it covers, and what it spells, is not found again.
            let covered = found.iter().any(|y| y.kind == Kind::Yours && one.start < y.end && y.start < one.end);
            let yours = one.kind == Kind::Spelling && names.spells(&word(one));
            // One place, one thing: a capital and a spelling on the same word are the same fix.
            let twice = found.iter().any(|y| y.start == one.start && y.end == one.end);
            if !(covered || yours || twice || one.offers.is_empty()) {
                found.push(one.clone());
            }
        }
        found.sort_by_key(|f| f.start);
        found
    }

    /// Keep nothing of what was read. The rules stay loaded.
    pub fn forget(&mut self) {
        self.seen.clear();
    }

    /// What the rules and the dictionary find, before the style sheet is asked.
    fn lint(&mut self, text: &str) -> Vec<Found> {
        let doc = Document::new_plain_english(text, &self.dict);
        let found = |lint: Lint| Found {
            start: lint.span.start,
            end: lint.span.end,
            kind: match lint.lint_kind {
                LintKind::Spelling => Kind::Spelling,
                LintKind::Capitalization | LintKind::Punctuation | LintKind::Formatting => Kind::Marks,
                _ => Kind::Grammar,
            },
            why: lint.message,
            offers: lint.suggestions.iter().filter_map(|s| match s {
                Suggestion::ReplaceWith(to) => Some(to.iter().collect()),
                _ => None,
            }).take(3).collect(),
        };
        self.rules.lint(&doc).into_iter().map(found).collect()
    }
}

/// `text` with one thing found put right by its offer number `pick`.
pub fn accept(text: &str, found: &Found, pick: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let Some(offer) = found.offers.get(pick) else { return text.to_string() };
    chars[..found.start].iter().chain(offer.chars().collect::<Vec<_>>().iter()).chain(chars[found.end..].iter()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str, names: &Table) -> Vec<(String, Kind, String)> {
        let chars: Vec<char> = text.chars().collect();
        check(text, names).into_iter().map(|f| (chars[f.start..f.end].iter().collect(), f.kind, f.offers.first().cloned().unwrap_or_default())).collect()
    }

    #[test]
    fn a_word_spelled_wrong_is_found_with_the_right_one_first() {
        let found = kinds("Happy birtday to you.", &Table::default());
        assert_eq!(found, [("birtday".to_string(), Kind::Spelling, "birthday".to_string())]);
    }

    #[test]
    fn its_and_their_are_grammar_or_marks_and_not_spelling() {
        let found = kinds("I think its a big job. Their going to see it.", &Table::default());
        assert!(found.iter().any(|(w, k, to)| w == "its" && *k != Kind::Spelling && to == "it's"), "{found:?}");
        assert!(found.iter().any(|(w, k, _)| w == "Their" && *k == Kind::Grammar), "{found:?}");
    }

    #[test]
    fn a_clean_sentence_finds_nothing() {
        assert_eq!(check("We do not reprice until April.", &Table::default()), []);
    }

    #[test]
    fn your_spelling_of_a_name_is_not_a_mistake() {
        let names = Table::parse("ingred = Fjordly");
        assert!(kinds("Fjordly has the list.", &names).is_empty());
        assert!(!kinds("Fjordly has the list.", &Table::default()).is_empty());
    }

    #[test]
    fn a_name_heard_wrong_is_offered_your_spelling_and_nothing_else() {
        let names = Table::parse("ingred = Ingrid");
        assert_eq!(kinds("I met ingred today.", &names), [("ingred".to_string(), Kind::Yours, "Ingrid".to_string())]);
    }

    #[test]
    fn accepting_puts_the_offer_where_the_word_was() {
        let text = "Happy birtday to you.";
        let found = check(text, &Table::default());
        assert_eq!(accept(text, &found[0], 0), "Happy birthday to you.");
        assert_eq!(accept(text, &found[0], 99), text);
    }

    #[test]
    fn places_are_counted_in_letters_so_an_accent_before_does_not_move_them() {
        let text = "Café: happy birtday.";
        let found = check(text, &Table::default());
        let at = found.iter().find(|f| f.kind == Kind::Spelling).unwrap();
        assert_eq!(text.chars().skip(at.start).take(at.end - at.start).collect::<String>(), "birtday");
    }

    #[test]
    fn a_checker_that_remembers_finds_what_a_new_one_finds() {
        let mut one = Checker::default();
        let names = Table::parse("ingred = Ingrid");
        for text in ["I met ingred today.", "Happy birtday to you.", "Its a small path. Its a small path.", "I met ingred today."] {
            for names in [&names, &Table::default()] {
                assert_eq!(one.check(text, names), check(text, names), "{text}");
            }
        }
    }
}
