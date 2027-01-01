//! Other words for a word that is right, sorted by what it can mean. The list is Penpal's; where it comes from is in
//! `NOTICE.md`.

/// One thing a word can mean: what could stand in its place, and a few words that show which meaning it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sense {
    pub offers: Vec<String>,
    pub says: &'static str,
}

/// What could stand for the word from `start` to `end`, counted in characters. Empty when there is nothing.
pub fn others(text: &str, start: usize, end: usize) -> Vec<Sense> {
    let was: String = text.chars().skip(start).take(end.saturating_sub(start)).collect();
    let Some(found) = line(&was.to_lowercase()) else { return Vec::new() };
    let before: String = text.chars().take(start).collect();
    let have = after_have(&before);
    let sense = |one: &'static str| {
        let mut part = one.split('|').skip(1);
        let (words, says) = (part.next()?, part.next()?);
        // "began~begun": the second is for after "have".
        let form = |word: &str| if have { word.rsplit('~').next() } else { word.split('~').next() }.unwrap_or_default().to_string();
        Some(Sense { offers: words.split(',').map(|word| dressed(&form(word), &was)).collect(), says })
    };
    found.split('\t').filter_map(sense).collect()
}

/// What to change in the text when one of them is taken, in characters from `start` to `end`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Put {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

/// `offer` in the place of the word from `start` to `end`. "A big day" becomes "an important day", so where the small word
/// before it has to change, that is in it too.
pub fn put(text: &str, start: usize, end: usize, offer: &str) -> Put {
    let before: String = text.chars().take(start).collect();
    let article = before.strip_suffix(' ').and_then(|b| b.rsplit(char::is_whitespace).next()).unwrap_or_default();
    let right = if said_with_a_vowel(offer) { "an" } else { "a" };
    let small = article.to_lowercase();
    if !matches!(small.as_str(), "a" | "an") || small == right {
        return Put { start, end, text: offer.to_string() };
    }
    let right = match article.starts_with('A') {
        true if offer.chars().any(char::is_lowercase) => right.replacen('a', "A", 1),
        true => right.to_uppercase(),
        false => right.to_string(),
    };
    Put { start: start - small.len() - 1, end, text: format!("{right} {offer}") }
}

/// Whether "an" stands before it: an hour, but a university.
fn said_with_a_vowel(word: &str) -> bool {
    let word: Vec<char> = word.to_lowercase().chars().collect();
    harper_core::starts_with_vowel(&word, harper_core::Dialect::British) == Some(harper_core::InitialSound::Vowel)
}

/// What the list has after this word. Its lines are in order, but not in the order of their bytes.
fn line(word: &str) -> Option<&'static str> {
    const ALL: &str = include_str!("others.txt");
    if word.is_empty() || word.contains(char::is_whitespace) {
        return None;
    }
    let key = format!("\n{word}\t");
    let at = ALL.find(&key)? + key.len();
    ALL[at..].lines().next()
}

/// "have", "was" and the like, just before: after them it is "begun" and not "began".
fn after_have(before: &str) -> bool {
    const HAVE: &[&str] = &["have", "has", "had", "having", "been", "be", "being", "is", "are", "was", "were"];
    before.to_lowercase().split_whitespace().rev().take(2).any(|w| HAVE.contains(&w) || w.ends_with("'ve") || w.ends_with("’ve"))
}

/// With the capitals the old word had.
fn dressed(new: &str, was: &str) -> String {
    let big = |c: char| c.is_uppercase();
    if new.chars().any(big) || !was.starts_with(big) {
        return new.to_string();
    }
    let letters: Vec<char> = was.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.len() > 1 && letters.iter().all(|c| big(*c)) {
        return new.to_uppercase();
    }
    let mut rest = new.chars();
    rest.next().map_or(String::new(), |first| first.to_uppercase().chain(rest).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(text: &str, word: &str) -> Option<String> {
        let start = text[..text.find(word)?].chars().count();
        others(text, start, start + word.chars().count()).first().map(|s| s.offers.join(" "))
    }

    #[test]
    fn a_word_has_others_in_the_same_form() {
        assert_eq!(first("🫐 Her Ability grew.", "Ability").as_deref(), Some("Talent Skill"));
        assert_eq!(first("I accepted it.", "accepted").as_deref(), Some("received took"));
        assert_eq!(first("I have accepted it.", "accepted").as_deref(), Some("received taken"));
        assert_eq!(first("ABLE", "ABLE").as_deref(), Some("CAPABLE COMPETENT"));
        assert_eq!(first("The blorf.", "blorf"), None);
        assert!(others("", 0, 0).is_empty() && others("able", 3, 1).is_empty() && others("able", 9, 12).is_empty());
    }

    /// The same as in Penpal's own test.
    #[test]
    fn a_becomes_an_where_the_other_word_needs_it() {
        let now = |text: &str, word: &str, offer: &str| {
            let start = text[..text.find(word).unwrap()].chars().count();
            let put = put(text, start, start + word.chars().count(), offer);
            text.chars().take(put.start).chain(put.text.chars()).chain(text.chars().skip(put.end)).collect::<String>()
        };
        assert_eq!(now("🫐 It was a big day.", "big", "important"), "🫐 It was an important day.");
        assert_eq!(now("🫐 It was a big day.", "big", "huge"), "🫐 It was a huge day.");
        assert_eq!(now("An old idea.", "old", "useful"), "A useful idea.");
        assert_eq!(now("An old idea.", "old", "early"), "An early idea.");
        assert_eq!(now("A BIG DAY", "BIG", "IMPORTANT"), "AN IMPORTANT DAY");
        assert_eq!(now("Plan A, big or not.", "big", "important"), "Plan A, important or not.");
        assert_eq!(now("Big dogs.", "Big", "Important"), "Important dogs.");
        assert!(["honest", "early", "unimportant", "hour"].iter().all(|w| said_with_a_vowel(w)));
        assert!(!["universal", "one-off", "huge"].iter().any(|w| said_with_a_vowel(w)));
    }
}
