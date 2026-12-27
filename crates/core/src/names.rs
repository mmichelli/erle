//! The spellings of names, put back.
//!
//! The recogniser mishears names more than anything else, and a misheard name written plainly
//! looks exactly like one that was said. One table, `heard = spelling` per line, used by every
//! path that turns speech into text. Literal, whole words, any case, longest first. Not a model:
//! a table cannot invent a name. `spec/Erle.tla`: NamesHisWay.

/// What was heard, in lower case, and how it is spelled. Longest first.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Table(Vec<(Vec<char>, String)>);

fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether it can stand on either side of the `=`.
fn writable(word: &str) -> bool {
    !word.is_empty() && word.chars().count() <= 100 && !word.contains(['=', '#', '\n', '\r'])
}

/// The two sides of a line of the sheet, if it is one that says a spelling.
fn sides(line: &str) -> Option<(&str, &str)> {
    let (heard, spelling) = line.split('#').next()?.split_once('=')?;
    Some((heard.trim(), spelling.trim()))
}

/// The sheet with `spelling` in it, for each of the ways it is `heard`, and for itself, so that it
/// is known however it was said. Every other line stands as it did. None if it cannot be written.
pub fn taught(sheet: &str, spelling: &str, heard: &[&str]) -> Option<String> {
    let spelling = spelling.trim();
    let mut ways: Vec<&str> = vec![];
    for way in heard.iter().map(|h| h.trim()).chain([spelling]) {
        if !writable(way) {
            return None;
        }
        if !ways.iter().any(|w| w.to_lowercase() == way.to_lowercase()) {
            ways.push(way);
        }
    }
    // What was said before about the same thing heard no longer holds.
    let mut lines: Vec<String> = sheet.lines().filter(|line| !sides(line).is_some_and(|(h, _)| ways.iter().any(|w| w.to_lowercase() == h.to_lowercase()))).map(String::from).collect();
    lines.extend(ways.iter().map(|way| format!("{way} = {spelling}")));
    Some(lines.join("\n") + "\n")
}

/// The sheet without `spelling`. None if it is not in it.
pub fn forgotten(sheet: &str, spelling: &str) -> Option<String> {
    let kept: Vec<&str> = sheet.lines().filter(|line| !sides(line).is_some_and(|(_, s)| s.to_lowercase() == spelling.trim().to_lowercase())).collect();
    (kept.len() < sheet.lines().count()).then(|| kept.join("\n") + "\n")
}

impl Table {
    /// `heard = spelling` per line. `#` starts a comment; lines without `=` are ignored.
    pub fn parse(text: &str) -> Table {
        let mut rows: Vec<(Vec<char>, String)> = Vec::new();
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((heard, spelling)) = line.split_once('=') else { continue };
            let (heard, spelling) = (heard.trim(), spelling.trim());
            if heard.is_empty() || spelling.is_empty() {
                continue;
            }
            let heard: Vec<char> = heard.chars().map(lower).collect();
            match rows.iter_mut().find(|(h, _)| *h == heard) {
                Some(row) => row.1 = spelling.to_string(),
                None => rows.push((heard, spelling.to_string())),
            }
        }
        // Longest first, so "bear gen fjord" beats any beginning of itself.
        rows.sort_by_key(|row| std::cmp::Reverse(row.0.len()));
        Table(rows)
    }

    /// The table in a file, or an empty one: a missing file is not a reason to stop dictating.
    pub fn load(path: &std::path::Path) -> Table {
        std::fs::read_to_string(path).map(|t| Table::parse(&t)).unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether `word` is one of the spellings in the table: a word you have said how to write.
    pub fn spells(&self, word: &str) -> bool {
        let word = word.to_lowercase();
        self.0.iter().any(|(_, spelling)| spelling.to_lowercase().split_whitespace().any(|w| w == word))
    }

    /// Where the table would change `text`, as things found, without changing it.
    pub fn heard_in(&self, text: &str) -> Vec<crate::check::Found> {
        let chars: Vec<char> = text.chars().collect();
        let lower: Vec<char> = chars.iter().flat_map(|c| c.to_lowercase().next()).collect();
        let mut found: Vec<crate::check::Found> = Vec::new();
        for (heard, spelling) in &self.0 {
            let n = heard.len();
            if n == 0 || n > lower.len() { continue; }
            for at in 0..=lower.len() - n {
                let whole = (at == 0 || !lower[at - 1].is_alphanumeric()) && (at + n == lower.len() || !lower[at + n].is_alphanumeric());
                let same: String = chars[at..at + n].iter().collect();
                if whole && lower[at..at + n] == heard[..] && same != *spelling && !found.iter().any(|f| at < f.end && f.start < at + n) {
                    found.push(crate::check::Found { start: at, end: at + n, kind: crate::check::Kind::Yours, why: "As you write it".into(), offers: vec![spelling.clone()], sure: true });
                }
            }
        }
        found
    }

    /// The same words, with the names spelled from the table.
    pub fn fix(&self, text: &str) -> String {
        if self.0.is_empty() || text.is_empty() {
            return text.to_string();
        }
        let chars: Vec<char> = text.chars().collect();
        let low: Vec<char> = chars.iter().copied().map(lower).collect();
        // Between a letter and something that is not one, as `\b` is.
        let edge = |i: usize| {
            let before = i > 0 && word(chars[i - 1]);
            let after = i < chars.len() && word(chars[i]);
            before != after
        };
        let mut out = String::with_capacity(text.len());
        let mut i = 0;
        while i < chars.len() {
            let hit = if edge(i) {
                self.0.iter().find(|(heard, _)| low[i..].starts_with(heard) && edge(i + heard.len()))
            } else {
                None
            };
            match hit {
                Some((heard, spelling)) => {
                    out.push_str(spelling);
                    i += heard.len();
                }
                None => {
                    out.push(chars[i]);
                    i += 1;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "# names\ningred = Ingrid\nfjord lee = Fjordly   # two words\nbear gen = Bergen\nbear gen fjord = Bergen Fjord\n\nnot a row\n = nothing\nempty =\n";

    #[test]
    fn a_word_is_taught_and_forgotten_and_every_other_line_stands() {
        let more = taught(FILE, "Ingrid", &["INGRED", "ingrit"]).unwrap();
        assert_eq!(more, "# names\nfjord lee = Fjordly   # two words\nbear gen = Bergen\nbear gen fjord = Bergen Fjord\n\nnot a row\n = nothing\nempty =\nINGRED = Ingrid\ningrit = Ingrid\nIngrid = Ingrid\n");
        assert_eq!(forgotten(FILE, "ingrid").unwrap(), FILE.replace("ingred = Ingrid\n", ""));
        assert_eq!(forgotten(FILE, "Nobody"), None);
        assert_eq!(taught(FILE, "C#", &[]), None);
    }

    #[test]
    fn the_file_is_read_as_heard_equals_spelling() {
        let t = Table::parse(FILE);
        assert_eq!(t.0.len(), 4);
        assert_eq!(t.fix("ingred"), "Ingrid");
    }

    #[test]
    fn case_is_not_part_of_the_name() {
        let t = Table::parse(FILE);
        assert_eq!(t.fix("I met INGRED and Fjord Lee."), "I met Ingrid and Fjordly.");
    }

    #[test]
    fn the_longest_match_wins() {
        let t = Table::parse(FILE);
        assert_eq!(t.fix("in bear gen fjord today"), "in Bergen Fjord today");
        assert_eq!(t.fix("in bear gen today"), "in Bergen today");
    }

    #[test]
    fn a_name_inside_a_longer_word_is_not_that_name() {
        let t = Table::parse("ann = Anne");
        assert_eq!(t.fix("annual plans with ann, and joann"), "annual plans with Anne, and joann");
    }

    #[test]
    fn a_word_not_in_the_table_is_not_touched() {
        let t = Table::parse(FILE);
        assert_eq!(t.fix("nothing to see here"), "nothing to see here");
    }

    #[test]
    fn nothing_to_do_is_not_an_error() {
        assert_eq!(Table::default().fix("hello"), "hello");
        assert_eq!(Table::parse(FILE).fix(""), "");
    }

    #[test]
    fn letters_outside_english_are_letters() {
        let t = Table::parse("oystein = Øystein\nåse = Åse");
        assert_eq!(t.fix("Oystein og ÅSE, ikke påse"), "Øystein og Åse, ikke påse");
    }

    #[test]
    fn a_missing_file_is_not_a_reason_to_stop_dictating() {
        let t = Table::load(std::path::Path::new("/nonexistent/names.txt"));
        assert!(t.is_empty());
        assert_eq!(t.fix("ingred"), "ingred");
    }

    #[test]
    fn fixing_twice_is_fixing_once() {
        let t = Table::parse(FILE);
        let once = t.fix("ingred from bear gen fjord");
        assert_eq!(t.fix(&once), once);
    }
}
