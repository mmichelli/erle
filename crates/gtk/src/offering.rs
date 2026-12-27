//! What is offered to somebody who writes, one thing at a time: what the checker found, and what
//! the editor suggests. The promises are in spec/Suggest.tla, and the test walks this code at
//! random against them.

use crate::client::Suggestion;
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
}

impl Offer {
    /// The same offer, wherever on the page it stands now.
    pub fn same(&self, other: &Self) -> bool {
        (&self.was, &self.why, &self.offers, self.kind) == (&other.was, &other.why, &other.offers, other.kind)
    }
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

fn cut(text: &str, from: usize, to: usize) -> String {
    text.chars().skip(from).take(to.saturating_sub(from)).collect()
}

/// The parts of the page an editor reads: where each starts, and what it reads.
pub type Parts = [(usize, String)];

#[derive(Default)]
pub struct Offering {
    /// What the editor suggested and the writer has not yet answered, each with the part it is
    /// about as that read.
    editing: Vec<(String, Suggestion)>,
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
    pub fn mine(&self, words: &str) -> bool {
        self.mine.contains(words)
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

    /// The editor suggested these, each about a part as it read. They come after the ones that
    /// are not yet answered. If they were asked for, the first of them is offered at once.
    pub fn suggested(&mut self, all: Vec<(String, Suggestion)>, asked: bool) {
        for (part, one) in all {
            let over = self.editing.iter().any(|(of, s)| *of == part && s.start < one.end && one.start < s.end);
            let turned = (cut(&part, one.start, one.end), one.offers.clone());
            if !over && !self.refused.contains(&turned) {
                self.editing.push((part, one));
            }
        }
        if asked && !self.shown.as_ref().is_some_and(|(o, _)| o.kind == Kind::Edited) {
            (self.shown, self.wanted) = (None, true);
        }
    }

    /// Whether the editor has suggested something that is not yet answered.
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
        if offer.kind == Kind::Edited {
            self.refused.insert((offer.was, offer.offers));
            let refused = &self.refused;
            self.editing.retain(|(part, s)| !refused.contains(&(cut(part, s.start, s.end), s.offers.clone())));
        } else {
            self.mine.insert(offer.was);
        }
    }

    /// The writer takes what is offered. If it is the editor's, its others about the same part are
    /// about the part as it reads with it.
    pub fn take(&mut self, offer: &str) {
        let Some((taken, part)) = self.shown.take() else { return };
        if taken.kind != Kind::Edited {
            return;
        }
        let Some(at) = self.editing.iter().position(|(of, s)| *of == part && cut(of, s.start, s.end) == taken.was && s.offers == taken.offers && s.why == taken.why) else { return };
        let (_, taken) = self.editing.remove(at);
        let now = cut(&part, 0, taken.start) + offer + &cut(&part, taken.end, usize::MAX);
        self.editing.retain(|(of, s)| *of != part || s.end <= taken.start || s.start >= taken.end);
        for (of, s) in self.editing.iter_mut().filter(|(of, _)| *of == part) {
            of.clone_from(&now);
            if s.start >= taken.end {
                (s.start, s.end) = (s.start + long(offer) + taken.start - taken.end, s.end + long(offer) + taken.start - taken.end);
            }
        }
        self.read.insert(now);
    }

    /// What to offer now, with the page as it stands and what the checker found in it. What is
    /// shown stays for as long as it stands. If not, the next one: first in the part that is
    /// written in, the editor's before the checker's, and then anywhere.
    pub fn settle(&mut self, parts: &Parts, found: &[Offer], from: From, cursor: usize) -> Option<Offer> {
        self.editing.retain(|(of, _)| parts.iter().any(|(_, text)| text == of));
        let part = |place: usize| parts.iter().find(|(at, text)| (*at..=at + long(text)).contains(&place));
        let within = |place: usize| part(place).map(|(_, text)| text.clone()).unwrap_or_default();
        let edits: Vec<Offer> = self.editing.iter().filter_map(|(of, s)| {
            let at = parts.iter().find(|(_, text)| text == of)?.0;
            Some(Offer { start: at + s.start, end: at + s.end, was: cut(of, s.start, s.end), why: s.why.clone(), offers: s.offers.clone(), kind: Kind::Edited })
        }).collect();
        let found: Vec<Offer> = found.iter().filter(|o| !self.mine.contains(&o.was)).cloned().collect();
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
        let asked = if std::mem::take(&mut self.wanted) { next(edits.iter().collect()) } else { None };
        let now = asked.or_else(|| next(edits.iter().filter(near).collect())).or_else(|| next(found.iter().filter(near).collect())).or_else(|| next(edits.iter().collect())).or_else(|| next(found.iter().collect()));
        self.shown = now.clone().map(|o| (o.clone(), within(o.start)));
        now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn suggestion(start: usize, end: usize, offer: &str) -> Suggestion {
        Suggestion { block: 0, start, end, sort: "word".into(), why: "Plainer".into(), offers: vec![offer.into()] }
    }

    fn found(start: usize, was: &str) -> Offer {
        Offer { start, end: start + long(was), was: was.into(), why: "Spelling".into(), offers: vec!["x".into()], kind: Kind::Hand }
    }

    #[test]
    fn what_is_offered_first_is_what_is_nearest_and_then_the_next() {
        let parts = [(0, "teh one and teh two and teh end".to_string())];
        let all = [found(0, "teh"), found(12, "teh"), found(24, "teh")];
        let at = |from, cursor| Offering::default().settle(&parts, &all, from, cursor).map(|o| o.start);
        assert_eq!(at(From::Cursor, 0), Some(0));
        assert_eq!(at(From::Cursor, 14), Some(12));
        assert_eq!(at(From::Cursor, 31), Some(24));
        assert_eq!(at(From::After(3), 0), Some(12));
        assert_eq!(at(From::After(28), 0), Some(0));
        assert_eq!(Offering::default().settle(&parts, &[], From::Cursor, 0), None);
    }

    #[test]
    fn one_taken_moves_the_others_in_its_part() {
        let text = "The lira was utilised and it was utilised again.";
        let mut o = Offering::default();
        let parts = |text: &str| vec![(10, text.to_string())];
        o.open(&parts(text));
        o.suggested(vec![(text.into(), suggestion(13, 21, "used")), (text.into(), suggestion(33, 41, "spent")), (text.into(), suggestion(17, 25, "no"))], false);
        assert_eq!(o.editing.len(), 2, "two about the same words");
        assert_eq!(o.settle(&parts(text), &[], From::Cursor, 10).unwrap().start, 23);
        o.take("used");
        let now = "The lira was used and it was utilised again.";
        assert!(!o.unread(&parts(now)), "its own words are not read again");
        let next = o.settle(&parts(now), &[], From::After(27), 10).unwrap();
        assert_eq!((next.start, next.was.as_str()), (39, "utilised"));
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
        const WORDS: [&str; 6] = ["lira", "teh", "utilise", "fell", "recieve", "again"];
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
            let mut sent: HashSet<String> = texts.iter().cloned().collect();
            o.open(&laid(&texts));
            let mut shown: Option<Offer> = None;
            for step in 0..60 {
                let parts = laid(&texts);
                let mut writer = true;
                match dice.roll(9) {
                    0 | 1 => {
                        // Types in a part.
                        let p = dice.roll(3);
                        fresh += 1;
                        texts[p] = format!("Part {p} {} {fresh} {}.", WORDS[dice.roll(6)], WORDS[dice.roll(6)]);
                        cursor = laid(&texts)[p].0 + 5;
                        (from, _) = (From::Cursor, o.go());
                    }
                    2 => {
                        cursor = parts[dice.roll(3)].0 + dice.roll(10);
                        (from, _) = (From::Cursor, o.go());
                    }
                    3 => if let Some(now) = &shown {
                        o.keep();
                        down.insert((now.was.clone(), now.offers.clone(), now.kind == Kind::Edited));
                        from = From::After(now.end);
                    },
                    4 => if let Some(now) = &shown {
                        let p = parts.iter().position(|(at, t)| (*at..=at + long(t)).contains(&now.start)).unwrap();
                        let (at, text) = &parts[p];
                        fresh += 1;
                        let offer = format!("{}{fresh}", now.offers[0]);
                        texts[p] = cut(text, 0, now.start - at) + &offer + &cut(text, now.end - at, usize::MAX);
                        o.take(&offer);
                        if now.kind == Kind::Edited {
                            sent.insert(texts[p].clone());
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
                    _ => {
                        writer = false;
                        if let Some(then) = flight.take().filter(|_| model) {
                            let all = then.iter().filter_map(|t| {
                                let byte = t.find("utilise").or_else(|| t.find("fell"))?;
                                let start = long(&t[..byte]);
                                Some((t.clone(), suggestion(start, start + if t[byte..].starts_with('u') { 7 } else { 4 }, "use")))
                            }).filter(|_| dice.roll(4) > 0).collect();
                            o.suggested(all, false);
                        }
                    }
                }
                let parts = laid(&texts);
                let slips: Vec<Offer> = parts.iter().filter(|(_, t)| looked.contains(t)).flat_map(|(at, t)| {
                    ["teh", "recieve"].iter().filter_map(move |w| t.find(w).map(|i| found(at + long(&t[..i]), w)))
                }).collect();
                let now = o.settle(&parts, &slips, from, cursor);
                let at = format!("seed {seed}, step {step}: {shown:?} then {now:?}");
                if let Some(now) = &now {
                    let page = texts.join("\n\n");
                    assert_eq!(cut(&page, now.start, now.end), now.was, "OnlyWhatStands, {at}");
                    let turned = down.iter().any(|(was, offers, edited)| *was == now.was && (!edited || *offers == now.offers) && *edited == (now.kind == Kind::Edited));
                    assert!(!turned, "TurnedDown, {at}");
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
