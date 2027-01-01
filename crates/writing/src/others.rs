//! Other words for a word that is right, sorted by what it can mean. The list is Penpal's; where it comes from is in
//! `others.md`.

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
}
