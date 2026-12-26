//! Markdown as it is shown while it is being written: what each line is, and which characters
//! are signs, there for the file and not for the reader. Every place counts characters.

/// What a line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Line {
    Text,
    Heading(u8),
    /// The blank line that parts two paragraphs: space, and no place to write.
    Gap,
    /// The blank line between a heading and what it heads.
    Under,
    /// A paragraph with nothing in it yet.
    Empty,
    Item,
    Quote,
    Code,
    /// The line that opens or closes a block of code.
    Fence,
    Table,
    Rule,
}

impl Line {
    /// A line the cursor passes over.
    pub fn passed(self) -> bool {
        matches!(self, Line::Gap | Line::Under)
    }
    /// Set in the face of code, on ground of its own.
    pub fn code(self) -> bool {
        matches!(self, Line::Code | Line::Fence | Line::Table)
    }
}

/// How some of the characters in a line look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Bold,
    Italic,
    Struck,
    Code,
    Link,
    /// Shown only while the cursor is on the line.
    Sign,
    /// The sign of a list's item, shown as a bullet.
    Bullet,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Where the line starts in the text.
    pub start: usize,
    pub text: String,
    pub line: Line,
    /// How many characters open it before its words: `## `, `- `, `> `.
    pub sign: usize,
    /// From, to, counted from the start of the line.
    pub looks: Vec<(usize, usize, Look)>,
}

impl Row {
    pub fn len(&self) -> usize {
        self.text.chars().count()
    }
    pub fn end(&self) -> usize {
        self.start + self.len()
    }
    /// The same line as `other`, wherever it stands.
    pub fn same(&self, other: &Row) -> bool {
        (self.line, self.sign, &self.text, &self.looks) == (other.line, other.sign, &other.text, &other.looks)
    }
    /// Its words as they read, without the signs.
    pub fn words(&self) -> String {
        let sign = |at: usize| self.looks.iter().any(|(from, to, look)| *look == Look::Sign && (*from..*to).contains(&at));
        self.text.chars().enumerate().filter(|(at, _)| !sign(*at)).map(|(_, c)| c).collect()
    }
    /// The signs that open it, as they are written.
    pub fn opening(&self) -> String {
        self.text.chars().take(self.sign).collect()
    }
}

/// Every line of `text`.
pub fn rows(text: &str) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut fence: Option<&str> = None;
    let mut start = 0;
    for whole in text.split('\n') {
        let line = whole.trim_end_matches('\r');
        let bare = line.trim_start();
        let opens = ["```", "~~~"].into_iter().find(|f| bare.starts_with(f));
        let (kind, sign) = match (fence, opens) {
            (Some(open), Some(this)) if open == this => {
                fence = None;
                (Line::Fence, 0)
            }
            (Some(_), _) => (Line::Code, 0),
            (None, Some(_)) => {
                fence = opens;
                (Line::Fence, 0)
            }
            (None, None) => read(line),
        };
        let mut row = Row { start, text: line.to_string(), line: kind, sign, looks: Vec::new() };
        let chars: Vec<char> = line.chars().collect();
        match kind {
            Line::Heading(_) | Line::Quote => row.looks.push((0, sign, Look::Sign)),
            Line::Item if !row.opening().trim().starts_with(|c: char| c.is_ascii_digit()) => {
                let at = chars.iter().take_while(|c| c.is_whitespace()).count();
                row.looks.push((at, at + 1, Look::Bullet));
            }
            Line::Fence | Line::Rule => row.looks.push((0, chars.len(), Look::Sign)),
            _ => {}
        }
        if matches!(kind, Line::Text | Line::Heading(_) | Line::Quote | Line::Item) {
            inline(&chars[sign..], sign, &mut row.looks);
        }
        start += whole.chars().count() + 1;
        rows.push(row);
    }
    part(&mut rows);
    rows
}

/// What a line outside code is, and how many characters open it.
fn read(line: &str) -> (Line, usize) {
    let bare = line.trim_start();
    if bare.is_empty() {
        return (Line::Empty, 0);
    }
    let before = line.chars().count() - bare.chars().count();
    let hashes = line.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
        return (Line::Heading(hashes.min(3) as u8), hashes + 1);
    }
    let packed: String = bare.chars().filter(|c| !c.is_whitespace()).collect();
    if packed.len() >= 3 && ["-", "*", "_"].iter().any(|r| packed.replace(r, "").is_empty()) {
        return (Line::Rule, 0);
    }
    if ["- ", "* ", "+ "].iter().any(|b| bare.starts_with(b)) {
        return (Line::Item, before + 2);
    }
    let digits = bare.chars().take_while(char::is_ascii_digit).count();
    if (1..=9).contains(&digits) && (bare[digits..].starts_with(". ") || bare[digits..].starts_with(") ")) {
        return (Line::Item, before + digits + 2);
    }
    if let Some(quoted) = bare.strip_prefix('>') {
        return (Line::Quote, before + 1 + usize::from(quoted.starts_with(' ')));
    }
    if bare.starts_with('|') {
        return (Line::Table, 0);
    }
    (Line::Text, 0)
}

/// Tell the blank lines that part paragraphs from the paragraphs with nothing in them yet. In a
/// run of blank lines the first and the last are space, and what is between is to write in.
fn part(rows: &mut [Row]) {
    let mut at = 0;
    while at < rows.len() {
        if rows[at].line != Line::Empty {
            at += 1;
            continue;
        }
        let end = (at..rows.len()).find(|n| rows[*n].line != Line::Empty).unwrap_or(rows.len());
        let last = end == rows.len();
        if at > 0 && !(last && end - at == 1) {
            rows[at].line = if matches!(rows[at - 1].line, Line::Heading(_)) { Line::Under } else { Line::Gap };
            if !last && end - at > 1 {
                rows[end - 1].line = Line::Gap;
            }
        }
        at = end;
    }
}

/// The looks inside a line: bold, italic, struck out, code and links, and the signs that make them.
fn inline(chars: &[char], from: usize, looks: &mut Vec<(usize, usize, Look)>) {
    let find = |sign: &[char], after: usize| (after..chars.len()).find(|n| chars[*n..].starts_with(sign));
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        // The words inside a pair of signs, and where the whole ends.
        let wrapped = |open: usize, close: usize, look: Look, looks: &mut Vec<(usize, usize, Look)>| {
            looks.push((from + at, from + at + open, Look::Sign));
            looks.push((from + at + open, from + close, look));
        };
        match c {
            '\\' => at += 2,
            '`' => {
                let ticks = chars[at..].iter().take_while(|c| **c == '`').count();
                match find(&vec!['`'; ticks], at + ticks) {
                    Some(close) => {
                        wrapped(ticks, close, Look::Code, looks);
                        looks.push((from + close, from + close + ticks, Look::Sign));
                        at = close + ticks;
                    }
                    None => at += ticks,
                }
            }
            '[' => {
                let note = chars[at..].starts_with(&['[', '[']);
                if let Some(close) = note.then(|| find(&[']', ']'], at + 2)).flatten() {
                    // `[[Note|as it is called here]]` shows only what it is called.
                    let bar = (at + 2..close).find(|n| chars[*n] == '|').map_or(at + 2, |n| n + 1);
                    wrapped(bar - at, close, Look::Link, looks);
                    looks.push((from + close, from + close + 2, Look::Sign));
                    at = close + 2;
                    continue;
                }
                let link = find(&[']', '('], at + 1).and_then(|mid| Some((mid, find(&[')'], mid + 2)?))).filter(|(mid, _)| *mid > at + 1 && !chars[at + 1..*mid].contains(&'['));
                match link {
                    Some((mid, end)) => {
                        wrapped(1, mid, Look::Link, looks);
                        looks.push((from + mid, from + end + 1, Look::Sign));
                        at = end + 1;
                    }
                    None => at += 1,
                }
            }
            '*' | '_' | '~' => {
                let run = chars[at..].iter().take_while(|n| **n == c).count();
                let signs = if run >= 2 { 2 } else { 1 };
                let word = |n: Option<&char>| n.is_some_and(|n| n.is_alphanumeric());
                // An underscore inside a word is part of the word.
                let inside = c == '_' && at > 0 && word(chars.get(at - 1));
                let opens = chars.get(at + signs).is_some_and(|n| !n.is_whitespace()) && !inside && (c != '~' || signs == 2);
                let close = opens.then(|| {
                    (at + signs + 1..chars.len()).find(|n| {
                        let n = *n;
                        let long = chars[n..].iter().take_while(|x| **x == c).count();
                        // A single star does not close on one of a pair, nor a pair on the first of three.
                        long >= signs && (signs == 2 || chars[n - 1] != c) && !chars[n - 1].is_whitespace()
                            && (signs == 2 && long != 3 || signs == 1 && long != 2)
                            && !(c == '_' && word(chars.get(n + signs)))
                    })
                }).flatten();
                match close {
                    Some(close) => {
                        let look = match (c, signs) { ('~', _) => Look::Struck, (_, 2) => Look::Bold, _ => Look::Italic };
                        wrapped(signs, close, look, looks);
                        inline(&chars[at + signs..close], from + at + signs, looks);
                        looks.push((from + close, from + close + signs, Look::Sign));
                        at = close + signs;
                    }
                    None => at += run,
                }
            }
            _ => at += 1,
        }
    }
}

/// The line `place` is on.
pub fn row_at(rows: &[Row], place: usize) -> usize {
    rows.partition_point(|r| r.start <= place).saturating_sub(1)
}

/// The words that can be checked, part by part, and where each part starts: a paragraph with all
/// its lines, or the words of one item. Not headings, code, tables or what somebody else said.
pub fn prose(rows: &[Row]) -> Vec<(usize, String)> {
    let mut parts: Vec<(usize, String)> = Vec::new();
    let mut open = false;
    for row in rows {
        match row.line {
            Line::Text if open => {
                let last = &mut parts.last_mut().expect("open means there is one").1;
                last.push('\n');
                last.push_str(&row.text);
            }
            Line::Text => parts.push((row.start, row.text.clone())),
            Line::Item => parts.push((row.start + row.sign, row.text.chars().skip(row.sign).collect())),
            _ => {}
        }
        open = row.line == Line::Text;
    }
    parts
}

/// Whether these characters are read as words: not signs, code or an address.
pub fn read_as_words(rows: &[Row], start: usize, end: usize) -> bool {
    let row = &rows[row_at(rows, start)];
    !row.looks.iter().any(|(from, to, look)| matches!(look, Look::Sign | Look::Code) && row.start + from < end && start < row.start + to)
}

/// Where the link at `place` leads: an address, or the name of a note.
pub fn target(rows: &[Row], place: usize) -> Option<String> {
    let row = &rows[row_at(rows, place)];
    let at = place - row.start;
    let cut = |start: usize, end: usize| row.text.chars().skip(start).take(end - start).collect::<String>();
    let n = row.looks.iter().position(|(start, end, look)| *look == Look::Link && (*start..=*end).contains(&at))?;
    let (start, end, _) = row.looks[n];
    let (before, _, _) = *row.looks[..n].last()?;
    let opening = cut(before, start);
    if let Some(named) = opening.strip_prefix("[[") {
        let name = if named.is_empty() { cut(start, end) } else { named.trim_end_matches('|').to_string() };
        return name.split('#').next().map(|n| n.trim().to_string());
    }
    let after = row.looks[n..].iter().find(|(from, _, look)| *look == Look::Sign && *from == end)?;
    Some(cut(after.0 + 2, after.1 - 1))
}

/// A key that writes a line break or takes one out, as what it does to the text: from, to, and
/// what stands there instead. The cursor goes after it, less `back`.
#[derive(Debug, PartialEq)]
pub struct Stroke {
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub back: usize,
}

/// Enter: a new paragraph, the next item of a list, or a new line of code.
pub fn enter(rows: &[Row], place: usize) -> Stroke {
    let at = row_at(rows, place);
    let row = &rows[at];
    let put = |text: &str| Stroke { start: place, end: place, text: text.into(), back: 0 };
    let blank = row.text.chars().skip(row.sign).all(char::is_whitespace);
    match row.line {
        // A block of code just opened is closed, so the rest of the note does not become code.
        Line::Fence if place == row.end() && rows[at..].iter().filter(|r| r.line == Line::Fence).count() % 2 == 1 => {
            let close: String = row.text.trim_start().chars().take(3).collect();
            Stroke { back: 4, ..put(&format!("\n\n{close}")) }
        }
        Line::Code | Line::Fence | Line::Table | Line::Empty | Line::Gap | Line::Under => put("\n"),
        // Enter on an item with nothing in it ends the list.
        Line::Item | Line::Quote if blank => {
            let alone = at == 0 || rows[at - 1].line.passed();
            Stroke { start: row.start, end: row.end(), text: if alone { "" } else { "\n" }.into(), back: 0 }
        }
        Line::Item | Line::Quote if place >= row.start + row.sign => {
            let opening = row.opening();
            let digits: String = opening.trim_start().chars().take_while(char::is_ascii_digit).collect();
            let next = match digits.parse::<u32>() {
                Ok(n) => opening.replacen(&digits, &(n + 1).to_string(), 1),
                Err(_) => opening,
            };
            put(&format!("\n{next}"))
        }
        _ => {
            // The space the line was parted at does not open the next paragraph.
            let chars: Vec<char> = row.text.chars().collect();
            let in_row = place - row.start;
            let after = chars[in_row..].iter().take_while(|c| **c == ' ').count();
            Stroke { end: place + after, ..put("\n\n") }
        }
    }
}

/// Backspace where it means more than one character: at the start of a paragraph it joins the one
/// before, and right after the sign of an item it takes the sign away.
pub fn backspace(rows: &[Row], place: usize) -> Option<Stroke> {
    let at = row_at(rows, place);
    let row = &rows[at];
    let take = |start: usize| Some(Stroke { start, end: place, text: String::new(), back: 0 });
    if matches!(row.line, Line::Item | Line::Quote) && place == row.start + row.sign {
        return take(row.start);
    }
    let before = at.checked_sub(2).map(|n| &rows[n]).filter(|_| rows[at - 1].line.passed())?;
    if place == row.start { take(before.end()) } else { None }
}

/// Delete at the end of a paragraph: the next one joins it.
pub fn delete(rows: &[Row], place: usize) -> Option<Stroke> {
    let at = row_at(rows, place);
    let next = rows.get(at + 2).filter(|_| rows[at + 1].line.passed())?;
    (place == rows[at].end()).then(|| Stroke { start: place, end: next.start, text: String::new(), back: 0 })
}

/// A note as it is shown: what stands before the writing and is not shown (its properties, blank
/// lines), the writing, and the line breaks at its end.
pub fn split(note: &str) -> (&str, &str, &str) {
    let mut from = 0;
    if note.starts_with("---\n") || note.starts_with("---\r\n") {
        let mut at = 0;
        for (n, line) in note.split_inclusive('\n').enumerate() {
            at += line.len();
            if n > 0 && line.trim() == "---" {
                from = at;
                break;
            }
        }
    }
    for line in note[from..].split_inclusive('\n') {
        if !line.trim().is_empty() || !line.ends_with('\n') {
            break;
        }
        from += line.len();
    }
    let end = from + note[from..].trim_end_matches(['\n', '\r']).len();
    (&note[..from], &note[from..end], &note[end..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<Line> {
        rows(text).iter().map(|r| r.line).collect()
    }

    /// The text as it reads with every sign hidden.
    fn read_as(line: &str) -> String {
        rows(line)[0].words()
    }

    fn look(line: &str, look: Look) -> Vec<String> {
        rows(line)[0].looks.iter().filter(|l| l.2 == look).map(|(s, e, _)| line.chars().skip(*s).take(e - s).collect()).collect()
    }

    #[test]
    fn every_line_is_what_it_is() {
        use Line::*;
        assert_eq!(kinds("# Plan\n\nText\nmore\n\n- a\n  - b\n2. c\n\n> q\n\n---\n| a |\n```sh\n# not a heading\n\n```\n#tag\n###### small"),
            [Heading(1), Under, Text, Text, Gap, Item, Item, Item, Gap, Quote, Gap, Rule, Table, Fence, Code, Code, Fence, Text, Heading(3)]);
        let all = rows("Blåbær\n- é");
        assert_eq!((all[1].start, all[1].end(), all[1].sign), (7, 10, 2));
    }

    #[test]
    fn a_blank_line_between_is_space_and_one_more_is_a_paragraph_to_write() {
        use Line::*;
        assert_eq!(kinds(""), [Empty]);
        assert_eq!(kinds("a\n\nb"), [Text, Gap, Text]);
        assert_eq!(kinds("a\n\n"), [Text, Gap, Empty]);
        assert_eq!(kinds("a\n"), [Text, Empty]);
        assert_eq!(kinds("a\n\n\n\nb"), [Text, Gap, Empty, Gap, Text]);
        assert_eq!(kinds("# a\n\n"), [Heading(1), Under, Empty]);
    }

    #[test]
    fn signs_are_for_the_file_and_not_for_the_reader() {
        for (written, read) in [
            ("## Why it *matters*", "Why it matters"),
            ("a **bold** word", "a bold word"),
            ("***both***", "both"),
            ("**bold with *italic* in it**", "bold with italic in it"),
            ("~~gone~~ and `co*d*e`", "gone and co*d*e"),
            ("See [the plan](https://a.no/b) and [[Plan]] and [[Plan|this]]", "See the plan and Plan and this"),
            ("> quoted", "quoted"),
            ("snake_case_name and 2 * 3 * 4 and ~5", "snake_case_name and 2 * 3 * 4 and ~5"),
            ("**not closed, \\*nor this\\*, `nor", "**not closed, \\*nor this\\*, `nor"),
            ("[not a link] (here) [] ** **", "[not a link] (here) [] ** **"),
            ("", ""),
        ] {
            assert_eq!(read_as(written), read, "{written}");
        }
        assert_eq!(look("**bold with *italic* in it**", Look::Italic), ["italic"]);
        assert_eq!(look("***both***", Look::Bold), ["*both*"]);
        assert_eq!(look("***both***", Look::Italic), ["both"]);
        assert_eq!(look("[[Plan|this]] [a](b)", Look::Link), ["this", "a"]);
        assert_eq!(look("  - a - b", Look::Bullet), ["-"]);
        assert_eq!(look("1. a", Look::Bullet), Vec::<String>::new());
    }

    #[test]
    fn only_words_are_checked() {
        let all = rows("# Head\n\none\ntwo\n\n  - three\n2. four\n> five\n`six` **se**");
        assert_eq!(prose(&all), [(8, "one\ntwo".into()), (21, "three".into()), (30, "four".into()), (42, "`six` **se**".into())]);
        assert_eq!([(8, 11), (43, 46), (48, 50), (50, 52)].map(|(a, b)| read_as_words(&all, a, b)), [true, false, false, true]);
    }

    #[test]
    fn a_link_leads_where_it_says() {
        let all = rows("See [the plan](https://a.no/b) and [[Plan]], [[Plan#Why|this]]");
        assert_eq!([4, 5, 40, 57].map(|at| target(&all, at)), [None, Some("https://a.no/b".into()), Some("Plan".into()), Some("Plan".into())]);
    }

    /// The text after a key, with `|` for the cursor.
    fn pressed(text: &str, key: fn(&[Row], usize) -> Option<Stroke>) -> String {
        let place = text.chars().position(|c| c == '|').unwrap();
        let mut chars: Vec<char> = text.replacen('|', "", 1).chars().collect();
        let now: String = chars.iter().collect();
        let Some(stroke) = key(&rows(&now), place) else { return "nothing".into() };
        let after = stroke.start + stroke.text.chars().count() - stroke.back;
        chars.splice(stroke.start..stroke.end, stroke.text.chars());
        chars.insert(after, '|');
        chars.into_iter().collect()
    }

    #[test]
    fn enter_starts_what_comes_next() {
        let enter = |text: &str| pressed(text, |r, p| Some(super::enter(r, p)));
        assert_eq!(enter("one|"), "one\n\n|");
        assert_eq!(enter("one| two"), "one\n\n|two");
        assert_eq!(enter("one\n\n|\n\ntwo"), "one\n\n\n|\n\ntwo");
        assert_eq!(enter("# Plan|\n\ntext"), "# Plan\n\n|\n\ntext");
        assert_eq!(enter("- one|"), "- one\n- |");
        assert_eq!(enter("  9. one|"), "  9. one\n  10. |");
        assert_eq!(enter("- one\n- |"), "- one\n\n|");
        assert_eq!(enter("text\n\n- |"), "text\n\n|");
        assert_eq!(enter("> one|"), "> one\n> |");
        assert_eq!(enter("```\na|\n```"), "```\na\n|\n```");
        assert_eq!(enter("```sh|"), "```sh\n|\n```");
        assert_eq!(enter("```sh|\n```"), "```sh\n|\n```");
    }

    #[test]
    fn backspace_and_delete_join_two_paragraphs() {
        let back = |text: &str| pressed(text, super::backspace);
        assert_eq!(back("one\n\n|two"), "one|two");
        assert_eq!(back("one\n\n|"), "one|");
        assert_eq!(back("one\n\n|\n\ntwo"), "one|\n\ntwo");
        assert_eq!(back("- one\n- |two"), "- one\n|two");
        assert_eq!(back("one\n\nt|wo"), "nothing");
        assert_eq!(back("one\n|two"), "nothing");
        assert_eq!(back("|one"), "nothing");
        let delete = |text: &str| pressed(text, super::delete);
        assert_eq!(delete("one|\n\ntwo"), "one|two");
        assert_eq!(delete("on|e\n\ntwo"), "nothing");
        assert_eq!(delete("one|"), "nothing");
    }

    #[test]
    fn the_properties_are_not_shown_and_nothing_is_lost() {
        assert_eq!(split("---\ntags: [x]\n---\n\n# Plan\n\ntext\n\n"), ("---\ntags: [x]\n---\n\n", "# Plan\n\ntext", "\n\n"));
        assert_eq!(split("\n  \n  text"), ("\n  \n", "  text", ""));
        assert_eq!(split("---\nnever closed\n"), ("", "---\nnever closed", "\n"));
        for note in ["", "\n", "\n\n\n", "a", "---\n---", "---\r\na: b\r\n---\r\n\r\ntext\r\n", "---\na\n---"] {
            let (head, body, tail) = split(note);
            assert_eq!(format!("{head}{body}{tail}"), note);
            assert!(!body.contains("a: b"), "{note:?}");
        }
    }
}
