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
use harper_core::spell::{Dictionary, FstDictionary};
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
    /// It can be right, and something else is likelier. The writer is asked, and nothing is called wrong.
    Doubt,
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
    /// Whether the first offer can be taken unseen, with all the others in a text.
    pub sure: bool,
}

/// What was found, as it is told to a phone.
pub fn told(found: &[Found]) -> serde_json::Value {
    found.iter().map(|f| serde_json::json!({
        "start": f.start, "end": f.end, "why": f.why, "offers": f.offers, "sure": f.sure,
        "kind": match f.kind { Kind::Spelling => "spelling", Kind::Grammar => "grammar", Kind::Marks => "marks", Kind::Yours => "yours", Kind::Doubt => "doubt" },
    })).collect()
}

/// The other way: what a service told, for a window on the same computer.
pub fn heard(told: &serde_json::Value) -> Vec<Found> {
    let one = |f: &serde_json::Value| {
        Some(Found {
            start: f["start"].as_u64()? as usize,
            end: f["end"].as_u64()? as usize,
            why: f["why"].as_str()?.into(),
            offers: f["offers"].as_array()?.iter().filter_map(|o| Some(o.as_str()?.to_string())).collect(),
            sure: f["sure"].as_bool().unwrap_or(false),
            kind: match f["kind"].as_str()? { "spelling" => Kind::Spelling, "marks" => Kind::Marks, "yours" => Kind::Yours, "doubt" => Kind::Doubt, _ => Kind::Grammar },
        })
    };
    told.as_array().into_iter().flatten().filter_map(one).collect()
}

/// Everything found in `text`, in the order it stands. Nothing of it is kept in memory.
pub fn check(text: &str, names: &Table) -> Vec<Found> {
    Checker::default().check(text, names)
}

/// Rules about how somebody else would have put it. Nothing they find is a mistake, and what is
/// written here is to sound like whoever writes it: "gonna" stays, "very good" does not become
/// "excellent", and no dash is made longer. The rules that write out what was shortened ("ctrl",
/// "btw") are left out with them.
const TASTE: &[&str] = &[
    "AvoidAndAlso", "AvoidCurses", "CompoundNouns", "CondenseAllThe", "Dashes", "DayOneNames", "EllipsisLength", "Excellent", "FatalOutcome",
    "FillerWords", "FootInchMinuteSecondSymbols", "Freezing", "Gonna", "Gotta", "Hedging", "LongSentences", "NumericRangeEnDash", "OkToOkay",
    "OxfordComma", "RedundantThat", "Regionalisms", "SendAnEmailTo", "Starving", "UpdatePlaceNames", "UseEllipsisCharacter", "VeryMuchSo",
    "VeryUnique", "Wanna",
];

/// Rules that were wrong nearly every time in fifty thousand words of recorded talk.
const WRONG: &[&str] = &["FindOut", "MassNouns", "ProgressiveNeedsBe", "TheirToThere", "Therein", "ThisTypeOfThing", "ToTwoToo"];

/// Rules that print what they read. The service checks what is written in any app, and its log
/// holds no words.
const PRINTS: &[&str] = &["ChickenAndEgg", "ExpandIme", "LookingForwardTo", "SeemsLikeAdjective"];

/// For a window with a document open: the rules are loaded once, and a part that has not changed
/// is not checked again. It keeps what it has read until it is told to `forget`, so whoever checks
/// what is written in any app tells it that after each text.
pub struct Checker {
    dict: Arc<FstDictionary>,
    rules: LintGroup,
    seen: HashMap<String, Vec<Found>>,
}

impl Default for Checker {
    fn default() -> Self {
        let dict = FstDictionary::curated();
        let mut rules = LintGroup::new_curated(dict.clone(), Dialect::British);
        for (rule, says) in rules.all_descriptions().into_iter().map(|(rule, says)| (rule.to_string(), says.to_string())).collect::<Vec<_>>() {
            if [TASTE, WRONG, PRINTS].concat().contains(&rule.as_str()) || rule.starts_with("Expand") || says.starts_with("Expands ") {
                rules.config.set_rule_enabled(rule, false);
            }
        }
        Self { rules, dict, seen: HashMap::new() }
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

    /// `found` with what a model says about the typing, which is surer than a dictionary about
    /// which word was meant. What is not English, a name, or on the style sheet stays as it is.
    pub fn with_typing(&self, text: &str, found: Vec<Found>, typed: Vec<Found>, names: &Table) -> Vec<Found> {
        let chars: Vec<char> = text.chars().collect();
        // A sentence can be so misspelt that it reads as no language, so it is judged as it was meant.
        let (mut meant, mut places) = (Vec::new(), Vec::new());
        let mut at = 0;
        for one in &typed {
            meant.extend(&chars[at..one.start]);
            places.push(meant.len());
            meant.extend(one.offers[0].chars());
            at = one.end;
        }
        meant.extend(&chars[at..]);
        let others = crate::tongue::others(&meant, |word| self.dict.contains_word(word));
        let mut out: Vec<Found> = typed
            .into_iter()
            .zip(places)
            .filter(|(one, place)| {
                let word: String = chars[one.start..one.end].iter().collect();
                let yours = found.iter().any(|f| f.kind == Kind::Yours && f.start < one.end && one.start < f.end);
                let name = one.kind == Kind::Spelling && a_name(&chars, one.start, one.end, &one.offers, |word| self.dict.contains_exact_word(word));
                !(yours || name || names.spells(&word) || others.iter().any(|(from, to)| (*from..*to).contains(place)))
            })
            .map(|(one, _)| one)
            .collect();
        for one in found {
            // One answer, where the model has one. A list of words that look alike is no help.
            if !out.iter().any(|t| t.start < one.end && one.start < t.end) {
                out.push(one);
            }
        }
        out.sort_by_key(|f| f.start);
        out
    }

    /// Keep nothing of what was read. Harper remembers too, what it said of the last thousand pieces and each word it did
    /// not know, and cannot be asked to forget. So the rules are made anew, which takes some milliseconds: the dictionary
    /// stays loaded.
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// What the rules and the dictionary find, before the style sheet is asked.
    fn lint(&mut self, text: &str) -> Vec<Found> {
        let doc = Document::new_plain_english(text, &self.dict);
        let chars: Vec<char> = text.chars().collect();
        let others = crate::tongue::others(&chars, |word| self.dict.contains_word(word));
        let found = |lint: Lint| {
            if others.iter().any(|(from, to)| lint.span.start < *to && *from < lint.span.end) {
                return None;
            }
            let was = &chars[lint.span.start..lint.span.end];
            let offers = lint.suggestions.iter().take(3).map(|s| match s {
                Suggestion::ReplaceWith(to) => to.iter().collect(),
                Suggestion::InsertAfter(more) => was.iter().chain(more.iter()).collect(),
                Suggestion::Remove => String::new(),
            }).collect::<Vec<String>>();
            let kind = match lint.lint_kind {
                LintKind::Spelling => Kind::Spelling,
                LintKind::Capitalization | LintKind::Punctuation | LintKind::Formatting => Kind::Marks,
                _ => Kind::Grammar,
            };
            // "The dog wagged it's tail", and not "Anything goes, it's fine": there it says "it is".
            let before = chars[..lint.span.start].iter().rev().find(|c| !c.is_whitespace());
            if offers.iter().any(|o| o.eq_ignore_ascii_case("its")) && !before.is_some_and(|c| c.is_alphanumeric()) {
                return None;
            }
            if kind == Kind::Spelling && a_name(&chars, lint.span.start, lint.span.end, &offers, |word| self.dict.contains_exact_word(word)) {
                return None;
            }
            readable(&chars, Found { start: lint.span.start, end: lint.span.end, kind, why: lint.message, offers, sure: false })
        };
        let all: Vec<(Found, bool)> = slips(&chars).into_iter().map(|one| (one, false)).chain(self.rules.lint(&doc).into_iter().filter_map(found)).collect();
        // A sign waits for the word beside it to be put right.
        let first = |one: &Found| !all.iter().any(|(other, wider)| !wider && one.start < other.end && other.start < one.end);
        all.iter().filter(|(one, wider)| !wider || first(one)).map(|(one, _)| one.clone()).collect()
    }
}

/// Two slips Harper's own rules are not to be trusted with: "their is", and "looking forward to
/// see you".
fn slips(text: &[char]) -> Vec<Found> {
    const DO: &[(&str, &str)] = &[
        ("see", "seeing"), ("meet", "meeting"), ("hear", "hearing"), ("work", "working"), ("get", "getting"), ("go", "going"), ("be", "being"),
        ("have", "having"), ("talk", "talking"), ("speak", "speaking"), ("read", "reading"), ("try", "trying"), ("start", "starting"),
        ("visit", "visiting"), ("come", "coming"), ("learn", "learning"), ("discuss", "discussing"), ("join", "joining"), ("receive", "receiving"),
    ];
    let mut words: Vec<(usize, usize, String)> = Vec::new();
    let mut at = 0;
    for run in text.split(|c| !(c.is_alphanumeric() || matches!(c, '\'' | '’'))) {
        if !run.is_empty() {
            words.push((at, at + run.len(), run.iter().collect::<String>().to_lowercase().replace('’', "'")));
        }
        at += run.len() + 1;
    }
    let found = |start, end, why: &str, offer: String| Found { start, end, kind: Kind::Grammar, why: why.to_string(), offers: vec![offer], sure: false };
    let mut out = Vec::new();
    for (i, (start, end, word)) in words.iter().enumerate() {
        let said = |back: usize| i.checked_sub(back).map_or("", |i| words[i].2.as_str());
        let next = words.get(i + 1).filter(|n| n.0 == end + 1).map_or("", |n| n.2.as_str());
        if word == "their" && matches!(next, "is" | "are" | "was" | "were" | "isn't" | "aren't" | "wasn't" | "weren't") {
            out.push(found(*start, *end, "There, as in here and there", if text[*start].is_uppercase() { "There" } else { "there" }.to_string()));
        }
        if said(1) == "to" && said(2) == "forward" && matches!(said(3), "look" | "looks" | "looking" | "looked") {
            if let Some((_, doing)) = DO.iter().find(|(verb, _)| verb == word) {
                out.push(found(*start, *end, "Looking forward to doing it", (*doing).to_string()));
            }
        }
    }
    out
}

/// Whether a word in no dictionary is somebody's name, or a place's: it has a capital, and either
/// a letter English does not have, or it stands inside a sentence and is not close to a name that
/// is known ("Wedensday" is).
fn a_name(text: &[char], start: usize, end: usize, offers: &[String], known: impl Fn(&[char]) -> bool) -> bool {
    let word = &text[start..end];
    if !word[0].is_uppercase() || word[1..].iter().any(|c| c.is_uppercase()) {
        return false;
    }
    let before = text[..start].iter().rev().find(|c| !matches!(c, ' ' | '"' | '“' | '\'' | '(' | '*' | '_'));
    let inside = before.is_some_and(|c| c.is_alphanumeric() || matches!(c, ',' | ';' | '’'));
    let like = offers.first().is_some_and(|first| {
        let first: Vec<char> = first.chars().collect();
        let small: Vec<char> = first.iter().flat_map(|c| c.to_lowercase()).collect();
        !known(&small) && apart(word, &first) <= 2
    });
    word.iter().any(|c| !c.is_ascii()) || (inside && !like)
}

/// How many letters differ between two words: put in, left out, or another one. Two that changed
/// places are two.
fn apart(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut last = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let here = (last + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            last = std::mem::replace(&mut row[j + 1], here);
        }
    }
    row[b.len()]
}

/// A finding as somebody can read it, and whether it had to be made wider: a comma or a space on
/// its own is shown with the words it stands between. One space or two looks the same, so that is
/// not a finding.
fn readable(text: &[char], mut found: Found) -> Option<(Found, bool)> {
    let says = |s: &str| s.chars().any(char::is_alphanumeric);
    let was: String = text[found.start..found.end].iter().collect();
    if was.trim().is_empty() && found.offers.iter().any(|o| !o.is_empty() && o.trim().is_empty()) {
        return None;
    }
    if says(&was) && found.offers.iter().all(|o| says(o)) {
        return Some((found, false));
    }
    let word = |c: &&char| !c.is_whitespace();
    let gap = |c: &&char| c.is_whitespace() && **c != '\n';
    let mut before = text[..found.start].iter().rev().take_while(word).count();
    let mut after = text[found.end..].iter().take_while(word).count();
    if before + after == 0 {
        // A word that goes, takes one of the spaces around it along.
        let beside = |rest: &mut dyn Iterator<Item = &char>| {
            let mut rest = rest.peekable();
            let mut long = 0;
            while rest.next_if(|c| gap(c)).is_some() { long += 1 }
            while rest.next_if(|c| word(c)).is_some() { long += 1 }
            long
        };
        after = beside(&mut text[found.end..].iter());
        if after == 0 {
            before = beside(&mut text[..found.start].iter().rev());
        }
    }
    let lead: String = text[found.start - before..found.start].iter().collect();
    let tail: String = text[found.end..found.end + after].iter().collect();
    for offer in &mut found.offers {
        *offer = if offer.is_empty() && before + after > 0 && lead.trim() == lead && tail.trim_start() != tail {
            tail.trim_start().to_string()
        } else {
            format!("{lead}{offer}{tail}").trim_end().to_string()
        };
    }
    found.start -= before;
    found.end += after;
    Some((found, true))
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
    fn how_you_put_it_is_not_a_mistake() {
        for text in [
            "I'm gonna call you, I wanna hear it.", "The food was very good and it was very cold outside.", "We need eggs, milk and bread.",
            "It works - most days -- and then it stops...", "Wait 5 min, and tell the govt office.", "I would argue that it is very unique, so to speak.",
            "It was a damn good day, and also a long one.", "Read pages 12-14 of it.",
        ] {
            assert_eq!(kinds(text, &Table::default()), [], "{text}");
        }
    }

    #[test]
    fn a_name_nobody_has_told_it_about_is_not_a_mistake() {
        for name in ["Bjørn", "Kjersti", "Øyvind", "Torbjørn", "Ragnhild", "Siobhan", "Geir", "Tromsø"] {
            assert_eq!(kinds(&format!("We told {name} about it."), &Table::default()), [], "{name}");
        }
        assert_eq!(kinds("Bjørn told us about it.", &Table::default()), []);
        for (slip, right) in [("Wedensday", "Wednesday"), ("Norwegain", "Norwegian"), ("Lodnon", "London"), ("Febuary", "February"), ("Ingird", "Ingrid")] {
            assert_eq!(kinds(&format!("We told {slip} about it."), &Table::default()), [(slip.to_string(), Kind::Spelling, right.to_string())]);
        }
        assert_eq!(kinds("Definately not.", &Table::default()).len(), 1, "a word that begins a sentence has a capital anyway");
    }

    #[test]
    fn another_language_is_not_english_spelled_wrong() {
        assert_eq!(kinds("Hei! Vi går , og så kommer vi. Kan du ringe meg?", &Table::default()), []);
        assert_eq!(kinds("Vi er her. Happy birtday to you.", &Table::default()).len(), 1);
        let names = Table::parse("ingred = Ingrid");
        assert_eq!(kinds("Hei, er ingred der?", &names), [("ingred".to_string(), Kind::Yours, "Ingrid".to_string())]);
    }

    #[test]
    fn slips_people_make_are_found_and_what_is_right_is_not() {
        for (text, was, to) in [
            ("Their is a problem here.", "Their", "There"),
            ("I think their was a boat.", "their", "there"),
            ("I am looking forward to see you.", "see", "seeing"),
            ("The dog wagged it's tail.", "it's", "its"),
            ("He is taller then me.", "then", "than"),
            ("I could of gone.", "could of", "could have"),
            ("She don't know.", "don't", "doesn't"),
        ] {
            assert_eq!(kinds(text, &Table::default()).iter().map(|f| (f.0.as_str(), f.2.as_str())).collect::<Vec<_>>(), [(was, to)], "{text}");
        }
        for text in [
            "It's real easy to get there.", "As with anything, it's preparation.", "It's their right to say so.", "Most of them were, not in their right mind.",
            "I look forward to the see-saw.", "We grow carrots, and that sort of goes to waste.", "And right from day one, she was teaching me.",
            "You are going to find out for yourself.", "I have interesting conversations with a lot of these people.", "Every flower bed here is mine.",
        ] {
            assert_eq!(kinds(text, &Table::default()), [], "{text}");
        }
    }

    #[test]
    fn every_rule_left_out_is_one_there_is() {
        let rules = LintGroup::new_curated(FstDictionary::curated(), Dialect::British);
        for rule in [TASTE, WRONG, PRINTS].concat() {
            assert!(rules.all_descriptions().contains_key(rule), "{rule}");
        }
    }

    #[test]
    fn a_comma_is_found_and_shown_with_the_words_beside_it() {
        for (text, was, to) in [
            ("However we are going to Oslo.", "However", "However,"),
            ("He came home , and slept.", "home ,", "home,"),
            ("It is raining,but we go.", "raining,but", "raining, but"),
        ] {
            assert_eq!(kinds(text, &Table::default()), [(was.to_string(), Kind::Marks, to.to_string())], "{text}");
        }
        assert_eq!(kinds("I said that  we would go.", &Table::default()), [], "two spaces look like one");
    }

    #[test]
    fn a_comma_waits_for_the_word_beside_it() {
        let found = kinds("A happy birtday,but late.", &Table::default());
        assert_eq!(found, [("birtday".to_string(), Kind::Spelling, "birthday".to_string())]);
    }

    #[test]
    fn a_word_that_goes_takes_a_space_along() {
        let goes = |text: &str, word: &str| {
            let start = text.find(word).unwrap();
            let found = Found { start, end: start + word.len(), kind: Kind::Grammar, why: String::new(), offers: vec![String::new()], sure: false };
            accept(text, &readable(&text.chars().collect::<Vec<_>>(), found).unwrap().0, 0)
        };
        assert_eq!(goes("We really went.", "really"), "We went.");
        assert_eq!(goes("We went really", "really"), "We went");
        assert_eq!(goes("really", "really"), "");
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
        one.forget();
        assert_eq!(one.check("I met ingred on her birtday, and its a big path.", &names), check("I met ingred on her birtday, and its a big path.", &names));
    }

    #[test]
    fn what_is_told_is_what_is_heard() {
        let found = check("Teh lira droped, i think.", &Table::parse("lira = Lira"));
        assert!(found.len() > 2);
        assert_eq!(heard(&told(&found)), found);
    }

    #[test]
    fn a_model_is_believed_about_typing_and_not_about_names_or_norwegian() {
        let mut checker = Checker::default();
        let names = Table::parse("ingred = Ingrid");
        let mut said = |text: &str, was: &str, to: &str| {
            let start = text[..text.find(was).unwrap()].chars().count();
            let typed = vec![Found { start, end: start + was.chars().count(), kind: Kind::Spelling, why: String::new(), offers: vec![to.into()], sure: true }];
            let found = checker.check(text, &names);
            checker.with_typing(text, found, typed, &names).into_iter().filter(|f| f.sure).map(|f| f.offers[0].clone()).collect::<Vec<_>>()
        };
        assert_eq!(said("We went to teh river.", "teh", "the"), ["the"]);
        assert_eq!(said("I asked Siobhan about it.", "Siobhan", "slogan"), [""; 0]);
        assert_eq!(said("I met ingred there.", "ingred", "ingrained"), ["Ingrid"]);
        assert_eq!(said("Vi møtes på torsdag snd fredag.", "snd", "and"), [""; 0]);
        // Hardly a word of it is known until it is put right.
        assert_eq!(said("wen dus hte kar cumm", "hte", "the"), ["the"]);
    }
}
