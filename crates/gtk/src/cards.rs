//! The card over the bar: which word was meant, who did it, other words for one that is right, and
//! what is worth remembering. There is one place for it, so never more than one is open. It goes
//! when the writer types, goes somewhere else, presses outside it, or presses Escape.
use super::*;
use crate::drawing::Drawing;
use crate::offering::long;
use crate::page::Mark;
use erle_writing::cause::{self, Lesson};
use erle_writing::meanings::{self, Meaning};
use erle_writing::others::{self, Put, Sense};
use erle_writing::voice::{self, Passive};

/// How many parts are looked through for what was done before the page shows what was found.
const AT_ONCE: usize = 40;
/// How many parts before a sentence are read to know who it may be about.
const BEFORE: usize = 3;
/// What an offer can have been, at most, on the line and on a card.
pub const MOST: usize = 3;

/// Words on the page, from and to, and the mark under them.
pub type About = ((usize, usize), Mark);

pub enum Card {
    /// What is offered now, each word with what it means.
    Which(Offer),
    /// Who did it.
    Who(Box<Who>),
    /// Other words for the one from `start` to `end`.
    Others { start: usize, end: usize, was: String, senses: Vec<Sense> },
    /// What the words that were put right have in common.
    Learnt(Vec<Lesson>),
}

/// A sentence on the page that could say who did it.
pub struct Who {
    start: usize,
    end: usize,
    /// "was broken": where that stands.
    said: (usize, usize),
    was: String,
    passive: Passive,
    /// Who may have done it, the likeliest first.
    likely: Vec<String>,
}

impl Card {
    /// Whether it is still about what stands on the page and is offered.
    fn stands(&self, page: &str, now: Option<&Offer>) -> bool {
        match self {
            Card::Which(offer) => now.is_some_and(|now| now.same(offer)),
            Card::Who(who) => view::cut(page, who.start, who.end) == who.was,
            Card::Others { start, end, was, .. } => view::cut(page, *start, *end) == *was,
            Card::Learnt(_) => true,
        }
    }

    /// The words on the page that it is about, if they are not the ones on offer.
    fn about(&self) -> Option<About> {
        match self {
            Card::Who(who) => Some((who.said, Mark::Passive)),
            Card::Others { start, end, .. } => Some(((*start, *end), Mark::Word)),
            Card::Which(_) | Card::Learnt(_) => None,
        }
    }
}

/// What the window keeps for the card.
#[derive(Default)]
pub struct Cards {
    open: RefCell<Option<Card>>,
    /// Something was opened or closed, and the foot is not yet drawn so.
    changed: Cell<bool>,
    /// Goes up when one opens or closes, so that an answer that comes too late opens nothing.
    turn: Cell<u64>,
    /// What was done and does not say by whom, in each part by how it reads, and whether more is
    /// being looked for.
    passives: RefCell<HashMap<String, Vec<Passive>>>,
    looking: Cell<bool>,
    /// The sentences that are to stay as they are, for as long as the window is open.
    left: RefCell<HashSet<String>>,
    /// The words that were put right in this document, as they were and as they are, and what was
    /// last shown of them.
    put_right: RefCell<Vec<(String, String)>>,
    taught: RefCell<Vec<Lesson>>,
    /// The writer is answering, and nothing was left to answer: what is found next opens by
    /// itself, and if that is nothing, what there is to remember.
    waiting: Cell<bool>,
}

/// What the words of an offer mean, if they are words that are mixed up: one for each, and last the
/// one for what was written.
fn which(offer: &Offer) -> Option<Vec<Option<Meaning>>> {
    offer.slip.and_then(|_| meanings::beside(&offer.was, &offer.offers))
}

/// The letters of the first offer that the reason is about.
pub fn lit(offer: &Offer) -> Vec<usize> {
    let Some(kind) = offer.slip else { return Vec::new() };
    let found = Found { start: 0, end: long(&offer.was), kind, why: String::new(), offers: offer.offers.clone(), sure: offer.sure };
    cause::of(&offer.was, &found).map_or_else(Vec::new, |cause| cause.lit)
}

/// A word with some of its letters lit, as a label is told.
fn markup(word: &str, lit: &[usize]) -> String {
    word.chars().enumerate().map(|(at, letter)| {
        let letter = glib::markup_escape_text(&letter.to_string());
        if lit.contains(&at) { format!("<span weight=\"900\" underline=\"single\">{letter}</span>") } else { letter.to_string() }
    }).collect()
}

/// A button with an offer on it, and some of its letters lit.
pub fn lettered(word: &str, lit: &[usize]) -> gtk::Button {
    let button = gtk::Button::with_label(word);
    if let Some(label) = button.child().and_downcast::<gtk::Label>() {
        label.set_markup(&markup(word, lit));
    }
    button
}

/// The word at `place`: where it starts and ends.
fn word_at(text: &str, place: usize) -> Option<(usize, usize)> {
    let letters: Vec<char> = text.chars().collect();
    let of_word = |at: usize| letters.get(at).is_some_and(|c| c.is_alphanumeric() || "'’".contains(*c) && at > 0 && letters[at - 1].is_alphanumeric() && letters.get(at + 1).is_some_and(|c| c.is_alphanumeric()));
    let start = (0..place.min(letters.len())).rev().take_while(|at| of_word(*at)).last().unwrap_or(place);
    let end = (place..letters.len()).take_while(|at| of_word(*at)).last().map_or(place, |at| at + 1);
    (start < end).then_some((start, end))
}

/// The words that were put right and still stand in the text. What was taken back is no lesson.
fn learnt(put_right: &[(String, String)], text: &str) -> Vec<Lesson> {
    let there: HashSet<String> = text.split(|c: char| !c.is_alphanumeric() && !"'’".contains(c)).map(str::to_lowercase).collect();
    cause::learnt(put_right.iter().filter(|(_, now)| there.contains(&now.to_lowercase())).map(|(was, now)| (was.as_str(), now.as_str())))
}

/// Another word in the place of `was`, if that still stands there. "A" in front of it becomes "an"
/// where it has to.
fn other(text: &str, start: usize, was: &str, word: &str) -> Option<Put> {
    let end = start + long(was);
    (view::cut(text, start, end) == was).then(|| others::put(text, start, end, word))
}

/// Signs that say how words look. They would be lost if the sentence were put together anew.
fn dressed(sentence: &str) -> bool {
    sentence.contains(['*', '_', '`', '[', ']', '~', '<'])
}

fn plain_label(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::builder().label(text).xalign(0.0).wrap(true).build();
    label.add_css_class(class);
    label
}

/// Buttons beside each other, as many to a row as there is room for.
pub fn rows(into: &gtk::Box, all: &[gtk::Button], room: i32) {
    let mut left = 0;
    let mut row: Option<gtk::Box> = None;
    for button in all {
        let wide = button.measure(gtk::Orientation::Horizontal, -1).1;
        let line = row.take().filter(|_| wide + system::CLOSE <= left).unwrap_or_else(|| {
            let line = gtk::Box::new(gtk::Orientation::Horizontal, system::CLOSE);
            into.append(&line);
            left = room + system::CLOSE;
            line
        });
        left -= wide + system::CLOSE;
        line.append(button);
        row = Some(line);
    }
}

impl Ui {
    /// Whether a card is open.
    pub fn carded(&self) -> bool {
        self.cards.open.borrow().is_some()
    }

    /// Whether what is open has nothing to turn down, only to put away.
    pub fn only_shows(&self) -> bool {
        matches!(*self.cards.open.borrow(), Some(Card::Others { .. } | Card::Learnt(_)))
    }

    /// Open a card in place of what stands over the bar. Not over what the writer is asking: that
    /// is theirs, and would be lost.
    fn open_card(self: &Rc<Self>, card: Card) {
        if self.asking.borrow().is_some() {
            return;
        }
        self.cards.turn.set(self.cards.turn.get() + 1);
        self.cards.open.replace(Some(card));
        self.cards.changed.set(true);
        self.footer();
    }

    /// Put the card away. What is on offer comes back on its line when the page is next looked at.
    pub fn shut(&self) {
        self.cards.turn.set(self.cards.turn.get() + 1);
        self.cards.waiting.set(false);
        if self.cards.open.take().is_some() {
            self.cards.changed.set(true);
            self.bare();
        }
    }

    /// The writer puts the card away.
    pub fn close_card(self: &Rc<Self>) {
        if self.carded() {
            self.shut();
            self.check();
        }
    }

    /// The card, if it still holds, marks the words it is about. Gives back what to mark, and
    /// whether the foot has to be drawn again because of it.
    pub fn card_about(&self, page: &str, now: Option<&Offer>) -> (Option<About>, bool) {
        if self.cards.open.borrow().as_ref().is_some_and(|card| !card.stands(page, now)) {
            self.cards.open.take();
            self.cards.turn.set(self.cards.turn.get() + 1);
            self.cards.changed.set(true);
        }
        let about = self.cards.open.borrow().as_ref().and_then(Card::about);
        (about, self.cards.changed.replace(false))
    }

    /// Draw the card that is open. Says no if none is.
    pub fn draw_card(self: &Rc<Self>) -> bool {
        let open = self.cards.open.borrow();
        let Some(card) = open.as_ref() else { return false };
        // As wide as the page leaves room for.
        let room = (self.stack.width() - 2 * (system::CLOSE + system::INSIDE)).clamp(system::LEAST.0 - 2 * (system::CLOSE + system::INSIDE), system::CARD);
        let inside = gtk::Box::new(gtk::Orientation::Vertical, system::CLOSE);
        match card {
            Card::Which(offer) => self.draw_which(&inside, offer, room),
            Card::Who(who) => self.draw_who(&inside, who, room),
            Card::Others { start, was, senses, .. } => self.draw_others(&inside, *start, was, senses, room),
            Card::Learnt(lessons) => self.draw_learnt(&inside, lessons),
        }
        // What is higher than the window leaves room for is scrolled, and nothing is cut off. The
        // words it is about stay in sight over it.
        let under = system::COVERED - system::BUTTON - 2 * system::JOINED;
        let most = (self.stack.height() - under - 2 * system::INSIDE - 3 * system::TEXT.line).max(2 * system::BAR);
        let scroll = gtk::ScrolledWindow::builder().child(&inside).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).propagate_natural_width(true).max_content_height(most).build();
        self.card.append(&scroll);
        self.card.set_visible(true);
        let tall = inside.measure(gtk::Orientation::Vertical, room).1.min(most) + 2 * system::INSIDE;
        self.sheet.cover(under + tall);
        let about = card.about().map(|((start, _), _)| start).or(match card { Card::Which(offer) => Some(offer.start), _ => None });
        if let Some(start) = about {
            self.sheet.show(start);
        }
        true
    }

    /// A button on the card, and what it does.
    fn on_card(self: &Rc<Self>, button: &gtk::Button, act: impl Fn(&Rc<Self>) + 'static) {
        button.set_focus_on_click(false);
        let on = Rc::downgrade(self);
        button.connect_clicked(move |_| if let Some(on) = on.upgrade() { act(&on) });
        self.offers.borrow_mut().push(button.clone());
    }

    /// Each word with what it means, and what was written last and apart.
    fn draw_which(self: &Rc<Self>, inside: &gtk::Box, offer: &Offer, room: i32) {
        let meanings = which(offer).unwrap_or_default();
        let (asks, wrote) = (if offer.slip == Some(Slip::Doubt) { &offer.why } else { "Which one?" }, "You wrote");
        let words: Vec<&String> = offer.offers.iter().take(MOST).collect();
        let many = words.len() as i32 + 1;
        // Beside each other where there is room, and else under each other.
        let beside = many * system::TILE + (many - 2) * system::CLOSE + system::GROUP <= room;
        let (along, across) = if beside { (gtk::Orientation::Horizontal, gtk::Orientation::Vertical) } else { (gtk::Orientation::Vertical, gtk::Orientation::Horizontal) };
        let all = gtk::Box::new(along, if beside { system::GROUP } else { system::INSIDE });
        let group = |heading: &str| {
            let group = gtk::Box::new(gtk::Orientation::Vertical, system::CLOSE);
            group.append(&plain_label(heading, "meta"));
            let tiles = gtk::Box::new(along, system::CLOSE);
            tiles.set_vexpand(true);
            group.append(&tiles);
            all.append(&group);
            tiles
        };
        let tile = |word: &str, meaning: Option<Meaning>, lit: &[usize]| {
            let what = gtk::Box::new(across, if beside { system::CLOSE } else { system::INSIDE });
            if let Some(drawing) = meaning.and_then(|m| Drawing::of(m.drawing)) {
                what.append(&drawing.shown());
            }
            let says = gtk::Box::new(gtk::Orientation::Vertical, 0);
            let name = plain_label("", "third");
            name.set_markup(&markup(word, lit));
            says.append(&name);
            if let Some(m) = meaning {
                says.append(&plain_label(m.meaning, "aside"));
                says.append(&plain_label(m.example, "meta"));
            }
            let mut next = says.first_child();
            while let Some(one) = next {
                next = one.next_sibling();
                if let Some(label) = one.downcast_ref::<gtk::Label>() {
                    label.set_max_width_chars(if beside { 14 } else { 30 });
                }
            }
            what.append(&says);
            let button = gtk::Button::builder().child(&what).build();
            button.add_css_class("tile");
            if beside { button.set_width_request(system::TILE) } else { button.set_width_request(room) }
            button
        };
        let (right, lit) = (group(asks), lit(offer));
        for (at, word) in words.into_iter().enumerate() {
            let button = tile(word, meanings.get(at).copied().flatten(), if at == 0 { &lit } else { &[] });
            let word = word.clone();
            self.on_card(&button, move |on| on.take(&word));
            right.append(&button);
        }
        let button = tile(&offer.was, meanings.last().copied().flatten(), &[]);
        button.set_tooltip_text(Some("Keep"));
        self.on_card(&button, |on| on.keep());
        group(wrote).append(&button);
        inside.append(&all);
    }

    /// The question, who it may have been, and the sentence as it would read.
    fn draw_who(self: &Rc<Self>, inside: &gtk::Box, who: &Who, room: i32) {
        inside.append(&plain_label(&who.passive.asks(), "third"));
        let first = who.likely.first().cloned().unwrap_or_default();
        let chosen = Rc::new(RefCell::new(first.clone()));
        let whole = gtk::Button::with_label(&who.passive.by(&first));
        let reads = whole.child().and_downcast::<gtk::Label>();
        if let Some(reads) = &reads {
            reads.set_wrap(true);
            reads.set_xalign(0.0);
            reads.set_max_width_chars(48);
        }
        whole.add_css_class("fill");
        let field = gtk::Entry::builder().placeholder_text("Someone else").hexpand(true).build();
        field.add_css_class("ask");
        let names: Vec<gtk::Button> = who.likely.iter().take(MOST + 1).map(|name| {
            let name = gtk::Button::with_label(name);
            name.add_css_class("chip");
            name.set_focus_on_click(false);
            name
        }).collect();
        // The sentence follows whoever is picked or written.
        let show = {
            let (passive, chosen, names, likely) = (who.passive.clone(), chosen.clone(), names.iter().map(|name| name.downgrade()).collect::<Vec<_>>(), who.likely.clone());
            Rc::new(move |name: &str| {
                chosen.replace(name.to_string());
                if let Some(reads) = &reads {
                    reads.set_label(&passive.by(name));
                }
                for (button, of) in names.iter().zip(&likely) {
                    let Some(button) = button.upgrade() else { continue };
                    if of == name { button.add_css_class("on") } else { button.remove_css_class("on") }
                }
            })
        };
        show(&first);
        for (button, name) in names.iter().zip(&who.likely) {
            let (show, name, field) = (show.clone(), name.clone(), field.downgrade());
            button.connect_clicked(move |_| {
                if let Some(field) = field.upgrade().filter(|field| !field.text().is_empty()) {
                    field.set_text("");
                }
                show(&name);
            });
        }
        // Where the sentence itself says who, there is nobody else to ask about.
        if who.passive.who.is_none() {
            rows(inside, &names, room);
            inside.append(&field);
        }
        field.connect_changed(move |field| {
            let text = field.text();
            show(if text.trim().is_empty() { &first } else { text.trim() });
        });
        let (on, by) = (Rc::downgrade(self), chosen.clone());
        field.connect_activate(move |_| if let Some(on) = on.upgrade() { on.turn_round(&by.borrow().clone()) });
        self.on_card(&whole, move |on| on.turn_round(&chosen.borrow().clone()));
        inside.append(&whole);
        let keep = gtk::Button::builder().label("Keep").halign(gtk::Align::Start).build();
        keep.add_css_class("chip");
        self.on_card(&keep, |on| {
            if let Some(Card::Who(who)) = on.cards.open.borrow().as_ref() {
                on.cards.left.borrow_mut().insert(who.was.clone());
            }
            on.close_card();
        });
        inside.append(&keep);
    }

    fn draw_others(self: &Rc<Self>, inside: &gtk::Box, start: usize, was: &str, senses: &[Sense], room: i32) {
        for sense in senses {
            let group = gtk::Box::new(gtk::Orientation::Vertical, system::JOINED);
            if !sense.says.is_empty() {
                group.append(&plain_label(sense.says, "meta"));
            }
            let words: Vec<gtk::Button> = sense.offers.iter().map(|word| {
                let button = gtk::Button::with_label(word);
                button.add_css_class("chip");
                let (was, word) = (was.to_string(), word.clone());
                self.on_card(&button, move |on| on.put(other(&on.sheet.text(), start, &was, &word)));
                button
            }).collect();
            rows(&group, &words, room);
            inside.append(&group);
        }
    }

    fn draw_learnt(self: &Rc<Self>, inside: &gtk::Box, lessons: &[Lesson]) {
        let top = gtk::Box::new(gtk::Orientation::Horizontal, system::GROUP);
        let heading = plain_label("Worth remembering", "meta");
        heading.set_hexpand(true);
        top.append(&heading);
        let close = gtk::Button::builder().icon_name("window-close-symbolic").tooltip_text("Close").build();
        close.add_css_class("flat");
        self.on_card(&close, Ui::close_card);
        top.append(&close);
        inside.append(&top);
        for lesson in lessons {
            let group = gtk::Box::new(gtk::Orientation::Vertical, 0);
            group.append(&plain_label(lesson.name, "third"));
            let words = plain_label("", "aside");
            words.set_markup(&lesson.words.iter().map(|(word, lit)| markup(word, lit)).collect::<Vec<_>>().join(", "));
            words.set_max_width_chars(48);
            group.append(&words);
            inside.append(&group);
        }
    }

    /// Put it on the page, if what it was about still stands. It is one change, which undo takes
    /// back.
    fn put(self: &Rc<Self>, put: Option<Put>) {
        self.shut();
        self.sheet.view.grab_focus();
        if let Some(Put { start, end, text }) = put {
            self.sheet.swap(start, end, &text);
            self.after(start + long(&text));
        } else {
            self.check();
        }
    }

    /// The sentence says who did it.
    fn turn_round(self: &Rc<Self>, who: &str) {
        let turned = match self.cards.open.borrow().as_ref() {
            Some(Card::Who(card)) if !who.trim().is_empty() => Some((card.start, card.was.clone(), card.passive.by(who))),
            _ => None,
        };
        if let Some((start, was, new)) = turned {
            let end = start + long(&was);
            self.put((view::cut(&self.sheet.text(), start, end) == was).then_some(Put { start, end, text: new }));
        }
    }

    /// The writer pressed a word. What is found there opens, or who did it is asked.
    pub fn pressed_word(self: &Rc<Self>, place: usize) {
        if self.asking.borrow().is_some() {
            return;
        }
        self.typing.set(false);
        self.rest();
        // A word that is pressed is asked about, also when the line was closed.
        let closed = self.hushed.replace(false);
        self.looks(From::Cursor);
        self.check();
        let there = |start: usize, end: usize| (start..=end).contains(&place);
        let now = self.offered.borrow().clone().filter(|o| there(o.start, o.end));
        if let Some(now) = now {
            return self.open_which(now);
        }
        if closed {
            self.hush();
        }
        if self.findings.borrow().iter().all(|o| !there(o.start, o.end)) && self.dotted().iter().any(|(start, end)| there(*start, *end)) {
            self.who_did(place);
        }
    }

    /// Show what the words mean that are on offer, where that is known.
    fn open_which(self: &Rc<Self>, now: Offer) {
        if which(&now).is_some() {
            self.open_card(Card::Which(now));
        }
    }

    /// Whether there is more to show of an offer than fits on the line.
    pub fn has_meanings(&self, now: &Offer) -> bool {
        which(now).is_some()
    }

    /// Show what is on offer as a card, from its line.
    pub fn show_meanings(self: &Rc<Self>) {
        let now = self.offered.borrow().clone();
        if let Some(now) = now {
            self.open_which(now);
        }
    }

    /// Something was answered. What is next opens by itself.
    pub fn go_on(self: &Rc<Self>) {
        self.cards.waiting.set(true);
        self.found_next();
        if !self.reading_on() {
            self.all_read();
        }
    }

    /// Open what is offered now, if the writer is waiting for what is next.
    pub fn found_next(self: &Rc<Self>) {
        let now = self.offered.borrow().clone().filter(|_| self.cards.waiting.get());
        if let Some(now) = now {
            self.cards.waiting.set(false);
            self.open_which(now);
        }
    }

    /// Everything on the page has been read. After the last answer comes what the words that were
    /// put right have in common, if that is new.
    pub fn all_read(self: &Rc<Self>) {
        if !self.cards.waiting.replace(false) {
            return;
        }
        let lessons = learnt(&self.cards.put_right.borrow(), &self.sheet.text());
        if !lessons.is_empty() && *self.cards.taught.borrow() != lessons {
            self.cards.taught.replace(lessons.clone());
            self.open_card(Card::Learnt(lessons));
        }
    }

    /// The writer asks what is worth remembering.
    pub fn show_learnt(self: &Rc<Self>) {
        let lessons = learnt(&self.cards.put_right.borrow(), &self.sheet.text());
        if lessons.is_empty() { self.say("Nothing yet") } else { self.open_card(Card::Learnt(lessons)) }
    }

    /// A word was put right.
    pub fn was_put_right(&self, taken: &Offer, new: &str) {
        if taken.slip == Some(Slip::Spelling) {
            self.cards.put_right.borrow_mut().push((taken.was.clone(), new.to_string()));
        }
    }

    /// Another document.
    pub fn forget_cards(&self) {
        self.shut();
        self.cards.put_right.borrow_mut().clear();
        self.cards.taught.borrow_mut().clear();
    }

    /// The word the cursor is in, and what could stand there instead.
    fn others_here(&self) -> Option<(usize, usize, String, Vec<Sense>)> {
        let cursor = self.sheet.cursor();
        let (at, text) = self.sheet.prose().into_iter().find(|(at, text)| (*at..=at + long(text)).contains(&cursor))?;
        let (start, end) = word_at(&text, cursor - at)?;
        let senses = others::others(&text, start, end);
        (!senses.is_empty() && self.sheet.read(at + start, at + end)).then(|| (at + start, at + end, view::cut(&text, start, end), senses))
    }

    /// The button for other words can be pressed where there are some.
    pub fn wordy(&self) {
        self.others.set_sensitive(self.others_here().is_some());
    }

    /// The writer asks for other words. For one that was found wrong those are what is offered.
    pub fn ask_others(self: &Rc<Self>) {
        if self.open.borrow().is_none() {
            return;
        }
        let cursor = self.sheet.cursor();
        let wrong = self.offered.borrow().clone().filter(|o| (o.start..=o.end).contains(&cursor) && which(o).is_some());
        match (wrong, self.others_here()) {
            (Some(wrong), _) => self.open_which(wrong),
            (None, Some((start, end, was, senses))) => self.open_card(Card::Others { start, end, was, senses }),
            (None, None) => self.say("No other words for that"),
        }
    }

    /// The writer asks who did it, in the sentence at `place`. Who it may be is read from what
    /// stands before it, off to the side. If the page is another by then nothing opens.
    pub fn who_did(self: &Rc<Self>, place: usize) {
        let parts = self.sheet.prose();
        let Some(at) = parts.iter().position(|(at, text)| (*at..=at + long(text)).contains(&place)) else { return };
        let mut before: String = parts[at.saturating_sub(BEFORE)..at].iter().map(|(_, text)| format!("{text}\n\n")).collect();
        let (from, text) = &parts[at];
        let (from, ahead) = (*from, long(&before));
        before.push_str(text);
        self.cards.turn.set(self.cards.turn.get() + 1);
        let (on, turn, name) = (self.clone(), self.cards.turn.get(), self.open.borrow().clone());
        glib::spawn_future_local(async move {
            let found = gtk::gio::spawn_blocking(move || {
                let passive = voice::passive(&before, ahead + place - from).filter(|p| p.start >= ahead)?;
                let likely = passive.who.clone().map_or_else(|| voice::likely(&before, &passive), |who| vec![who]);
                Some((view::cut(&before, passive.start, passive.end), passive, likely))
            }).await.ok().flatten();
            if on.cards.turn.get() != turn || *on.open.borrow() != name {
                return;
            }
            let Some((was, passive, likely)) = found.filter(|(was, _, _)| !dressed(was)) else { return on.say("This sentence is fine as it is") };
            let here = |place: usize| place - ahead + from;
            let who = Who { start: here(passive.start), end: here(passive.end), said: (here(passive.said.0), here(passive.said.1)), was, passive, likely };
            on.open_card(Card::Who(Box::new(who)));
        });
    }

    /// The words that say something was done, where a press asks by whom.
    fn dotted(&self) -> Vec<(usize, usize)> {
        let (known, left, findings) = (self.cards.passives.borrow(), self.cards.left.borrow(), self.findings.borrow());
        let cursor = self.sheet.cursor();
        let mut all = Vec::new();
        for (at, text) in self.sheet.prose() {
            for p in known.get(&text).into_iter().flatten() {
                let sentence = view::cut(&text, p.start, p.end);
                let (start, end) = (at + p.said.0, at + p.said.1);
                // What is being typed is not finished yet, and a mistake comes first.
                let now = self.typing.get() && (at + p.start..=at + p.end).contains(&cursor);
                if !now && !dressed(&sentence) && !left.contains(&sentence) && !findings.iter().any(|o| o.start < end && start < o.end) {
                    all.push((start, end));
                }
            }
        }
        all
    }

    /// Put the dots where they belong, and look for more in the parts that are new. That takes
    /// longer than a key may, so it is done off to the side.
    pub fn dots(self: &Rc<Self>) {
        let parts: HashSet<String> = self.sheet.prose().into_iter().map(|(_, text)| text).filter(|text| !text.trim().is_empty()).collect();
        self.cards.passives.borrow_mut().retain(|text, _| parts.contains(text));
        self.sheet.passives(&self.dotted());
        let new: Vec<String> = parts.into_iter().filter(|text| !self.cards.passives.borrow().contains_key(text)).take(AT_ONCE).collect();
        if new.is_empty() || self.cards.looking.replace(true) {
            return;
        }
        let on = self.clone();
        glib::spawn_future_local(async move {
            let found = gtk::gio::spawn_blocking(move || new.into_iter().map(|text| { let all = voice::passives(&text); (text, all) }).collect::<Vec<_>>()).await;
            on.cards.looking.set(false);
            // If that failed it is not tried again and again. The next key asks once more.
            if let Ok(found) = found {
                on.cards.passives.borrow_mut().extend(found);
                on.dots();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(was: &str, offers: &[&str], slip: Slip, sure: bool) -> Offer {
        Offer { start: 4, end: 4 + long(was), was: was.into(), why: String::new(), offers: offers.iter().map(|o| (*o).to_string()).collect(), kind: Kind::Hand, slip: Some(slip), sure, around: String::new(), asked: false, to: None }
    }

    #[test]
    fn the_letters_the_reason_is_about_are_lit_in_the_first_offer() {
        assert_eq!(lit(&offer("runing", &["running"], Slip::Spelling, true)), [2, 3]);
        assert!(lit(&offer("their", &["there"], Slip::Doubt, false)).is_empty());
        assert_eq!(markup("a<b", &[1]), "a<span weight=\"900\" underline=\"single\">&lt;</span>b");
    }

    #[test]
    fn what_words_mean_is_shown_only_where_they_are_mixed_up() {
        let shown = which(&offer("their", &["there"], Slip::Doubt, false)).unwrap();
        assert_eq!(shown.iter().map(|m| m.unwrap().word).collect::<Vec<_>>(), ["there", "their"]);
        assert!(which(&offer("teh", &["the"], Slip::Spelling, true)).is_none());
        assert!(which(&Offer { slip: None, ..offer("their", &["there"], Slip::Doubt, false) }).is_none(), "the editor's words say why themselves");
    }

    #[test]
    fn the_word_the_cursor_is_in_is_found() {
        let at = |place| word_at("It's an 'able' dog.", place);
        assert_eq!([at(0), at(3), at(4)], [Some((0, 4)); 3]);
        assert_eq!([at(9), at(13)], [Some((9, 13)); 2]);
        assert_eq!([at(8), at(19), at(90)], [None; 3]);
        assert_eq!(word_at("🫐 blåbær", 2), Some((2, 8)));
        assert_eq!(word_at("", 0), None);
    }

    #[test]
    fn another_word_brings_the_small_word_before_it_along_as_one_change() {
        let text = "🫐 It was a big day.";
        let put = other(text, 11, "big", "important").unwrap();
        assert_eq!(view::cut(text, 0, put.start) + &put.text + &view::cut(text, put.end, usize::MAX), "🫐 It was an important day.");
        assert_eq!(other(text, 11, "big", "major"), Some(Put { start: 11, end: 14, text: "major".into() }));
        assert_eq!(other("🫐 It was a bad day.", 11, "big", "important"), None, "it is another word now");
    }

    #[test]
    fn a_fix_that_was_taken_back_is_no_lesson() {
        let pairs = [("runing", "running"), ("stoped", "stopped")].map(|(a, b)| (a.to_string(), b.to_string()));
        assert_eq!(learnt(&pairs, "Running, she stopped.").len(), 1);
        assert!(learnt(&pairs, "Runing, she stopped.").is_empty());
    }

    #[test]
    fn a_card_is_only_about_what_stands() {
        let text = "Anna ran. The window was broken.";
        let passive = voice::passives(text).remove(0);
        let who = Card::Who(Box::new(Who { start: passive.start, end: passive.end, said: passive.said, was: view::cut(text, passive.start, passive.end), likely: voice::likely(text, &passive), passive }));
        assert!(who.stands(text, None) && !who.stands("Anna ran. The windows were broken.", None));
        let (one, other) = (offer("their", &["there"], Slip::Doubt, false), offer("its", &["it's"], Slip::Marks, false));
        let card = Card::Which(one.clone());
        assert!(card.stands("", Some(&one)) && !card.stands("", Some(&other)) && !card.stands("", None));
    }

    /// The items of a list are read one by one, and a sentence over two lines is one.
    #[test]
    fn a_sentence_is_found_where_the_page_has_it() {
        let rows = marks::rows("- The window was broken.\n- Two\n\nWe ran. The door\nwas opened.");
        let all: Vec<(String, String)> = marks::prose(&rows).into_iter().flat_map(|(_, text)| voice::passives(&text).into_iter().map(move |p| (view::cut(&text, p.start, p.end), view::cut(&text, p.said.0, p.said.1)))).collect();
        assert_eq!(all.first().map(|(whole, said)| (whole.as_str(), said.as_str())), Some(("The window was broken.", "was broken")), "{all:?}");
    }
}
