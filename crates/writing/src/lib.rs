//! What is found in something somebody wrote: the dictionary and the rules, what the model says of it, and what is
//! known about names, brands, short words and American spelling. The laptop and the phone both answer with this.
//!
//! Nothing of a text is kept here, written down or logged.

use erle_core::check::{Checker, Found, Kind};
use erle_core::names::Table;
use erle_tidy::typing::{Fix, Slip};

mod american;
mod apostrophe;
mod brands;
pub mod cause;
mod forms;
pub mod meanings;
pub mod others;
mod short;
mod telling;
pub mod voice;

pub use telling::{learnt, others_told, told, turned};

/// A model that says what was meant where something was typed wrong. Nothing while it is not here.
pub trait Reads: Send + Sync {
    fn read(&self, text: &str) -> Option<Vec<Fix>>;
}

/// The dictionary and the rules, loaded once.
#[derive(Default)]
pub struct Writing {
    checker: Checker,
}

impl Writing {
    /// What is found in `text`, in the order it stands, and whether the model said anything. Without one only the
    /// dictionary and the rules answer.
    ///
    /// A word that lacks its apostrophe can make the word beside it look wrong: "hows it going" was read as "how is
    /// going". So the text is also read with the apostrophe put back, and where that clears up what is beside it, the
    /// apostrophe was all that was missing. Else it is only one of the things that are offered.
    pub fn check(&mut self, text: &str, names: &Table, model: Option<&dyn Reads>) -> (Vec<Found>, bool) {
        let all = self.read(text, names, model);
        // Nothing of the text is kept.
        self.checker.forget();
        all
    }

    fn read(&mut self, text: &str, names: &Table, model: Option<&dyn Reads>) -> (Vec<Found>, bool) {
        let read = |text: &str| model.and_then(|m| m.read(text));
        let fixes = read(text);
        let said = fixes.is_some();
        let mut found = self.look(text, names, fixes);
        its_before_a_number(text, &mut found);
        let bare = apostrophe::missing(text, names);
        if bare.is_empty() {
            apostrophe::keep_the_not(text, &mut found);
            found.sort_by_key(|f| f.start);
            return (found, said);
        }
        let put_back = whole(text, &bare);
        let again = self.look(&put_back, names, read(&put_back));

        // What is found is counted in letters.
        let letters = |byte: usize| text[..byte].chars().count();
        for (n, word) in bare.iter().enumerate() {
            let (start, end, to) = (letters(word.start), letters(word.end), word.whole(text));
            let on = |f: &Found| f.start < end && f.end > start;
            if found.iter().any(|f| on(f) && f.sure && f.offers.iter().any(|o| o.contains('\''))) {
                continue;
            }
            // Sure to be wrong, right beside it. The apostrophes that were put back moved everything after them.
            let beside = |f: &Found, start: usize, end: usize| f.sure && (f.end + 1 == start || f.start == end + 1);
            let clears = found.iter().any(|f| beside(f, start, end)) && !again.iter().any(|f| beside(f, start + n, end + n + 1));
            if clears {
                found.retain(|f| !on(f) && !beside(f, start, end));
                found.push(Found { start, end, kind: Kind::Marks, why: "Apostrophe".into(), offers: vec![to], sure: true });
            } else if let Some(f) = found.iter_mut().find(|f| f.start == start && f.end == end) {
                // What is sure stays first.
                f.offers.retain(|o| *o != to);
                f.offers.insert(usize::from(f.sure).min(f.offers.len()), to);
            } else if !found.iter().any(on) {
                found.push(Found { start, end, kind: Kind::Marks, why: "Apostrophe".into(), offers: vec![to], sure: false });
            }
        }
        apostrophe::keep_the_not(text, &mut found);
        found.sort_by_key(|f| f.start);
        (found, said)
    }

    fn look(&mut self, text: &str, names: &Table, fixes: Option<Vec<Fix>>) -> Vec<Found> {
        let checker = &mut self.checker;
        let mut found = checker.check(text, names);
        if let Some(fixes) = fixes {
            let fixes = fixes.into_iter().filter(|f| !matches!(f.slip, Slip::Ask) || asks(text, f.start)).map(|f| unasked(text, f));
            let (people, fixes): (Vec<Fix>, Vec<Fix>) = fixes.partition(|f| f.slip == Slip::Name);
            // The dictionary does not know everybody.
            found.retain(|f| f.kind != Kind::Spelling || people.iter().all(|n| n.end <= f.start || n.start >= f.end));
            let (mut doubts, typed): (Vec<Found>, Vec<Found>) = fixes.into_iter().map(as_found).map(|f| Found { sure: f.sure && !(f.why == MISSING && a_scrap(text, f.start)), ..f }).partition(|f| f.kind == Kind::Doubt);
            found = checker.with_typing(text, found, typed, names);
            // A rule that asks about the same word has one more answer to the same question.
            for doubt in &mut doubts {
                let same = |f: &Found| (f.start, f.end) == (doubt.start, doubt.end) && f.kind == Kind::Grammar && !f.sure;
                if let Some(rule) = found.iter().position(same) {
                    let more = found.remove(rule).offers.into_iter().filter(|o| !doubt.offers.contains(o)).collect::<Vec<_>>();
                    doubt.offers.extend(more);
                    doubt.offers.truncate(3);
                }
            }
            // Whatever else was found there is surer.
            let doubts = checker.with_typing(text, Vec::new(), doubts, names);
            let alone = |d: &Found| found.iter().all(|f| f.end <= d.start || f.start >= d.end);
            let alone: Vec<Found> = doubts.into_iter().filter(alone).collect();
            found.extend(alone);
            found.sort_by_key(|f| f.start);
        }
        found.iter_mut().filter(|f| beside_it(text, f)).for_each(|f| (f.kind, f.sure, f.why) = (Kind::Marks, true, "Apostrophe".into()));
        // The rules can also stumble over the letter that is left after it.
        let whole: Vec<(usize, usize)> = found.iter().filter(|f| beside_it(text, f)).map(|f| (f.start, f.end)).collect();
        found.retain(|f| whole.iter().all(|&(start, end)| (f.start, f.end) == (start, end) || f.end <= start || f.start >= end));
        found.iter_mut().filter(|f| f.kind == Kind::Spelling).for_each(|f| f.why = "Spelling".into());
        found.iter_mut().filter(|f| f.why == MATCH).for_each(|f| f.why = together(text, f).unwrap_or_else(|| f.why.clone()));
        found.iter_mut().for_each(|f| teach(text, f));
        short::put_right(text, &mut found, |word| names.spells(word));
        brands::put_right(text, &mut found, |word| names.spells(word));
        brands::offer_listed(text, &mut found);
        brands::keep_the_side(text, &mut found);
        brands::be_kind(text, &mut found);
        brands::ask_which(text, &mut found);
        american::leave(text, &mut found);
        found.retain(|f| !a_cheque(text, f));
        // Who works "lates" has written what they meant.
        found.iter_mut().filter(|f| written(text, f).eq_ignore_ascii_case("lates")).for_each(|f| f.sure = false);
        found.iter_mut().for_each(|f| because(text, f));
        found
    }
}

/// "Like its 1999": before a number, "its" is nearly always "it's". It can be right ("its 1999 budget"),
/// so it is asked and not changed.
fn its_before_a_number(text: &str, found: &mut Vec<Found>) {
    let letters: Vec<char> = text.chars().collect();
    let word = |at: usize| at == 0 || !letters[at - 1].is_alphanumeric() && letters[at - 1] != '\'' && letters[at - 1] != '’';
    for start in 0..letters.len().saturating_sub(4) {
        let its = letters[start..start + 3].iter().collect::<String>();
        if !its.eq_ignore_ascii_case("its") || !word(start) || letters[start + 3] != ' ' || !letters[start + 4].is_ascii_digit() {
            continue;
        }
        if found.iter().any(|f| f.start < start + 3 && f.end > start) {
            continue;
        }
        let to = format!("{}'s", &its[..2]);
        found.push(Found { start, end: start + 3, kind: Kind::Marks, why: "Apostrophe".into(), offers: vec![to], sure: false });
    }
}

/// "That;s": the key beside the apostrophe. A semicolon never stands inside a word, so this is sure.
fn beside_it(text: &str, found: &Found) -> bool {
    let was: String = text.chars().skip(found.start).take(found.end - found.start).collect();
    was.contains(';') && found.offers.first().is_some_and(|to| to.replace('’', "'") == was.replace(';', "'"))
}

/// The words a question begins with. A title or a line of a list has no full stop either, and the
/// model takes those for questions too.
const ASKING: &[&str] = &[
    "who", "whom", "whose", "what", "which", "where", "when", "why", "how", "is", "are", "am", "was", "were", "do", "does",
    "did", "can", "could", "will", "would", "shall", "should", "may", "might", "must", "have", "has", "had", "isn't",
    "aren't", "wasn't", "weren't", "don't", "doesn't", "didn't", "can't", "couldn't", "won't", "wouldn't", "shouldn't",
    "haven't", "hasn't",
];

/// Whether the sentence that holds this place begins as a question does.
fn asks(text: &str, place: usize) -> bool {
    let before: String = text.chars().take(place).collect();
    let sentence = before.rsplit(['.', '!', '?', '\n']).next().unwrap_or("");
    let first = sentence.split_whitespace().find(|word| word.chars().any(char::is_alphabetic)).unwrap_or("");
    let first = first.trim_matches(|c: char| !c.is_alphabetic()).to_lowercase().replace('’', "'");
    ASKING.contains(&first.as_str())
}

/// A last word that is spelt wrong can come back with a question mark too. Where nothing is asked, only the word is put
/// right, and the stop that was written stays.
fn unasked(text: &str, mut fix: Fix) -> Fix {
    let was: String = text.chars().skip(fix.start).take(fix.end - fix.start).collect();
    if !fix.to.ends_with('?') || was.ends_with('?') || asks(text, fix.start) {
        return fix;
    }
    fix.end -= usize::from(was.ends_with('.'));
    for word in std::iter::once(&mut fix.to).chain(&mut fix.or) {
        word.truncate(word.trim_end_matches('?').len());
    }
    fix
}

/// Whether the line that holds this place is a few words with no stop: a title or a note, which needs no "it's" to be right.
fn a_scrap(text: &str, place: usize) -> bool {
    let before: String = text.chars().take(place).collect();
    let after: String = text.chars().skip(place).collect();
    let line = [before.rsplit('\n').next().unwrap_or_default(), after.split('\n').next().unwrap_or_default()].concat();
    line.split_whitespace().count() < 4 && !line.trim_end().ends_with(['.', '!', '?'])
}

/// The text with the apostrophes that it lacks.
fn whole(text: &str, bare: &[apostrophe::Bare]) -> String {
    let mut whole = String::with_capacity(text.len() + bare.len());
    let mut done = 0;
    for word in bare {
        whole.push_str(&text[done..word.at]);
        whole.push('\'');
        done = word.at;
    }
    whole.push_str(&text[done..]);
    whole
}

/// The word can be right.
const DOUBT: &str = "Are you sure?";
const MISSING: &str = "A word is missing";

/// The verb does not go with who does it.
const MATCH: &str = "Must match";

/// "They were": the two words that go together, shown where they stand beside each other. In "the boy with the shoes are"
/// it is not the word beside it, so only the small words that say who are shown.
fn together(text: &str, found: &Found) -> Option<String> {
    const WHO: [&str; 12] = ["i", "you", "he", "she", "it", "we", "they", "this", "that", "these", "those", "there"];
    let letters: Vec<char> = text.chars().collect();
    let who = |word: &str| WHO.contains(&&word.to_lowercase()[..]).then(|| word.to_string());
    let before: String = letters[..found.start].iter().collect();
    let after: String = letters[found.end..].iter().collect();
    let to = found.offers.first()?;
    if let Some(who) = before.strip_suffix(' ').and_then(|b| b.rsplit(|c: char| c.is_whitespace()).next()).and_then(who) {
        return Some(format!("{who} {to}"));
    }
    let next = after.strip_prefix(' ')?.split(|c: char| !c.is_alphanumeric()).next().and_then(who)?;
    Some(format!("{to} {next}"))
}

fn written(text: &str, found: &Found) -> String {
    text.chars().skip(found.start).take(found.end - found.start).collect()
}

/// "Check that the cheque has cleared": after "the" or "my" it is the one from the bank, whatever stands near it.
fn a_cheque(text: &str, found: &Found) -> bool {
    const WHOSE: &[&str] = &["the", "a", "this", "that", "my", "your", "his", "her", "our", "their", "no", "every", "another"];
    let before: String = text.chars().take(found.start).collect();
    let before = before.split_whitespace().next_back().unwrap_or_default().to_lowercase();
    ["cheque", "cheques"].contains(&&written(text, found).to_lowercase()[..]) && WHOSE.contains(&&before[..])
}

/// What went wrong in the letters, when it is clear which word was meant.
fn because(text: &str, found: &mut Found) {
    // Harper: "This word's canonical spelling is all-caps."
    if found.why.contains("canonical spelling") {
        found.why = "Capital letters".into();
    }
    if let Some(cause) = cause::of(text, found).filter(|_| found.why == "Spelling") {
        found.why = cause.why;
    }
}

/// The model says that it is another word. If it is another form of the same one, the card can say why.
fn teach(text: &str, found: &mut Found) {
    if !["Another word", "Sounds alike", MATCH].contains(&&found.why[..]) {
        return;
    }
    let before: String = text.chars().take(found.start).collect();
    let was: String = text.chars().skip(found.start).take(found.end - found.start).collect();
    if let Some(why) = found.offers.first().and_then(|to| forms::reason(&before, &was, to)) {
        found.why = why;
    }
}

fn as_found(fix: Fix) -> Found {
    let (kind, why) = match fix.slip {
        Slip::Spelling | Slip::Guess => (Kind::Spelling, "Spelling"),
        Slip::Alike => (Kind::Grammar, "Sounds alike"),
        Slip::Other => (Kind::Grammar, "Another word"),
        Slip::Space => (Kind::Marks, "Two words"),
        Slip::Mark => (Kind::Marks, "Apostrophe"),
        Slip::Comma => (Kind::Marks, "Comma"),
        Slip::NoComma => (Kind::Marks, "No comma"),
        Slip::Ask => (Kind::Marks, "Question mark"),
        Slip::Stop => (Kind::Marks, "The sentence ends"),
        Slip::One => (Kind::Marks, "One word"),
        Slip::Missing => (Kind::Grammar, MISSING),
        Slip::Extra => (Kind::Grammar, "A word too many"),
        Slip::Agree => (Kind::Grammar, MATCH),
        Slip::Doubt => (Kind::Doubt, DOUBT),
        Slip::Name => (Kind::Spelling, "A name"),
    };
    let sure = fix.sure();
    Found { start: fix.start, end: fix.end, kind, why: why.into(), offers: std::iter::once(fix.to).chain(fix.or).collect(), sure }
}

/// Without the model. The dictionary and the rules are loaded once for all the tests: that is what takes long.
#[cfg(test)]
fn found_in(text: &str) -> Vec<Found> {
    use std::sync::{LazyLock, Mutex, PoisonError};
    static WRITING: LazyLock<Mutex<Writing>> = LazyLock::new(Mutex::default);
    WRITING.lock().unwrap_or_else(PoisonError::into_inner).check(text, &Table::default(), None).0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without the model: what is offered for each word that lacks its apostrophe, and where it is.
    fn told(text: &str) -> Vec<(String, String)> {
        let found = crate::found_in(text);
        found.into_iter().map(|f| (text.chars().skip(f.start).take(f.end - f.start).collect(), f.offers.first().cloned().unwrap_or_default())).collect()
    }

    #[test]
    fn a_missing_apostrophe_is_offered_first() {
        assert_eq!(told("OK, hows it going with you?"), [("hows".into(), "how's".into())]);
        assert_eq!(told("🫐 Wheres teh dog?"), [("Wheres", "Where's"), ("teh", "the")].map(|(a, b)| (a.into(), b.into())));
    }

    #[test]
    fn not_is_never_lost() {
        let offered = |text: &str, was: &str, offers: &[&str]| {
            let start = text.find(was).unwrap();
            let offers = offers.iter().map(|o| o.to_string()).collect();
            let mut found = vec![Found { start, end: start + was.len(), kind: Kind::Spelling, why: String::new(), offers, sure: true }];
            apostrophe::keep_the_not(text, &mut found);
            found.remove(0).offers
        };
        for was in ["mustnt", "musnt", "mussnt", "musent", "mustent", "musint", "mus'nt"] {
            assert_eq!(offered(&format!("You {was} take these."), was, &["must"])[0], "mustn't", "{was}");
        }
        assert_eq!(offered("You neednt come.", "neednt", &["need to"])[0], "needn't");
        assert_eq!(offered("I ca nt come.", "ca nt", &["can"])[0], "can't");
        assert_eq!(offered("Mustnt grumble.", "Mustnt", &["Must"])[0], "Mustn't");
        assert_eq!(offered("It ísnt here.", "ísnt", &["is"]), ["is"], "a letter that is more than one byte");
        assert_eq!(offered("I want it.", "want", &["was"]), ["was"]);
        assert_eq!(offered("The parent came.", "parent", &["are"]), ["are"]);
        // A missing apostrophe is not asked as if the word could be right.
        let mut asked = vec![Found { start: 4, end: 10, kind: Kind::Doubt, why: DOUBT.into(), offers: vec!["must".into()], sure: false }];
        apostrophe::keep_the_not("You mustnt go.", &mut asked);
        assert_eq!((asked[0].kind, &asked[0].offers[0][..], asked[0].sure), (Kind::Marks, "mustn't", false));
    }

    #[test]
    fn its_before_a_number_is_asked_about() {
        let mut found = Vec::new();
        its_before_a_number("Party like its 1999. Its 5 now, and bits 4, and its budget.", &mut found);
        let at: Vec<(usize, String, bool)> = found.iter().map(|f| (f.start, f.offers[0].clone(), f.sure)).collect();
        assert_eq!(at, [(11, "it's".to_string(), false), (21, "It's".to_string(), false)]);
    }

    #[test]
    fn only_a_question_gets_a_question_mark() {
        assert!(asks("My dog\n\nWhere is the dog", 22));
        assert!(asks("It rained. Can’t you come", 23));
        assert!(!asks("My dog", 3));
        assert!(!asks("We bought:\n- milk", 13));
        assert!(!asks("Is it? A day at the beach", 20));
    }

    /// The model saw a question in "low blood presure", and Fix all would have put the mark there.
    #[test]
    fn a_word_that_is_put_right_gets_no_question_mark_either() {
        struct Says(usize, usize);
        impl Reads for Says {
            fn read(&self, _: &str) -> Option<Vec<Fix>> {
                Some(vec![Fix { start: self.0, end: self.1, to: "pressure?".into(), slip: Slip::Spelling, or: Vec::new() }])
            }
        }
        let told = |text: &str, start: usize, end: usize| {
            let found = Writing::default().check(text, &Table::default(), Some(&Says(start, end))).0;
            found.into_iter().map(|f| (f.start, f.end, f.offers[0].clone(), f.why)).collect::<Vec<_>>()
        };
        assert_eq!(told("low blood presure", 10, 17), [(10, 17, "pressure".into(), "Double s".into())]);
        assert_eq!(told("It is low blood presure.", 16, 24), [(16, 23, "pressure".into(), "Double s".into())]);
        assert_eq!(told("Is it low blood presure", 16, 23), [(16, 23, "pressure?".into(), "Double s".into())]);
    }

    #[test]
    fn a_verb_is_shown_with_who_does_it() {
        let shown = |text: &str, was: &str, to: &str| {
            let start = text.find(was).map(|at| text[..at].chars().count()).unwrap();
            together(text, &as_found(Fix { start, end: start + was.len(), to: to.into(), slip: Slip::Agree, or: Vec::new() }))
        };
        assert_eq!(shown("🫐 They was late.", "was", "were").as_deref(), Some("They were"));
        assert_eq!(shown("Does they know?", "Does", "Do").as_deref(), Some("Do they"));
        assert_eq!(shown("The boy with the shoes are here.", "are", "is"), None);
        assert_eq!(shown("I saw them. They, was", "was", "were"), None);
    }

    #[test]
    fn a_semicolon_in_a_word_is_an_apostrophe() {
        for (text, to) in [("I don;t know.", "don't"), ("It;s a nice day.", "It's")] {
            let found = crate::found_in(text);
            assert_eq!(found.iter().map(|f| (&f.offers[0][..], f.sure)).collect::<Vec<_>>(), [(to, true)], "{text}");
        }
        assert!(crate::found_in("He came; we left.").is_empty());
    }

    #[test]
    fn american_spelling_is_nobodys_mistake() {
        let marked = |text: &str| crate::found_in(text).into_iter().map(|f| f.offers[0].clone()).collect::<Vec<_>>();
        for text in ["My favorite color is gray.", "He traveled to the harbor.", "Mom is at the theater.", "The Color of the sweater."] {
            assert!(marked(text).is_empty(), "{text} {:?}", marked(text));
        }
        assert_eq!(marked("My favourite color is blue."), ["colour"]);
        assert_eq!(marked("My favorite colr is blue.").len(), 1);
    }

    #[test]
    fn some_are_not_missing() {
        let mut names = Table::default();
        assert!(apostrophe::missing("See thats.no today. I met Bob Whats there. WHATS", &names).is_empty());
        assert_eq!(apostrophe::missing("A hows is good.", &names).len(), 1);
        names = Table::parse("names\nhows = hows\n");
        assert!(apostrophe::missing("A hows is good.", &names).is_empty());
    }

    #[test]
    fn a_cheque_from_the_bank_stays_one() {
        let model = |text: &str, was: &str, to: &str, slip: Slip| {
            struct Says(Fix);
            impl Reads for Says {
                fn read(&self, _: &str) -> Option<Vec<Fix>> {
                    Some(vec![self.0.clone()])
                }
            }
            let start = text.rfind(was).unwrap();
            let says = Says(Fix { start, end: start + was.len(), to: to.into(), slip, or: Vec::new() });
            Writing::default().check(text, &Table::default(), Some(&says)).0.into_iter().filter(|f| f.start == start).map(|f| f.sure).collect::<Vec<_>>()
        };
        assert!(model("Could you check that the cheque has cleared?", "cheque", "check", Slip::Alike).is_empty());
        assert_eq!(model("Can you cheque my homework?", "cheque", "check", Slip::Alike), [true]);
        assert_eq!(model("They are on lates this week.", "lates", "late", Slip::Spelling), [false]);
    }

    #[test]
    fn a_few_words_with_no_stop_need_no_more() {
        assert!(a_scrap("We ran.\nbad wether\nWe ran home now.", 8));
        assert!(!a_scrap("It bad.", 3));
        assert!(!a_scrap("We went to shop", 11));
    }

    #[test]
    fn a_reason_is_short() {
        let found = found_in("The tv is on.");
        assert!(found.iter().any(|f| f.offers == ["TV"] && f.why == "Capital letters"), "{found:?}");
    }
}
