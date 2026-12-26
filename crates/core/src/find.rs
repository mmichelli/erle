//! What somebody looks for. Words, in any order; or a regular expression, between slashes.

use regex::{Regex, RegexBuilder};
use std::ops::Range;

pub struct Looking {
    /// The words in the order they were typed, or the regular expression.
    whole: Regex,
    /// The same, where a word begins.
    starts: Regex,
    /// Each word. Empty when it is a regular expression.
    words: Vec<Regex>,
}

/// Capitals make no difference, and a line's beginning and end are `^` and `$`.
fn expression(text: &str) -> Option<Regex> {
    RegexBuilder::new(text).case_insensitive(true).multi_line(true).size_limit(1 << 20).build().ok()
}

/// What is between the slashes, if it is written as a regular expression.
pub fn pattern(typed: &str) -> Option<&str> {
    typed.trim().strip_prefix('/')?.strip_suffix('/').filter(|p| !p.is_empty())
}

impl Looking {
    /// Nothing if there is nothing to look for, or the expression is not finished.
    pub fn of(typed: &str) -> Option<Looking> {
        if let Some(pattern) = pattern(typed) {
            return Looking::pattern(pattern);
        }
        let words: Vec<String> = typed.split_whitespace().map(regex::escape).collect();
        if words.is_empty() {
            return None;
        }
        let whole = words.join(r"\s+");
        Some(Looking { starts: expression(&format!(r"(?:^|\b|\s){whole}"))?, whole: expression(&whole)?, words: words.iter().map(|w| expression(w)).collect::<Option<_>>()? })
    }

    pub fn pattern(pattern: &str) -> Option<Looking> {
        let whole = expression(pattern)?;
        Some(Looking { starts: whole.clone(), whole, words: Vec::new() })
    }

    /// How well a name answers: 0 is the name itself, and nothing is not at all.
    pub fn name(&self, name: &str) -> Option<u8> {
        let last = name.rsplit('/').next().unwrap_or(name);
        let all = |text: &str| self.whole.find(text).is_some_and(|m| m.len() == text.len());
        match () {
            () if all(last) || all(name) => Some(0),
            () if self.whole.find(last).is_some_and(|m| m.start() == 0) => Some(1),
            () if self.whole.is_match(last) => Some(2),
            () if self.whole.is_match(name) || self.every_word(name) => Some(3),
            () => None,
        }
    }

    fn every_word(&self, text: &str) -> bool {
        !self.words.is_empty() && self.words.iter().all(|w| w.is_match(text))
    }

    /// The line of `text` that answers best, cut to what is around it, and how well: 0 is the
    /// words as they were typed, 1 all of them in one line, 2 all of them in the text.
    pub fn line(&self, text: &str) -> Option<(u8, String)> {
        if let Some(m) = self.starts.find_iter(text).find(|m| !m.is_empty()) {
            // The match may begin with the space before the word.
            let at = m.start() + m.as_str().len() - m.as_str().trim_start().len();
            return Some((0, cut(text, at)));
        }
        if let Some(m) = self.whole.find_iter(text).find(|m| !m.is_empty()) {
            return Some((1, cut(text, m.start())));
        }
        if !self.every_word(text) {
            return None;
        }
        let together = text.lines().find(|line| self.every_word(line));
        // The longest word says the most.
        let longest = self.words.iter().max_by_key(|w| w.as_str().len())?;
        match together {
            Some(line) => Some((1, cut(line, longest.find(line)?.start()))),
            None => Some((2, cut(text, longest.find(text)?.start()))),
        }
    }

    /// Where to open a document that was found with this `line` of it shown: at the words in that
    /// line, or, when it was found by what it is about, at the line.
    pub fn at(&self, text: &str, line: &str) -> Option<Range<usize>> {
        let line = line.trim_start_matches('…');
        let marks = self.marks(text);
        let Some(from) = text.find(line).filter(|_| !line.is_empty()) else { return marks.into_iter().next() };
        let shown = from..from + line.len();
        Some(marks.into_iter().find(|m| m.start >= shown.start && m.start < shown.end).unwrap_or(shown))
    }

    /// Where in `text` what is looked for stands: as it was typed, or else each of its words.
    pub fn marks(&self, text: &str) -> Vec<Range<usize>> {
        let whole = self.places(text);
        if !whole.is_empty() {
            return whole;
        }
        let mut all: Vec<_> = self.words.iter().flat_map(|w| w.find_iter(text)).map(|m| m.range()).collect();
        all.sort_by_key(|r| (r.start, r.end));
        // One word can be inside another.
        let mut end = 0;
        all.retain(|r| r.start >= end && { end = r.end; true });
        all
    }

    /// Where in `text` it stands as it was typed.
    pub fn places(&self, text: &str) -> Vec<Range<usize>> {
        self.whole.find_iter(text).map(|m| m.range()).filter(|r| !r.is_empty()).collect()
    }
}

/// The line at `at` in `text`, without its marks for a heading or a list, cut to what is around.
fn cut(text: &str, at: usize) -> String {
    const BEFORE: usize = 30;
    const LONG: usize = 120;
    let from = text[..at].rfind('\n').map_or(0, |n| n + 1);
    let line = text[from..].lines().next().unwrap_or_default();
    let before = &text[from..at];
    let marks = line.len() - line.trim_start_matches(['#', '>', '-', '*', ' ', '\t']).len();
    let far = before.chars().count();
    let begin = if far <= BEFORE {
        marks.min(before.len())
    } else {
        let near = before.char_indices().nth(far - BEFORE).map_or(0, |(n, _)| n);
        before[near..].find(' ').map_or(before.len(), |n| near + n + 1)
    };
    let shown: String = line[begin..].chars().take(LONG).collect();
    format!("{}{}", if far > BEFORE { "…" } else { "" }, shown.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(typed: &str, text: &str) -> Option<(u8, String)> {
        Looking::of(typed)?.line(text)
    }

    #[test]
    fn words_are_found_in_any_order_and_best_as_they_were_typed() {
        let text = "# Board\n\nThe price in Oslo is late.\n- Old prices\n";
        assert_eq!(line("PRICE in", text), Some((0, "The price in Oslo is late.".into())));
        assert_eq!(line("oslo price", text), Some((1, "The price in Oslo is late.".into())));
        assert_eq!(line("rice", text), Some((1, "The price in Oslo is late.".into())));
        assert_eq!(line("board oslo", text).unwrap().0, 2);
        assert_eq!(line("prices", text), Some((0, "Old prices".into())));
        assert_eq!(line("oslo bergen", text), None);
        assert_eq!(line("ærlig", "Helt ÆRLIG talt"), Some((0, "Helt ÆRLIG talt".into())));
    }

    #[test]
    fn a_found_document_opens_at_the_line_that_was_shown() {
        let text = "# Price\n\nTaket må tettes.\n\nThe price is late.\n";
        let at = |typed: &str, line: &str| Looking::of(typed).unwrap().at(text, line).map(|p| &text[p]);
        assert_eq!(at("price", "…price is late."), Some("price"));
        assert_eq!(Looking::of("price").unwrap().at(text, "The price is late.").unwrap().start, text.rfind("price").unwrap());
        assert_eq!(at("leaking roof", "Taket må tettes."), Some("Taket må tettes."));
        assert_eq!(at("price", "Changed since."), Some("Price"));
        assert_eq!(at("roof", ""), None);
    }

    #[test]
    fn a_long_line_is_cut_to_what_is_around() {
        let text = "There is quite a lot to say before anybody gets to the prices in April.";
        assert_eq!(line("prices", text), Some((0, "…before anybody gets to the prices in April.".into())));
        assert_eq!(line("ø", &"ø".repeat(500)).unwrap().1.chars().count(), 120);
    }

    #[test]
    fn between_slashes_is_a_regular_expression_and_nothing_until_it_can_be_read() {
        assert_eq!(line(r"/\d{4} kr$/", "One.\nIt was 1200 kr\n"), Some((0, "It was 1200 kr".into())));
        assert_eq!(line("/^it/", "One.\nIt was\n"), Some((0, "It was".into())));
        assert!(Looking::of("/(/").is_none() && Looking::of("  ").is_none());
        // One slash is a name at the top, and signs in words are themselves.
        assert_eq!(pattern("/Top"), None);
        assert_eq!(line("c++ (new)", "Learn C++ (new)"), Some((0, "Learn C++ (new)".into())));
        assert_eq!(line("/x*/", "aaa"), None);
    }

    #[test]
    fn the_closest_name_answers_best() {
        let of = |typed: &str, name: &str| Looking::of(typed).unwrap().name(name);
        assert_eq!([of("plan", "Work/Plan"), of("work/plan", "Work/Plan"), of("pl", "Work/Plan"), of("an", "Work/Plan"), of("plan work", "Work/Plan"), of("x", "Work/Plan")], [Some(0), Some(0), Some(1), Some(2), Some(3), None]);
        assert_eq!(of(r"/^\d+$/", "Work/2026"), Some(0));
    }

    #[test]
    fn what_was_found_is_marked() {
        let of = |typed: &str, text: &str| Looking::of(typed).unwrap().marks(text);
        assert_eq!(of("old price", "Old price, price old price"), [0..9, 17..26]);
        assert_eq!(of("price old", "Old price, price"), [0..3, 4..9, 11..16]);
        assert_eq!(of("/p.i/", "Old price, price"), [4..7, 11..14]);
    }
}
