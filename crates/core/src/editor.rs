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
}

impl Sort {
    pub fn name(self) -> &'static str {
        match self {
            Sort::Correction => "correction",
            Sort::Query => "query",
            Sort::Word => "word",
            Sort::Order => "order",
        }
    }

    fn named(name: &str) -> Option<Sort> {
        [Sort::Correction, Sort::Query, Sort::Word, Sort::Order].into_iter().find(|s| s.name() == name.trim().to_lowercase())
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
        };
        let over = taken.iter().any(|t| start < t.end && t.start < end);
        if fits && !over && taken.len() < MOST {
            taken.push(Suggestion { sort, start, end, why, offers });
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
        let off = Suggestion { sort: Sort::Word, start: 5, end: 9000, why: String::new(), offers: vec!["x".into()] };
        assert_eq!(apply(TEXT, &off, 0), TEXT);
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
