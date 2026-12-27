//! The editor: a large model, read as a publishing house reads its copy editor.
//!
//! It marks, asks, offers another word and offers another order. It applies nothing. What it
//! sends back is not trusted: this module decides which of its suggestions may be shown at all,
//! and a suggestion that is shown still changes nothing until it is accepted.
//!
//! Nothing here calls the model. The service asks it, and hands what it said to `admit`.

use crate::yours;

/// What kind of suggestion, in the words the screen uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    /// Something is wrong: a slip the rules did not catch.
    Correction,
    /// A question. Its offers, if it has any, are the writer's possible answers.
    Query,
    /// One word, and a few that could stand in its place.
    Word,
    /// The same words in another order.
    Order,
    /// Other words for some that the writer asked about. Never sent unasked.
    Change,
    /// A paragraph, or a section, to another place. Never sent unasked.
    Move,
}

impl Sort {
    pub fn name(self) -> &'static str {
        match self {
            Sort::Correction => "correction",
            Sort::Query => "query",
            Sort::Word => "word",
            Sort::Order => "order",
            Sort::Change => "change",
            Sort::Move => "move",
        }
    }

    fn named(name: &str) -> Option<Sort> {
        [Sort::Correction, Sort::Query, Sort::Word, Sort::Order, Sort::Change, Sort::Move].into_iter().find(|s| s.name() == name.trim().to_lowercase())
    }
}

/// A suggestion as the model sent it: not yet looked at.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Raw {
    pub sort: String,
    /// The words it is about, quoted exactly as they stand.
    pub was: String,
    pub offers: Vec<String>,
    pub why: String,
}

/// A suggestion that may be shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    pub sort: Sort,
    /// In characters, not bytes: what a text field counts in.
    pub start: usize,
    pub end: usize,
    pub why: String,
    pub offers: Vec<String>,
    /// For a move, where it would stand: before the character here, or at the end.
    pub to: Option<usize>,
}

/// No more than this many at once. A flood of suggestions is the editor writing the text.
pub const MOST: usize = 8;
/// A reason is a line, not an essay.
const WHY: usize = 140;

/// What the model is told. `house` is the writer's own brief, from their folder, and comes last
/// so that it can narrow what is asked but cannot widen what `admit` lets through.
pub fn brief(house: &str) -> String {
    let mut brief = String::from(
        "You are a copy editor at a publishing house, reading a writer's own text before it goes out. \
The writer wants to sound like themselves. You never rewrite. You make a short list of suggestions, \
each of which the writer will accept or refuse one at a time, and most of the text should have none.

Each suggestion has:
- sort: one of \"correction\", \"query\", \"word\", \"order\".
- was: the exact words in the text that it is about, copied character for character. Quote enough \
that the words occur only once in the text.
- offers: what could stand in their place.
- why: one short line, said to the writer.

The four sorts:
- correction: something is wrong (a wrong word, a slip of grammar, a fact the text itself contradicts). \
One offer: the smallest change that puts it right.
- query: something only the writer can settle (two things that disagree, a claim that is unclear). \
Ask it in `why`. Offers are the writer's possible answers, in their own words where you can, or none.
- word: one single word that is repeated or weak. Up to three single words as offers.
- order: a sentence or passage that would read better in another order. One offer: the same words, \
every one of them and no others, in the new order. Only capitals and punctuation may differ.

Do not suggest spelling or punctuation fixes: those are already checked. Do not smooth, formalise or \
shorten the writer's voice. Short sentences, plain words and odd turns of phrase are theirs to keep. \
At most eight suggestions; fewer is better; none is a good answer.",
    );
    let house = house.trim();
    if !house.is_empty() {
        brief.push_str("\n\nThe writer's own brief to you:\n");
        brief.push_str(house);
    }
    brief
}

/// Where `quote` stands in `text`, in characters, if it stands there exactly once.
fn place(text: &[char], quote: &[char]) -> Option<(usize, usize)> {
    if quote.is_empty() || quote.len() > text.len() {
        return None;
    }
    let mut found = (0..=text.len() - quote.len()).filter(|at| text[*at..at + quote.len()] == *quote);
    let at = found.next()?;
    found.next().is_none().then_some((at, at + quote.len()))
}

/// The same words, every one and no others, whatever their order, capitals or punctuation.
fn same_words(a: &str, b: &str) -> bool {
    yours::added(a, b).is_empty() && yours::added(b, a).is_empty()
}

fn one_line(text: &str, most: usize) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(most).collect()
}

/// The suggestions that may be shown, in the order they stand in `text`.
///
/// A suggestion is dropped, silently, when it is not one of the four sorts, when its words are
/// not in the text or are there more than once, when it offers nothing it should, when an
/// "order" brings a word that was not there or loses one that was, when a "word" is more than a
/// word, or when it lies over one already taken.
pub fn admit(text: &str, raws: &[Raw]) -> Vec<Suggestion> {
    let chars: Vec<char> = text.chars().collect();
    let mut taken: Vec<Suggestion> = Vec::new();
    for raw in raws {
        let Some(sort) = Sort::named(&raw.sort) else { continue };
        let was = raw.was.trim();
        let Some((start, end)) = place(&chars, &was.chars().collect::<Vec<_>>()) else { continue };
        let why = one_line(&raw.why, WHY);
        let mut offers: Vec<String> = Vec::new();
        for offer in raw.offers.iter().map(|o| o.trim()).filter(|o| !o.is_empty() && *o != was) {
            if !offers.iter().any(|seen| seen == offer) {
                offers.push(offer.to_string());
            }
        }
        let single = |w: &str| w.split_whitespace().count() == 1;
        let fits = match sort {
            Sort::Correction => {
                offers.truncate(1);
                !offers.is_empty()
            }
            Sort::Query => {
                offers.truncate(3);
                !why.is_empty()
            }
            Sort::Word => {
                offers.retain(|o| single(o));
                offers.truncate(3);
                single(was) && !offers.is_empty()
            }
            Sort::Order => {
                offers.truncate(1);
                offers.first().is_some_and(|o| same_words(was, o))
            }
            Sort::Change | Sort::Move => false, // only when they are asked for: see `admit_asked`
        };
        let over = taken.iter().any(|t| start < t.end && t.start < end);
        if fits && !over && taken.len() < MOST {
            taken.push(Suggestion { sort, start, end, why, offers, to: None });
        }
    }
    taken.sort_by_key(|s| s.start);
    taken
}

/// The same for a document: each suggestion is found in exactly one block, or dropped. The
/// answer says which block, and the places are counted inside that block.
pub fn admit_in(blocks: &[(u32, &str)], raws: &[Raw]) -> Vec<(u32, Suggestion)> {
    let mut taken: Vec<(u32, Suggestion)> = Vec::new();
    for raw in raws {
        let mut homes = blocks.iter().filter_map(|(id, text)| admit(text, std::slice::from_ref(raw)).pop().map(|s| (*id, s)));
        let Some((id, found)) = homes.next() else { continue };
        let over = taken.iter().any(|(at, t)| *at == id && found.start < t.end && t.start < found.end);
        if homes.next().is_none() && !over && taken.len() < MOST {
            taken.push((id, found));
        }
    }
    let order = |id: u32| blocks.iter().position(|(b, _)| *b == id);
    taken.sort_by_key(|(id, s)| (order(*id), s.start));
    taken
}

/// What the writer asks the editor to do: places marked on the page, and what was said or
/// written about them. Either may be missing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Request {
    pub marks: Vec<Mark>,
    pub note: String,
}

/// One mark, in characters. `to` is where an arrow points.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Mark {
    pub start: usize,
    pub end: usize,
    pub to: Option<usize>,
}

/// No more than this many answers to one request.
const ASKED: usize = 24;
/// How a move says that something goes last.
const LAST: &str = "END";

/// What the model is told when the writer asks. Here it may rephrase, because it was asked to.
pub fn asked_brief(house: &str) -> String {
    let mut brief = String::from(
        "You are a copy editor working beside a writer on the writer's own text. The writer has marked \
places on the page and said what they want. Answer the request, and only the request: suggest nothing \
they did not ask about. Each suggestion is accepted or refused by the writer one at a time, so make one \
for each thing they asked, in the language of the text and in the writer's own voice: plain, and with \
their words wherever those will do. Bring in no fact that is not in the text or in the request.

What was said was written down by a machine and may be misheard: take it as it was meant.

Each suggestion has:
- sort: one of \"change\", \"move\", \"query\".
- was: the exact words in the text that it is about, copied character for character. Quote enough \
that the words occur only once in the text.
- offers: see below.
- why: one line of at most ten words, said to the writer: what was asked, or what you ask.

The three sorts:
- change: other words for some of the text. One offer: what is to stand there instead. Give two or three \
only if the writer asked for a choice. To leave the words out, offer one empty string.
- move: a paragraph, or a heading with everything under it, goes to another place. `was` is words from \
the paragraph that moves. One offer: words copied exactly from the paragraph it is to stand before, or \
END if it goes last.
- query: you cannot tell what is meant, or only the writer can settle it. Ask it in `why`. Offers are \
possible answers that could stand in place of `was`, or none.

If something is both changed and moved, that is two suggestions. If the writer marked places and said \
nothing, suggest what a careful copy editor would for those places, and none is a good answer.",
    );
    let house = house.trim();
    if !house.is_empty() {
        brief.push_str("\n\nThe writer's own brief to you:\n");
        brief.push_str(house);
    }
    brief
}

/// The request as it is told to the model: the words that were marked, and what was said.
pub fn told(text: &str, request: &Request) -> String {
    let chars: Vec<char> = text.chars().collect();
    let words = |from: usize, to: usize| one_line(&chars[from.min(chars.len())..to.clamp(from.min(chars.len()), chars.len())].iter().collect::<String>(), 1000);
    let mut lines = Vec::new();
    for (n, mark) in request.marks.iter().enumerate() {
        let goes = mark.to.map(|to| match paragraphs(&chars).into_iter().find(|p| p.1 > to) {
            Some((from, end)) => format!(", with an arrow to just before \"{}\"", one_line(&words(from, end), 80)),
            None => ", with an arrow to the end".to_string(),
        });
        lines.push(format!("Mark {}: \"{}\"{}", n + 1, words(mark.start, mark.end), goes.unwrap_or_default()));
    }
    let note = request.note.trim();
    lines.push(if note.is_empty() { "The writer said nothing.".into() } else { format!("The writer said: {note}") });
    lines.join("\n")
}

/// Where each paragraph stands: what is between empty lines.
fn paragraphs(text: &[char]) -> Vec<(usize, usize)> {
    let mut found: Vec<(usize, usize)> = Vec::new();
    let mut open = false;
    let mut at = 0;
    for line in text.split(|c| *c == '\n') {
        let end = at + line.len();
        if line.iter().all(|c| c.is_whitespace()) {
            open = false;
        } else if open {
            found.last_mut().expect("it is open").1 = end;
        } else {
            found.push((at, end));
            open = true;
        }
        at = end + 1;
    }
    found
}

/// How deep a heading is, or none if the paragraph is not one.
fn level(paragraph: &[char]) -> Option<usize> {
    let deep = paragraph.iter().take_while(|c| **c == '#').count();
    ((1..=6).contains(&deep) && paragraph.get(deep) == Some(&' ')).then_some(deep)
}

/// The answers to a request that may be shown, in the order they stand in `text`.
///
/// What was asked about may be said in other words, and nothing else may: an answer is dropped
/// when its words are not in the text, when it is about a paragraph with no mark in it, when it
/// changes nothing, or when it lies over another. With nothing marked the request is about all
/// of it.
pub fn admit_asked(text: &str, request: &Request, raws: &[Raw]) -> Vec<Suggestion> {
    let chars: Vec<char> = text.chars().collect();
    let all = paragraphs(&chars);
    let touches = |a: (usize, usize), b: (usize, usize)| a.0 < b.1.max(b.0 + 1) && b.0 < a.1.max(a.0 + 1);
    let marked = |span: (usize, usize)| request.marks.is_empty() || request.marks.iter().any(|m| touches(span, (m.start, m.end)));
    let asked = |span| all.iter().any(|p| touches(*p, span) && marked(*p));
    // Words that stand in several places are those that were marked, if that is one of them.
    let find = |words: &str| {
        let quote: Vec<char> = words.trim().chars().collect();
        place(&chars, &quote).or_else(|| {
            let mut near = (0..(chars.len() + 1).saturating_sub(quote.len()))
                .map(|at| (at, at + quote.len()))
                .filter(|span| !quote.is_empty() && chars[span.0..span.1] == quote[..] && request.marks.iter().any(|m| touches(*span, (m.start, m.end))));
            near.next().filter(|_| near.next().is_none())
        })
    };
    let mut taken: Vec<Suggestion> = Vec::new();
    for raw in raws {
        let Some(sort) = Sort::named(&raw.sort) else { continue };
        let Some(span) = find(&raw.was) else { continue };
        let why = one_line(&raw.why, WHY);
        let found = match sort {
            Sort::Move => moved(&chars, &all, span, raw.offers.first().map_or("", |o| o.trim()), &find)
                .map(|((start, end), to)| Suggestion { sort, start, end, why, offers: Vec::new(), to: Some(to) }),
            _ => {
                let was = raw.was.trim();
                let mut offers: Vec<String> = Vec::new();
                for offer in raw.offers.iter().map(|o| o.trim()).filter(|o| *o != was) {
                    if !offers.iter().any(|seen| seen == offer) {
                        offers.push(offer.to_string());
                    }
                }
                offers.truncate(3);
                let sort = if sort == Sort::Query { sort } else { Sort::Change };
                let says = if sort == Sort::Query { !why.is_empty() } else { !offers.is_empty() };
                says.then_some(Suggestion { sort, start: span.0, end: span.1, why, offers, to: None })
            }
        };
        let Some(found) = found.filter(|f| asked((f.start, f.end))) else { continue };
        // A paragraph can be both changed and moved, but not twice the same.
        let over = taken.iter().any(|t| t.to.is_some() == found.to.is_some() && found.start < t.end && t.start < found.end);
        if !over && taken.len() < ASKED {
            taken.push(found);
        }
    }
    taken.sort_by_key(|s| (s.start, s.to.is_some()));
    taken
}

/// The paragraphs that go when the words at `span` do, and the place they go to. A heading takes
/// all that is under it.
fn moved(chars: &[char], all: &[(usize, usize)], span: (usize, usize), before: &str, find: &dyn Fn(&str) -> Option<(usize, usize)>) -> Option<((usize, usize), usize)> {
    let first = all.iter().position(|p| p.1 > span.0)?;
    let mut last = all.iter().rposition(|p| p.0 < span.1)?;
    if let Some(deep) = level(&chars[all[first].0..all[first].1]) {
        let under = all[first + 1..].iter().take_while(|p| level(&chars[p.0..p.1]).is_none_or(|l| l > deep)).count();
        last = last.max(first + under);
    }
    let place = if before == LAST { all.len() } else { let at = find(before)?.0; all.iter().position(|p| p.1 > at)? };
    // To where it is already is no move, and neither is into itself.
    if (first..=last + 1).contains(&place) {
        return None;
    }
    Some(((all[first].0, all[last].1), all.get(place).map_or(chars.len(), |p| p.0)))
}

/// `text` with one suggestion accepted: its offer number `pick` in place of what stood there.
/// A pick that is not there changes nothing.
pub fn apply(text: &str, suggestion: &Suggestion, pick: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let Some(offer) = suggestion.offers.get(pick) else { return text.to_string() };
    if suggestion.start > suggestion.end || suggestion.end > chars.len() {
        return text.to_string();
    }
    chars[..suggestion.start].iter().collect::<String>() + offer + &chars[suggestion.end..].iter().collect::<String>()
}

/// Whose words: how many of the words now standing were the writer's, and how many came in
/// since `before`. Moving a word, or changing its capital, does not make it someone else's.
pub fn whose(before: &str, now: &str) -> (usize, usize) {
    let theirs = yours::added(before, now).len();
    let all = now.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’')).filter(|w| !w.trim_matches(['\'', '’']).is_empty()).count();
    (all.saturating_sub(theirs), theirs)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "happy birthday Ingrid, it's Friday. the list goes out thursday and its a big list so i will need you to check the big numbers";

    fn raw(sort: &str, was: &str, offers: &[&str], why: &str) -> Raw {
        Raw { sort: sort.into(), was: was.into(), offers: offers.iter().map(|o| o.to_string()).collect(), why: why.into() }
    }

    #[test]
    fn a_query_is_shown_with_the_writers_answers() {
        let got = admit(TEXT, &[raw("query", "thursday", &["Friday", "Thursday"], "Friday above, Thursday here. Which?")]);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].sort, Sort::Query);
        assert_eq!(got[0].offers, ["Friday", "Thursday"]);
        assert_eq!(apply(TEXT, &got[0], 0), TEXT.replace("thursday", "Friday"));
    }

    #[test]
    fn words_that_are_not_in_the_text_are_not_shown() {
        assert!(admit(TEXT, &[raw("correction", "the list goes out on monday", &["x"], "")]).is_empty());
    }

    #[test]
    fn words_that_stand_twice_are_not_guessed_at() {
        assert!(admit(TEXT, &[raw("word", "big", &["long"], "twice")]).is_empty());
        let got = admit(TEXT, &[raw("order", "its a big list", &["a big list its"], "")]);
        assert_eq!(got.len(), 1, "quoted with enough around it, it is found");
    }

    #[test]
    fn another_order_may_not_bring_a_word_or_lose_one() {
        let was = "the list goes out thursday and its a big list";
        assert!(admit(TEXT, &[raw("order", was, &["The big list goes out on Thursday."], "")]).is_empty(), "brought 'on', lost words");
        assert!(admit(TEXT, &[raw("order", was, &["Its a big list and the list goes out."], "")]).is_empty(), "lost 'thursday'");
        let got = admit(TEXT, &[raw("order", was, &["Its a big list, and the list goes out Thursday"], "The size first?")]);
        assert_eq!(got.len(), 1);
        assert_eq!(whose(TEXT, &apply(TEXT, &got[0], 0)).1, 0, "no word in it is anyone else's");
    }

    #[test]
    fn another_word_is_one_word_for_one_word() {
        assert!(admit(TEXT, &[raw("word", "numbers", &["set of figures"], "")]).is_empty());
        assert!(admit(TEXT, &[raw("word", "big numbers", &["totals"], "")]).is_empty());
        let got = admit(TEXT, &[raw("word", "numbers", &["figures", "a lot of sums", "totals", "sums", "counts"], "")]);
        assert_eq!(got[0].offers, ["figures", "totals", "sums"]);
    }

    #[test]
    fn a_correction_offers_one_thing_and_it_must_differ() {
        assert!(admit(TEXT, &[raw("correction", "check", &["check"], "")]).is_empty());
        assert!(admit(TEXT, &[raw("correction", "check", &[], "")]).is_empty());
        assert_eq!(admit(TEXT, &[raw("correction", "check", &["checks", "checked"], "")])[0].offers, ["checks"]);
    }

    #[test]
    fn a_sort_that_is_not_one_of_the_four_is_not_shown() {
        assert!(admit(TEXT, &[raw("rewrite", "happy birthday Ingrid", &["Many happy returns, Ingrid"], "warmer")]).is_empty());
    }

    #[test]
    fn two_suggestions_do_not_lie_over_each_other() {
        let got = admit(TEXT, &[raw("query", "thursday", &[], "Which day?"), raw("order", "goes out thursday", &["thursday goes out"], "")]);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].sort, Sort::Query, "the first one said keeps its place");
    }

    #[test]
    fn there_is_never_a_flood() {
        let text: String = (0..20).map(|n| format!("word{n} ")).collect();
        let many: Vec<Raw> = (0..20).map(|n| raw("correction", &format!("word{n} "), &["x"], "")).collect();
        assert_eq!(admit(&text, &many).len(), MOST);
    }

    #[test]
    fn they_come_in_the_order_they_stand_and_count_in_characters() {
        let text = "blåbær på fjellet, og så hjem igjen på fredag";
        let got = admit(text, &[raw("word", "hjem", &["heim"], ""), raw("word", "fjellet", &["vidda"], "")]);
        assert_eq!(got.iter().map(|s| s.start).collect::<Vec<_>>(), [10, 25]);
        assert_eq!(apply(text, &got[0], 0), "blåbær på vidda, og så hjem igjen på fredag");
    }

    #[test]
    fn a_pick_that_is_not_there_changes_nothing() {
        let got = admit(TEXT, &[raw("query", "thursday", &[], "Which day?")]);
        assert_eq!(apply(TEXT, &got[0], 0), TEXT);
        let off = Suggestion { sort: Sort::Word, start: 5, end: 9000, why: String::new(), offers: vec!["x".into()], to: None };
        assert_eq!(apply(TEXT, &off, 0), TEXT);
    }

    const PAGE: &str = "# A plan\n\nI think we should keep it.\n\nWe meet on thursday.\n\n## Rain\n\nWe walk in the rain when it is warm.\n\nWe meet again.\n\n## Votes\n\nTwo were against it.\n";

    fn marked(words: &str) -> Mark {
        let at = PAGE[..PAGE.find(words).unwrap()].chars().count();
        Mark { start: at, end: at + words.chars().count(), to: None }
    }

    fn asking(marks: &[&str], raws: &[Raw]) -> Vec<Suggestion> {
        admit_asked(PAGE, &Request { marks: marks.iter().map(|m| marked(m)).collect(), note: String::new() }, raws)
    }

    #[test]
    fn what_was_asked_about_may_be_said_in_other_words_and_nothing_else_may() {
        let raws = [
            raw("change", "We walk in the rain when it is warm.", &["We walk in warm rain."], "Shorter."),
            raw("change", "I think we should keep it.", &["Keep it."], "Shorter."),
            raw("change", "words that are not there", &["x"], ""),
        ];
        let got = asking(&["the rain"], &raws);
        assert_eq!(got.len(), 1, "only the paragraph with a mark in it");
        assert_eq!((got[0].sort, got[0].offers[0].as_str()), (Sort::Change, "We walk in warm rain."));
        assert_eq!(asking(&[], &raws).len(), 2, "with nothing marked it is about the page");
        assert!(admit(PAGE, &raws).is_empty(), "and never unasked");
    }

    #[test]
    fn words_that_stand_twice_are_the_ones_that_were_marked() {
        let again = raw("change", "We meet", &["We talk"], "");
        assert!(asking(&["Two were"], std::slice::from_ref(&again)).is_empty());
        assert!(asking(&["We meet on", "We meet again"], std::slice::from_ref(&again)).is_empty(), "both were");
        assert_eq!(asking(&["We meet again"], &[again])[0].start, marked("We meet again").start);
    }

    #[test]
    fn leaving_out_is_an_offer_of_nothing() {
        let got = asking(&["We meet again."], &[raw("change", "We meet again.", &[""], "Out.")]);
        assert_eq!(got[0].offers, [""]);
        assert!(!apply(PAGE, &got[0], 0).contains("again."));
    }

    #[test]
    fn a_paragraph_moves_whole_and_a_heading_takes_what_is_under_it() {
        let to = |was: &str, before: &str| asking(&[was], &[raw("move", was, &[before], "Up here.")]).pop().map(|s| (s.start, s.end, s.to.unwrap()));
        let two = marked("Two were against it.");
        assert_eq!(to("Two were", "We meet on"), Some((two.start, two.end, marked("We meet on").start)));
        assert_eq!(to("## Rain", LAST), Some((marked("## Rain").start, marked("We meet again.").end, PAGE.chars().count())));
        assert_eq!(to("Two were", "nowhere"), None);
        assert_eq!(to("Two were", LAST), None, "it is there");
        assert_eq!(to("We walk", "We meet again"), None, "it is there too");
        assert_eq!(to("## Rain", "We walk"), None, "not into itself");
    }

    #[test]
    fn a_paragraph_can_be_changed_and_moved_but_not_twice_the_same() {
        let change = raw("change", "Two were against it.", &["Two said no."], "");
        let up = raw("move", "Two were", &["We meet on"], "");
        assert_eq!(asking(&["Two were"], &[change.clone(), up.clone(), change, up]).len(), 2);
    }

    #[test]
    fn the_model_is_told_the_words_that_were_marked_and_what_was_said() {
        let arrow = Mark { to: Some(marked("We meet on").start), ..marked("Two were against it.") };
        let said = told(PAGE, &Request { marks: vec![marked("the rain"), arrow, Mark { start: 9000, end: 9001, to: Some(9000) }], note: " Shorter, and this up. ".into() });
        assert_eq!(said, "Mark 1: \"the rain\"\nMark 2: \"Two were against it.\", with an arrow to just before \"We meet on thursday.\"\nMark 3: \"\", with an arrow to the end\nThe writer said: Shorter, and this up.");
        assert!(told(PAGE, &Request::default()).ends_with("said nothing."));
    }

    #[test]
    fn in_a_document_a_suggestion_belongs_to_one_block() {
        let blocks = [(4, "the list goes out thursday"), (7, "its a big list"), (9, "check the big numbers")];
        let got = admit_in(&blocks, &[
            raw("word", "numbers", &["figures"], ""),
            raw("word", "big", &["long"], "it stands in two blocks"),
            raw("query", "thursday", &["Friday"], "Which day?"),
            raw("order", "list goes out thursday its a", &["x"], "not across two blocks"),
        ]);
        assert_eq!(got.iter().map(|(id, s)| (*id, s.sort, s.start)).collect::<Vec<_>>(), [(4, Sort::Query, 18), (9, Sort::Word, 14)]);
        assert_eq!(apply(blocks[2].1, &got[1].1, 0), "check the big figures");
    }

    #[test]
    fn whose_words_counts_what_came_in() {
        assert_eq!(whose("the big list", "the long list"), (2, 1));
        assert_eq!(whose("the big list", "The list, big."), (3, 0));
    }

    #[test]
    fn the_writers_brief_comes_last_and_only_when_there_is_one() {
        assert!(!brief("  ").contains("own brief"));
        assert!(brief("Leave my short sentences alone.").ends_with("Leave my short sentences alone."));
    }
}
