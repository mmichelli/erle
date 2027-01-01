//! Words that are easy to mix up, with what each means, an example and a drawing of it. They are Penpal's, and CC0.
//! Where it is not certain which was meant, they are shown side by side.

use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meaning {
    /// Words with the same number are mixed up with each other.
    pub group: usize,
    pub word: &'static str,
    pub meaning: &'static str,
    pub example: &'static str,
    /// An SVG, or nothing. It is drawn in lines of `currentColor`.
    pub drawing: &'static str,
}

fn all() -> &'static HashMap<String, Vec<Meaning>> {
    static ALL: OnceLock<HashMap<String, Vec<Meaning>>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: HashMap<String, Vec<Meaning>> = HashMap::new();
        for line in include_str!("meanings.txt").lines() {
            let mut part = line.splitn(5, '\t');
            let mut next = || part.next().unwrap_or_default();
            let Ok(group) = next().parse() else { continue };
            let one = Meaning { group, word: next(), meaning: next(), example: next(), drawing: next() };
            all.entry(one.word.to_lowercase()).or_default().push(one);
        }
        all
    })
}

fn of(word: &str) -> &'static [Meaning] {
    all().get(&word.trim().to_lowercase().replace('’', "'")).map_or(&[], Vec::as_slice)
}

/// What to show beside each word that could stand there, and last beside what was written. Nothing at all where the word
/// that was written is not mixed up with any of them: then there is nothing to choose between.
pub fn beside(was: &str, offers: &[String]) -> Option<Vec<Option<Meaning>>> {
    let group = of(was).iter().find(|m| offers.iter().any(|o| of(o).iter().any(|other| other.group == m.group)))?.group;
    let known = |word: &str| of(word).iter().find(|m| m.group == group).or_else(|| of(word).first()).copied();
    Some(offers.iter().map(|o| known(o)).chain([known(was)]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_mixed_up_is_shown_side_by_side() {
        let shown = beside("There", &["their".into(), "xyz".into()]).unwrap();
        assert_eq!(shown.iter().map(|m| m.map(|m| m.meaning)).collect::<Vec<_>>(), [Some("it belongs to them"), None, Some("in that place")]);
        assert!(shown[0].unwrap().drawing.starts_with("<svg"));
        assert_eq!(beside("there", &["two".into()]), None, "they are not mixed up with each other");
        assert_eq!(beside("teh", &["the".into()]), None);
    }
}
