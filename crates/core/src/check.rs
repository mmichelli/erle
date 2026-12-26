//! Spelling and grammar, checked here and nowhere else.
//!
//! This is what shows a count beside a field as you type. It has to be quick, and it must not
//! send what you type anywhere, so it is rules and a dictionary (Harper), not a model. It only
//! finds; nothing is changed until a suggestion is accepted.
//!
//! The style sheet comes first. A word you have said how to spell is never called a mistake, and
//! a word you have said is heard wrong is offered your spelling before any other.

use crate::names::Table;
use harper_core::linting::{LintGroup, LintKind, Linter};
use harper_core::spell::FstDictionary;
use harper_core::{Dialect, Document};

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

/// Everything found in `text`, in the order it stands.
pub fn check(text: &str, names: &Table) -> Vec<Found> {
    let chars: Vec<char> = text.chars().collect();
    let word = |f: &Found| chars[f.start..f.end].iter().collect::<String>();

    let mut found = names.heard_in(text);
    let dict = FstDictionary::curated();
    let doc = Document::new_plain_english(text, &dict);
    let mut rules = LintGroup::new_curated(dict, Dialect::British);
    for lint in rules.lint(&doc) {
        let kind = match lint.lint_kind {
            LintKind::Spelling => Kind::Spelling,
            LintKind::Capitalization | LintKind::Punctuation | LintKind::Formatting => Kind::Marks,
            _ => Kind::Grammar,
        };
        let one = Found {
            start: lint.span.start,
            end: lint.span.end,
            kind,
            why: lint.message,
            offers: lint.suggestions.iter().filter_map(|s| match s {
                harper_core::linting::Suggestion::ReplaceWith(to) => Some(to.iter().collect()),
                _ => None,
            }).take(3).collect(),
        };
        // The style sheet has the last word: what it covers, and what it spells, is not found again.
        let covered = found.iter().any(|y| y.kind == Kind::Yours && one.start < y.end && y.start < one.end);
        let yours = kind == Kind::Spelling && names.spells(&word(&one));
        // One place, one thing: a capital and a spelling on the same word are the same fix.
        let twice = found.iter().any(|y| y.start == one.start && y.end == one.end);
        if !(covered || yours || twice || one.offers.is_empty()) {
            found.push(one);
        }
    }
    found.sort_by_key(|f| f.start);
    found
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
}
