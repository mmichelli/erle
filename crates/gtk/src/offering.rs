//! What is offered to somebody who writes, one thing at a time: what the checker found, and what
//! the editor suggests. The promises are in spec/Suggest.tla, and the test walks this code at
//! random against them.

use crate::client::Suggestion;
use erle_core::check::Kind as Slip;
use erle_core::spine::Kind;
use std::collections::HashSet;

/// One place in the writing and what could stand there instead, counted in characters from the
/// start of the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub start: usize,
    pub end: usize,
    /// The words it is about.
    pub was: String,
    pub why: String,
    pub offers: Vec<String>,
    /// Whose words they are if the writer takes them.
    pub kind: Kind,
    /// What kind of slip it is, if the checker found it.
    pub slip: Option<Slip>,
    /// The checker knows that the first offer was meant.
    pub sure: bool,
    /// The word with the one before it and the one after, which is what is remembered when it is
    /// kept: it is right there, and not everywhere.
    pub around: String,
    /// It answers what the writer asked.
    pub asked: bool,
    /// Where the words would go to, if it is that and not other words.
    pub to: Option<usize>,
}

impl Offer {
    /// Whether the writer who keeps it says so for the whole document: that it is a word, or how
    /// it is written. "Their" is right in one place and wrong in the next.
    fn everywhere(&self) -> bool {
        matches!(self.slip, Some(Slip::Spelling | Slip::Yours))
    }

    /// The same offer, wherever on the page it stands now.
    pub fn same(&self, other: &Self) -> bool {
        let what = |o: &Self| (o.kind, o.asked, o.to.is_some());
        (&self.was, &self.why, &self.offers) == (&other.was, &other.why, &other.offers) && what(self) == what(other)
    }
}

/// What can be put right without asking, from the last to the first, so that the places of the rest
/// still hold when one is. Of two about the same words only the first is.
pub fn sure(found: &[Offer]) -> Vec<&Offer> {
    let mut all: Vec<&Offer> = found.iter().filter(|o| o.sure && o.slip.is_some_and(|slip| slip != Slip::Doubt) && !o.offers.is_empty()).collect();
    all.sort_by_key(|o| (o.start, o.end));
    let mut end = 0;
    all.retain(|o| o.start >= end && { end = o.end; true });
    all.reverse();
    all
}

/// Where to look for the next thing to offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum From {
    /// Nearest to the cursor.
    Cursor,
    /// One was just answered here: the next one after it.
    After(usize),
}

pub fn long(text: &str) -> usize {
    text.chars().count()
}

/// The words from `start` to `end` with the one before them and the one after.
pub fn around(text: &str, start: usize, end: usize) -> String {
    let (before, after) = (cut(text, 0, start), cut(text, end, usize::MAX));
    let (last, next) = (before.split_whitespace().last(), after.split_whitespace().next());
    format!("{} {} {}", last.unwrap_or_default(), cut(text, start, end), next.unwrap_or_default())
}

fn cut(text: &str, from: usize, to: usize) -> String {
    text.chars().skip(from).take(to.saturating_sub(from)).collect()
}

/// The parts of the page an editor reads: where each starts, and what it reads.
pub type Parts = [(usize, String)];

/// One answer of the editor's that the writer has not yet given one to.
#[derive(Clone, Debug)]
pub struct Edit {
    /// The words it was about when they were read: a part, or whole lines of the page. Its places
    /// are counted in these. It stands for as long as they do.
    about: String,
    found: Suggestion,
    /// For what would go to another place, the lines it would stand before, or the end.
    to: Option<Goes>,
    /// It is an answer to what the writer asked.
    asked: bool,
}

#[derive(Clone, Debug)]
enum Goes {
    Before(String),
    Last,
}

impl Edit {
    /// About one part, as it read.
    pub fn of(part: String, found: Suggestion) -> Self {
        Self { about: part, found, to: None, asked: false }
    }

    /// An answer about a page as it read: its places are counted from the start of that.
    pub fn answer(page: &str, mut found: Suggestion, to: Option<usize>) -> Option<Self> {
        let chars: Vec<char> = page.chars().collect();
        if found.start >= found.end || found.end > chars.len() {
            return None;
        }
        let (from, end) = lines(&chars, found.start, found.end);
        (found.start, found.end) = (found.start - from, found.end - from);
        let to = to.map(|to| if to >= long(page.trim_end()) { Goes::Last } else {
            let (from, end) = lines(&chars, to, to);
            // It starts at the very place, however much more has to be told to know it again.
            if from == to { Goes::Before(chars[from..end].iter().collect()) } else { Goes::Before(chars[to..].iter().collect()) }
        });
        Some(Self { about: chars[from..end].iter().collect(), found, to, asked: true })
    }

    fn was(&self) -> String {
        cut(&self.about, self.found.start, self.found.end)
    }

    /// Where on the page it is about, if it still is.
    fn stands(&self, page: &Page) -> Option<Offer> {
        let at = if self.asked { page.line(&self.about)? } else { page.parts.iter().find(|(_, text)| *text == self.about)?.0 };
        let to = match &self.to {
            None => None,
            Some(Goes::Last) => Some(page.long),
            Some(Goes::Before(lines)) => Some(page.line(lines)?),
        };
        let s = &self.found;
        Some(Offer { start: at + s.start, end: at + s.end, was: self.was(), why: s.why.clone(), offers: s.offers.clone(), kind: Kind::Edited, slip: None, sure: false, around: String::new(), asked: self.asked, to })
    }
}

/// The whole lines around some characters, and more of them until they are found in one place
/// alone.
fn lines(page: &[char], start: usize, end: usize) -> (usize, usize) {
    let back = |at: usize| page[..at].iter().rposition(|c| *c == '\n').map_or(0, |n| n + 1);
    let on = |at: usize| page[at..].iter().position(|c| *c == '\n').map_or(page.len(), |n| at + n);
    let (mut from, mut to) = (back(start), on(end));
    let once = |from: usize, to: usize| {
        let mut all = (0..=page.len() - (to - from)).filter(|at| page[*at..at + to - from] == page[from..to]);
        all.next().is_some() && all.next().is_none()
    };
    while !once(from, to) && (from > 0 || to < page.len()) {
        // On before back: the place something goes to is where its lines begin.
        if to < page.len() { to = on(to + 1) } else { from = back(from - 1) }
    }
    (from, to)
}

/// The page as it stands.
pub struct Page<'a> {
    pub text: &'a str,
    pub parts: &'a Parts,
    /// Where the writing on it ends.
    long: usize,
}

impl<'a> Page<'a> {
    pub fn new(text: &'a str, parts: &'a Parts) -> Self {
        Self { text, parts, long: long(text.trim_end()) }
    }

    /// Where these whole lines stand.
    fn line(&self, lines: &str) -> Option<usize> {
        let whole = |at: usize| (at == 0 || self.text[..at].ends_with('\n')) && (at + lines.len() == self.text.len() || self.text[at + lines.len()..].starts_with('\n'));
        self.text.match_indices(lines).map(|(at, _)| at).find(|at| whole(*at)).map(|at| long(&self.text[..at]))
    }
}

#[derive(Default)]
pub struct Offering {
    /// What the editor said and the writer has not yet answered.
    editing: Vec<Edit>,
    /// Words the writer said to keep, and suggestions turned down, for as long as the window is
    /// open.
    mine: HashSet<String>,
    refused: HashSet<(String, Vec<String>)>,
    /// What each part read when it was opened, or has been read as since.
    read: HashSet<String>,
    /// What is offered, and the part it is in. It stays until the writer does something about it.
    shown: Option<(Offer, String)>,
    /// The editor was asked, and what it said comes before anything else.
    wanted: bool,
}

impl Offering {
    /// Another document is opened. What stood in it already is read only when that is asked for.
    pub fn open(&mut self, parts: &Parts) {
        self.editing.clear();
        self.shown = None;
        self.read = parts.iter().map(|(_, text)| text.clone()).collect();
    }

    /// The cursor went somewhere: what is there comes before what was offered.
    pub fn go(&mut self) {
        self.shown = None;
    }

    /// Whether the writer said to keep these words.
    pub fn mine(&self, found: &Offer) -> bool {
        self.mine.contains(&found.around) || found.everywhere() && self.mine.contains(&found.was)
    }

    /// Whether something was written that the editor has not read.
    pub fn unread(&self, parts: &Parts) -> bool {
        parts.iter().any(|(_, text)| !self.read.contains(text))
    }

    /// The document is sent to be read, as it stands. Also when that fails: it is tried again when
    /// something more is written.
    pub fn sent<'a>(&mut self, parts: impl Iterator<Item = &'a str>) {
        self.read.extend(parts.map(String::from));
    }

    /// The editor said these. They come after the ones that are not yet answered. If they were
    /// asked for, the first of them is offered at once.
    pub fn suggested(&mut self, all: Vec<Edit>, asked: bool) {
        let answers = all.iter().any(|e| e.asked);
        for one in all {
            let turned = (one.was(), one.found.offers.clone());
            if one.asked {
                // Asked about once more, it may be said once more. It is offered in place of what
                // the editor said of these words by itself.
                self.refused.remove(&turned);
                self.editing.retain(|e| e.about != one.about || e.asked && (e.to.is_some() != one.to.is_some() || !over(e, &one)));
                self.editing.push(one);
            } else if !self.refused.contains(&turned) && !self.editing.iter().any(|e| e.about == one.about && over(e, &one)) {
                self.editing.push(one);
            }
        }
        if asked && !self.shown.as_ref().is_some_and(|(o, _)| o.kind == Kind::Edited && (o.asked || !answers)) {
            (self.shown, self.wanted) = (None, true);
        }
    }

    /// Whether the editor has said something that is not yet answered.
    pub fn any(&self) -> bool {
        !self.editing.is_empty()
    }

    /// No model is chosen any more, and nothing it said is shown.
    pub fn forget(&mut self) {
        self.editing.clear();
        if self.shown.as_ref().is_some_and(|(o, _)| o.kind == Kind::Edited) {
            self.shown = None;
        }
    }

    /// The writer keeps the words as they are.
    pub fn keep(&mut self) {
        let Some((offer, _)) = self.shown.take() else { return };
        if offer.kind != Kind::Edited {
            // The model may call the same place something else than the dictionary did.
            if offer.everywhere() {
                self.mine.insert(offer.was);
            }
            self.mine.insert(offer.around);
        } else if offer.to.is_some() {
            self.editing.retain(|e| !(e.to.is_some() && e.was() == offer.was));
        } else {
            self.refused.insert((offer.was, offer.offers));
            let refused = &self.refused;
            self.editing.retain(|e| e.to.is_some() || !refused.contains(&(e.was(), e.found.offers.clone())));
        }
    }

    /// The writer takes what is offered. If it is the editor's, its others about the same words
    /// are about them as they read with it.
    pub fn take(&mut self, offer: &str) {
        let Some((taken, _)) = self.shown.take() else { return };
        if taken.kind != Kind::Edited {
            return;
        }
        let same = |e: &Edit| e.asked == taken.asked && e.to.is_some() == taken.to.is_some() && e.was() == taken.was && e.found.offers == taken.offers && e.found.why == taken.why;
        let Some(at) = self.editing.iter().position(same) else { return };
        let one = self.editing.remove(at);
        if one.to.is_some() {
            return; // its words read as they did
        }
        let (start, end) = (one.found.start, one.found.end);
        let now = cut(&one.about, 0, start) + offer + &cut(&one.about, end, usize::MAX);
        self.editing.retain(|e| e.about != one.about || e.to.is_some() || !over(e, &one));
        for e in self.editing.iter_mut().filter(|e| e.about == one.about) {
            e.about.clone_from(&now);
            let by = |place: usize| if place >= end { place + long(offer) + start - end } else { place };
            (e.found.start, e.found.end) = (by(e.found.start), by(e.found.end));
        }
        self.read.insert(now);
    }

    /// What to offer now, with the page as it stands and what the checker found in it. What is
    /// shown stays for as long as it stands. If not, the next one: first in the part that is
    /// written in, the editor's before the checker's, and then anywhere.
    pub fn settle(&mut self, page: &Page, found: &[Offer], from: From, cursor: usize) -> Option<Offer> {
        self.editing.retain(|e| e.stands(page).is_some());
        let part = |place: usize| page.parts.iter().find(|(at, text)| (*at..=at + long(text)).contains(&place));
        let within = |place: usize| part(place).map(|(_, text)| text.clone()).unwrap_or_default();
        let edits: Vec<Offer> = self.editing.iter().filter_map(|e| e.stands(page)).collect();
        let found: Vec<Offer> = found.iter().filter(|o| !self.mine(o)).cloned().collect();
        if let Some((old, of)) = &self.shown {
            let again = edits.iter().chain(&found).filter(|o| o.same(old) && within(o.start) == *of);
            if let Some(same) = again.min_by_key(|o| o.start.abs_diff(old.start)).cloned() {
                self.shown = Some((same.clone(), of.clone()));
                return Some(same);
            }
        }
        let place = match from {
            From::Cursor => cursor,
            From::After(place) => place,
        };
        let here = part(place).map(|(at, text)| (*at, at + long(text)));
        let near = |o: &&Offer| here.is_some_and(|(from, to)| (from..=to).contains(&o.start));
        let next = |all: Vec<&Offer>| match from {
            From::After(place) => all.iter().filter(|o| o.start >= place).min_by_key(|o| o.start).or(all.first()).map(|o| (*o).clone()),
            From::Cursor => all.iter().min_by_key(|o| if cursor < o.start { o.start - cursor } else { cursor.saturating_sub(o.end) }).map(|o| (*o).clone()),
        };
        // What was asked for is answered first, from the top.
        let first = |all: &mut dyn Iterator<Item = &Offer>| all.min_by_key(|o| o.start).cloned();
        let asked = first(&mut edits.iter().filter(|o| o.asked)).or_else(|| if self.wanted { next(edits.iter().collect()) } else { None });
        self.wanted = false;
        let now = asked.or_else(|| next(edits.iter().filter(near).collect())).or_else(|| next(found.iter().filter(near).collect())).or_else(|| next(edits.iter().collect())).or_else(|| next(found.iter().collect()));
        self.shown = now.clone().map(|o| (o.clone(), within(o.start)));
        now
    }
}

/// Whether two are about some of the same words.
fn over(a: &Edit, b: &Edit) -> bool {
    a.found.start < b.found.end && b.found.start < a.found.end
}

#[cfg(test)]
mod tests {
    use super::*;
    use erle_core::answer;

    fn suggestion(start: usize, end: usize, offer: &str) -> Suggestion {
        Suggestion { block: 0, start, end, sort: "word".into(), why: "Plainer".into(), offers: vec![offer.into()] }
    }

    fn found(start: usize, was: &str) -> Offer {
        Offer { start, end: start + long(was), was: was.into(), why: "Spelling".into(), offers: vec!["x".into()], kind: Kind::Hand, slip: Some(Slip::Spelling), sure: true, around: around(was, 0, long(was)), asked: false, to: None }
    }

    /// A word that can be right, where it stands in `text`.
    fn doubt(text: &str, at: usize, start: usize, was: &str) -> Offer {
        let end = start + long(was);
        Offer { slip: Some(Slip::Doubt), sure: false, around: around(text, start, end), ..found(at + start, was) }
    }

    #[test]
    fn only_what_is_sure_is_put_right_with_all_the_others() {
        let all = [
            found(0, "teh"), doubt("", 4, 0, "their"), Offer { sure: false, ..found(10, "form") }, found(20, "aple"), Offer { slip: Some(Slip::Doubt), ..found(25, "its") },
            Offer { offers: vec![], ..found(30, "xq") }, Offer { kind: Kind::Edited, slip: None, ..found(40, "utilise") }, found(22, "le"),
        ];
        assert_eq!(sure(&all).iter().map(|o| o.start).collect::<Vec<_>>(), [20, 0]);
        assert!(sure(&all[1..3]).is_empty());
    }

    #[test]
    fn a_word_kept_in_one_place_is_still_asked_about_in_another() {
        let text = "Put it over their now. We saw their over there.";
        let parts = [(0, text.to_string())];
        for slip in [Slip::Doubt, Slip::Grammar, Slip::Marks] {
            let all = [12, 30].map(|start| Offer { slip: Some(slip), ..doubt(text, 0, start, "their") });
            let mut o = Offering::default();
            assert_eq!(o.settle(&Page::new(text, &parts), &all, From::Cursor, 0).unwrap().start, 12);
            o.keep();
            assert_eq!((o.mine(&all[0]), o.mine(&all[1])), (true, false));
            assert_eq!(o.settle(&Page::new(text, &parts), &all, From::After(17), 0).unwrap().start, 30);
            o.keep();
            assert_eq!(o.settle(&Page::new(text, &parts), &all, From::Cursor, 0), None);
        }
    }

    #[test]
    fn a_word_that_is_right_to_the_writer_is_right_everywhere() {
        let text = "Nils Blix came. Then Blix left.";
        let parts = [(0, text.to_string())];
        let all = [5, 21].map(|start| Offer { slip: Some(Slip::Spelling), ..doubt(text, 0, start, "Blix") });
        let mut o = Offering::default();
        o.settle(&Page::new(text, &parts), &all, From::Cursor, 0);
        o.keep();
        assert_eq!(o.settle(&Page::new(text, &parts), &all, From::Cursor, 0), None);
        let grammar = all.map(|one| Offer { slip: Some(Slip::Grammar), ..one });
        assert_eq!((o.mine(&grammar[0]), o.mine(&grammar[1])), (true, false), "where it was kept, whatever it is called");
    }

    #[test]
    fn what_is_offered_first_is_what_is_nearest_and_then_the_next() {
        let parts = [(0, "teh one and teh two and teh end".to_string())];
        let all = [found(0, "teh"), found(12, "teh"), found(24, "teh")];
        let at = |from, cursor| Offering::default().settle(&Page::new(&parts[0].1, &parts), &all, from, cursor).map(|o| o.start);
        assert_eq!(at(From::Cursor, 0), Some(0));
        assert_eq!(at(From::Cursor, 14), Some(12));
        assert_eq!(at(From::Cursor, 31), Some(24));
        assert_eq!(at(From::After(3), 0), Some(12));
        assert_eq!(at(From::After(28), 0), Some(0));
        assert_eq!(Offering::default().settle(&Page::new(&parts[0].1, &parts), &[], From::Cursor, 0), None);
    }

    #[test]
    fn one_taken_moves_the_others_in_its_part() {
        let text = "The lira was utilised and it was utilised again.";
        let mut o = Offering::default();
        let parts = |text: &str| vec![(10, text.to_string())];
        o.open(&parts(text));
        o.suggested([(13, 21, "used"), (33, 41, "spent"), (17, 25, "no")].map(|(from, to, offer)| Edit::of(text.into(), suggestion(from, to, offer))).into(), false);
        assert_eq!(o.editing.len(), 2, "two about the same words");
        assert_eq!(o.settle(&Page::new(text, &parts(text)), &[], From::Cursor, 10).unwrap().start, 23);
        o.take("used");
        let now = "The lira was used and it was utilised again.";
        assert!(!o.unread(&parts(now)), "its own words are not read again");
        let next = o.settle(&Page::new(now, &parts(now)), &[], From::After(27), 10).unwrap();
        assert_eq!((next.start, next.was.as_str()), (39, "utilised"));
    }

    const PAGE: &str = "# A plan\n\nWe walk in the rain.\n\nWe meet on Friday, again.\n\n## Rain\n\nIt was warm.\n";

    fn taken_from(page: &str, now: &Offer, offer: &str) -> String {
        answer::taken(page, now.start, now.end, now.to, offer)
    }

    fn place(words: &str) -> usize {
        long(&PAGE[..PAGE.find(words).unwrap()])
    }

    /// What the page reads when an answer about these words is taken.
    fn taken(words: &str, to: Option<usize>, offer: &str) -> String {
        let start = place(words);
        let mut o = Offering::default();
        let parts = [(place("We walk"), "We walk in the rain.".to_string())];
        let offers = if to.is_some() { vec![] } else { vec![offer.to_string()] };
        o.suggested(vec![Edit::answer(PAGE, Suggestion { offers, ..suggestion(start, start + long(words), "") }, to).unwrap()], true);
        let now = o.settle(&Page::new(PAGE, &parts), &[], From::Cursor, 0).unwrap();
        assert_eq!((now.was.as_str(), now.asked, now.to), (words, true, to));
        taken_from(PAGE, &now, offer)
    }

    #[test]
    fn an_answer_puts_other_words_there_or_none_or_moves_a_paragraph() {
        assert_eq!(taken("walk in the rain", None, "get wet"), PAGE.replace("walk in the rain", "get wet"));
        assert_eq!(taken(", again", None, ""), PAGE.replace(", again", ""));
        assert_eq!(taken("on Friday, ", None, ""), PAGE.replace("on Friday, ", ""));
        assert_eq!(taken("We meet on ", None, ""), PAGE.replace("We meet on ", ""));
        assert_eq!(taken("We meet on Friday, again.", None, ""), PAGE.replace("We meet on Friday, again.\n\n", ""));
        assert_eq!(taken("We meet on Friday, again.\n\n## Rain", None, "And"), PAGE.replace("We meet on Friday, again.\n\n## Rain", "And"));
        let (one, two) = ("We walk in the rain.\n\n", "We meet on Friday, again.\n\n");
        assert_eq!(taken(two.trim(), Some(place(one.trim())), ""), PAGE.replace(two, "").replace(one, &(two.to_string() + one)));
        assert_eq!(taken(one.trim(), Some(place("## Rain")), ""), PAGE.replace(one, "").replace(two, &(two.to_string() + one)));
        let last = "# A plan\n\nWe meet on Friday, again.\n\n## Rain\n\nIt was warm.\n\nWe walk in the rain.";
        assert_eq!(taken(one.trim(), Some(long(PAGE.trim_end())), ""), last);
    }

    #[test]
    fn words_that_stand_twice_are_the_ones_that_were_asked_about() {
        let page = "Again.\n\nOne.\n\nAgain.\n\nTwo.";
        let one = Edit::answer(page, suggestion(14, 20, "Once more."), None).unwrap();
        let parts = [(0, "Again.".to_string()), (8, "One.".into()), (14, "Again.".into()), (22, "Two.".into())];
        assert_eq!(one.stands(&Page::new(page, &parts)).unwrap().start, 14);
        // Something is written above it: it is found where it stands now.
        let page = format!("New.\n\n{page}");
        assert_eq!(one.stands(&Page::new(&page, &[])).unwrap().start, 20);
        assert!(one.stands(&Page::new(&page.replace("Two", "2"), &[])).is_none());
        assert!(Edit::answer("Short.", suggestion(3, 90, ""), None).is_none());
    }

    #[test]
    fn a_paragraph_that_was_changed_can_still_be_moved() {
        let start = place("We walk");
        let mut o = Offering::default();
        let change = Edit::answer(PAGE, suggestion(start, start + 20, "We got wet."), None).unwrap();
        let up = Edit::answer(PAGE, Suggestion { offers: vec![], ..suggestion(start, start + 20, "") }, Some(long(PAGE.trim_end()))).unwrap();
        o.suggested(vec![change, up], true);
        let now = o.settle(&Page::new(PAGE, &[]), &[], From::Cursor, 0).unwrap();
        o.take("We got wet.");
        let page = taken_from(PAGE, &now, "We got wet.");
        let now = o.settle(&Page::new(&page, &[]), &[], From::Cursor, 0).unwrap();
        assert_eq!((now.was.as_str(), now.to.is_some()), ("We got wet.", true));
        assert!(taken_from(&page, &now, "").ends_with("It was warm.\n\nWe got wet."));
    }

    struct Dice(u64);
    impl Dice {
        fn roll(&mut self, sides: usize) -> usize {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as usize % sides
        }
    }

    /// Whatever happens and in whatever order, the promises of spec/Suggest.tla hold.
    #[test]
    #[allow(clippy::too_many_lines)]
    fn whatever_happens_what_is_offered_keeps_what_the_spec_promises() {
        const WORDS: [&str; 7] = ["lira", "teh", "utilise", "fell", "recieve", "again", "their"];
        for seed in 0..1500 {
            let mut dice = Dice(seed);
            let mut texts: Vec<String> = (0..3).map(|n| format!("Part {n} teh utilise end.")).collect();
            let laid = |texts: &[String]| {
                let mut at = 0;
                texts.iter().map(|t| { let here = at; at += long(t) + 2; (here, t.clone()) }).collect::<Vec<_>>()
            };
            let mut o = Offering::default();
            let (mut model, mut from, mut fresh) = (true, From::Cursor, 0);
            let mut cursor = 0;
            // What the checker has looked at, and what is with the editor.
            let mut looked: HashSet<String> = HashSet::new();
            let mut flight: Option<Vec<String>> = None;
            let mut down: HashSet<(String, Vec<String>, bool)> = HashSet::new();
            let mut sure_here: HashSet<String> = HashSet::new();
            let mut sent: HashSet<String> = texts.iter().cloned().collect();
            o.open(&laid(&texts));
            let mut shown: Option<Offer> = None;
            for step in 0..60 {
                let parts = laid(&texts);
                let mut writer = true;
                match dice.roll(10) {
                    0 | 1 => {
                        // Types in a part.
                        let p = dice.roll(3);
                        fresh += 1;
                        texts[p] = format!("Part {p} {} {fresh} {}.", WORDS[dice.roll(7)], WORDS[dice.roll(7)]);
                        cursor = laid(&texts)[p].0 + 5;
                        (from, _) = (From::Cursor, o.go());
                    }
                    2 => {
                        cursor = parts[dice.roll(3)].0 + dice.roll(10);
                        (from, _) = (From::Cursor, o.go());
                    }
                    3 => if let Some(now) = &shown {
                        o.keep();
                        if now.slip == Some(Slip::Doubt) {
                            sure_here.insert(now.around.clone());
                        } else {
                            down.insert((now.was.clone(), now.offers.clone(), now.kind == Kind::Edited));
                        }
                        from = From::After(now.end);
                    },
                    4 => if let Some(now) = &shown {
                        fresh += 1;
                        let offer = now.offers.first().map_or(String::new(), |offer| format!("{offer}{fresh}"));
                        let page = taken_from(&texts.join("\n\n"), now, &offer);
                        let before = std::mem::replace(&mut texts, page.split("\n\n").map(String::from).collect());
                        assert_eq!(texts.len(), 3, "{page}");
                        if now.to.is_some() {
                            let sorted = |all: &[String]| { let mut all = all.to_vec(); all.sort(); all };
                            assert_eq!(sorted(&before), sorted(&texts), "a move changes no word");
                        }
                        o.take(&offer);
                        if now.kind == Kind::Edited {
                            // As the window does.
                            o.sent(texts.iter().filter(|t| !before.contains(t)).map(String::as_str));
                            sent.extend(texts.iter().filter(|t| !before.contains(t)).cloned());
                        }
                        from = From::After(now.start + long(&offer));
                    },
                    5 => {
                        model = !model;
                        if !model {
                            o.forget();
                        }
                    }
                    6 => {
                        writer = false;
                        looked.insert(texts[dice.roll(3)].clone());
                    }
                    7 => {
                        writer = false;
                        if model && flight.is_none() && o.unread(&parts) {
                            assert!(texts.iter().any(|t| !sent.contains(t)), "{seed} {step}: read with nothing written");
                            o.sent(texts.iter().map(String::as_str));
                            sent.extend(texts.iter().cloned());
                            flight = Some(texts.clone());
                        }
                    }
                    8 => if model {
                        // Asks about a part, and is answered at once: other words, or another place.
                        let (at, text) = &parts[dice.roll(3)];
                        let page = texts.join("\n\n");
                        let to = [None, Some(parts[dice.roll(3)].0), Some(long(&page))][dice.roll(3)];
                        let first = text.split(' ').next().map_or(0, long);
                        let one = if to.is_some() { Suggestion { offers: vec![], ..suggestion(*at, at + long(text), "") } } else { suggestion(*at, at + first, "Bit") };
                        down.retain(|(was, offers, _)| !(*was == cut(&page, one.start, one.end) && *offers == one.offers));
                        o.suggested(Edit::answer(&page, one, to).into_iter().collect(), true);
                    },
                    _ => {
                        writer = false;
                        if let Some(then) = flight.take().filter(|_| model) {
                            let all = then.iter().filter_map(|t| {
                                let byte = t.find("utilise").or_else(|| t.find("fell"))?;
                                let start = long(&t[..byte]);
                                Some(Edit::of(t.clone(), suggestion(start, start + if t[byte..].starts_with('u') { 7 } else { 4 }, "use")))
                            }).filter(|_| dice.roll(4) > 0).collect();
                            o.suggested(all, false);
                        }
                    }
                }
                let parts = laid(&texts);
                let slips: Vec<Offer> = parts.iter().filter(|(_, t)| looked.contains(t)).flat_map(|(at, t)| {
                    let slips = ["teh", "recieve"].iter().filter_map(move |w| t.find(w).map(|i| found(at + long(&t[..i]), w)));
                    slips.chain(t.find("their").map(|i| doubt(t, *at, long(&t[..i]), "their")))
                }).collect();
                let now = o.settle(&Page::new(&texts.join("\n\n"), &parts), &slips, from, cursor);
                assert!(now.as_ref().is_some_and(|n| n.asked) || !o.editing.iter().any(|e| e.asked), "AnswersFirst");
                let at = format!("seed {seed}, step {step}: {shown:?} then {now:?}");
                if let Some(now) = &now {
                    let page = texts.join("\n\n");
                    assert_eq!(cut(&page, now.start, now.end), now.was, "OnlyWhatStands, {at}");
                    let turned = down.iter().any(|(was, offers, edited)| *was == now.was && (!edited || *offers == now.offers) && *edited == (now.kind == Kind::Edited));
                    assert!(!turned || now.to.is_some(), "TurnedDown, {at}");
                    assert!(now.slip != Some(Slip::Doubt) || !sure_here.contains(&now.around), "TurnedDown where it stands, {at}");
                    assert!(model || now.kind != Kind::Edited, "NothingOfItsStays, {at}");
                }
                if !writer && shown.is_some() {
                    assert_eq!(now, shown, "Steady, {at}");
                }
                shown = now;
            }
            // InTheEnd: once the writing stops, one more read and nothing is left unread.
            o.sent(texts.iter().map(String::as_str));
            assert!(!o.unread(&laid(&texts)));
        }
    }
}
