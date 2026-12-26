//! Writing in the open document: it is on the page as it stands in the folder, what is typed is
//! written down on its own, and what is written elsewhere is brought in around the cursor.
use super::*;
use erle_core::merge;
use erle_vault::Written;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How long after the last key: the words are checked, and the note is written down.
const CHECKED: u64 = 150;
const WRITTEN: u64 = 500;
/// Checking a long document: how long at a time before the window gets its turn, and how often
/// what was found so far is shown.
const TURN: Duration = Duration::from_millis(6);
const SHOWN: Duration = Duration::from_millis(400);
/// How long until a note that could not be written is tried again.
const AGAIN: u64 = 5000;
/// How long a program that is writing a note leaves it empty, at most.
const EMPTIED: Duration = Duration::from_millis(50);

/// Something that could stand in place of some words on the page.
#[derive(Clone, PartialEq)]
pub struct Offer {
    start: usize,
    end: usize,
    /// The words it is about.
    was: String,
    why: String,
    offers: Vec<String>,
    /// Whose words they are if the writer takes them.
    kind: Kind,
}

/// Which finding is offered on first.
#[derive(Clone, Copy)]
pub enum From {
    /// The one nearest to the cursor.
    Cursor,
    /// One was just answered here: the next one after it.
    After(usize),
}

/// The open document, as the window knows it.
#[derive(Default)]
pub struct Open {
    /// The note as it was last seen in the folder.
    was: String,
    /// What stands before and after the writing and is not shown.
    head: String,
    tail: String,
    pub doc: Spine,
}

impl Open {
    /// Take a note as it stands: what of it is written on the page, and what stands around that.
    fn around<'a>(&mut self, note: &'a str) -> &'a str {
        let (head, body, tail) = marks::split(note);
        self.head = head.into();
        // A note started here ends its last line.
        self.tail = if body.is_empty() { "\n".into() } else { tail.into() };
        body
    }
}

fn long(text: &str) -> usize {
    text.chars().count()
}

/// How many characters open a block in the note before its words: the signs of a heading.
fn sign(block: &Block) -> usize {
    if block.level > 0 { usize::from(block.level) + 1 } else { 0 }
}

/// Each block of a document and where its words start, counted from the start of the note.
fn places(doc: &Spine) -> Vec<(usize, &Block)> {
    let all: usize = doc.blocks().iter().map(|b| sign(b) + long(&b.text) + long(&b.gap)).sum();
    let mut at = long(&doc.markdown()) - all;
    doc.blocks().iter().map(|b| {
        let start = at + sign(b);
        at = start + long(&b.text) + long(&b.gap);
        (start, b)
    }).collect()
}

/// The parts an editor reads in a text, and where each starts.
fn parts(text: &str) -> Vec<(usize, String)> {
    let doc = Spine::default().typed(text);
    places(&doc).into_iter().filter(|(_, b)| b.prose()).map(|(at, b)| (at, b.text.clone())).collect()
}

/// Each offer once.
fn once(offers: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for offer in offers {
        if !out.contains(offer) {
            out.push(offer.clone());
        }
    }
    out
}

/// The finding to offer on: the one nearest to the cursor, or the next one after a place.
fn first(all: &[Offer], from: From, cursor: usize) -> Option<&Offer> {
    match from {
        From::After(place) => all.iter().find(|o| o.start >= place).or(all.first()),
        From::Cursor => all.iter().min_by_key(|o| if cursor < o.start { o.start - cursor } else { cursor.saturating_sub(o.end) }),
    }
}

impl Ui {
    /// The note as the page has it now.
    fn whole(&self) -> String {
        let open = self.note.borrow();
        let text = self.sheet.text();
        let writing = text.trim_end_matches('\n');
        let tail = if writing.is_empty() { "" } else { &open.tail };
        format!("{}{writing}{tail}", open.head)
    }

    /// Put a document on the page.
    pub fn show(self: &Rc<Self>, name: &str, select: Option<BlockId>) {
        if self.open.borrow().as_deref() != Some(name) && !self.leave() {
            return;
        }
        let opened = self.vault.borrow().as_ref().map(|v| v.open(name));
        self.clear();
        self.empty();
        let Some(Ok(doc)) = opened else { return };
        self.open.replace(Some(name.to_string()));
        self.tools.set_sensitive(true);
        self.head.set_label(tree::leaf(name));
        self.stand(tree::within(name));
        self.seen.set(self.changed(name));
        let note = doc.markdown();
        let mut open = Open { was: note.clone(), doc, ..Open::default() };
        let body = open.around(&note);
        self.sheet.open(body);
        self.note.replace(open);
        self.outline();
        let at = select.and_then(|id| self.place(id));
        self.edited();
        self.stack.set_visible_child_name("writing");
        // In Vim's habit a document is read until `i`, unless there is nothing in it to read.
        self.sheet.view.set_editable(self.habit.get() != Habit::Vim || body.is_empty());
        if let Some(at) = at {
            self.sheet.go(at);
        }
        self.next.set(From::Cursor);
        self.soon();
    }

    /// Write down what was typed before something else is shown. Says no if it could not be.
    pub fn leave(self: &Rc<Self>) -> bool {
        if let Some(keep) = self.leaving.take() {
            keep();
        }
        self.save()
    }

    /// The writer typed something.
    pub fn typed(self: &Rc<Self>) {
        self.typing.set(true);
        self.next.set(From::Cursor);
        self.soon();
        self.save_in(WRITTEN);
    }

    fn save_in(self: &Rc<Self>, wait: u64) {
        let on = self.clone();
        self.later(&self.saving, wait, move || {
            on.save();
        });
    }

    /// Do something a while from now, unless it is asked for again before that.
    fn later(&self, timer: &Rc<Cell<Option<glib::SourceId>>>, wait: u64, act: impl FnOnce() + 'static) {
        if let Some(before) = timer.take() {
            before.remove();
        }
        let gone = timer.clone();
        timer.set(Some(glib::timeout_add_local_once(Duration::from_millis(wait), move || {
            gone.set(None);
            act();
        })));
    }

    /// The cursor went somewhere else.
    pub fn moved(self: &Rc<Self>) {
        self.typing.set(false);
        self.next.set(From::Cursor);
        self.soon();
    }

    /// Check the words when the writer stops for a moment.
    fn soon(self: &Rc<Self>) {
        let on = self.clone();
        self.later(&self.checking, CHECKED, move || on.check());
    }

    /// Write the note down if it is not as it was last seen. What somebody else wrote in it
    /// meanwhile is brought in first, never written over.
    pub fn save(self: &Rc<Self>) -> bool {
        if let Some(timer) = self.saving.take() {
            timer.remove();
        }
        let Some(name) = self.open.borrow().clone() else { return true };
        for again in 0..5 {
            let now = self.whole();
            if now == self.note.borrow().was {
                self.failing.set(false);
                return true;
            }
            match self.write(&name, &now) {
                Some(Ok(Written::Down(doc))) => {
                    self.seen.set(self.changed(&name));
                    let mut open = self.note.borrow_mut();
                    open.was = now;
                    open.doc = doc;
                    drop(open);
                    self.failing.set(false);
                    self.edited();
                    return true;
                }
                // Some programs empty a note and then write it. Emptied is looked at twice.
                Some(Ok(Written::Changed(stands))) if stands.is_empty() && again == 0 => std::thread::sleep(EMPTIED),
                Some(Ok(Written::Changed(stands))) => drop(self.join(&stands)),
                Some(Err(why)) => {
                    if !self.failing.replace(true) {
                        self.say(&why);
                    }
                    break;
                }
                None => return true,
            }
        }
        self.save_in(AGAIN);
        false
    }

    /// Have the note written. The service does it where it keeps the folder, so that two programs
    /// do not write the same note; the window does it itself where there is no service to ask.
    fn write(&self, name: &str, now: &str) -> Option<Result<Written, String>> {
        let vault = self.vault.borrow();
        let vault = vault.as_ref()?;
        let was = &self.note.borrow().was;
        match self.server().and_then(|s| s.write(name, was, now)) {
            Some(Ok(Some(stands))) => Some(Ok(Written::Changed(stands))),
            Some(Ok(None)) => Some(vault.open(name).map_err(why).map(|doc| {
                // Somebody else may have written in it again since.
                let stands = doc.markdown();
                if stands == now { Written::Down(doc) } else { Written::Changed(stands) }
            })),
            Some(Err(why)) => Some(Err(why)),
            None => Some(vault.write(name, was, now, &erle_vault::clock()).map_err(why)),
        }
    }

    /// Bring in what was written in the note elsewhere, around what was typed here. Gives back
    /// where the last of it ends.
    fn join(&self, stands: &str) -> Option<usize> {
        let all = merge::merge(&self.note.borrow().was, &self.whole(), stands);
        let body = {
            let mut open = self.note.borrow_mut();
            open.was = stands.into();
            open.around(&all)
        };
        let text = self.sheet.text();
        let written = long(text.trim_end_matches('\n'));
        if self.sheet.cursor() > written && !body.is_empty() {
            // In a paragraph just begun at the end: it stays the last one, and the cursor in it.
            let ends = self.sheet.put(&format!("{body}\n\n"));
            self.sheet.go(long(body) + 2);
            return ends.map(|_| long(body));
        }
        self.sheet.put(body)
    }

    /// Show what was changed in the note elsewhere: said into it from the phone, or written in
    /// Obsidian. Gives back where the last of it ends.
    pub fn follow(self: &Rc<Self>) -> Option<usize> {
        let name = self.open.borrow().clone()?;
        let changed = self.changed(&name);
        if changed == self.seen.get() {
            return None;
        }
        if changed.is_none() {
            // Deleted or renamed elsewhere. What was typed and not yet written down is not lost.
            if self.whole() != self.note.borrow().was {
                self.save();
            } else {
                self.clear();
                self.empty();
                self.stack.set_visible_child_name("page");
            }
            self.list();
            return None;
        }
        // The time is taken before the note is read, so what is written in between is seen next time.
        let read = || Some((self.changed(&name), self.vault.borrow().as_ref()?.open(&name).ok()?));
        let mut now = read()?;
        if now.1.markdown().is_empty() {
            std::thread::sleep(EMPTIED);
            now = read()?;
        }
        let (changed, doc) = now;
        self.seen.set(changed);
        let stands = doc.markdown();
        let ends = self.join(&stands);
        self.note.borrow_mut().doc = doc;
        self.save();
        self.edited();
        self.soon();
        ends
    }

    /// Ask for one change to the document, say why if it is refused, and show what stands. Gives
    /// back whether it was done.
    pub fn change(self: &Rc<Self>, op: &Op) -> bool {
        let Some(name) = self.open.borrow().clone() else { return false };
        if !self.save() {
            return false;
        }
        let asked = self.server().and_then(|s| s.change("/doc/change", &serde_json::json!({"name": name, "change": erle_vault::asked(op)})));
        let done = self.vault.borrow().as_ref().map(|v| match asked {
            Some(done) => done.and_then(|_| v.open(&name).map_err(why)),
            None => v.change(&name, op, &erle_vault::clock()).map_err(why),
        });
        match done {
            Some(Ok(doc)) => {
                self.seen.set(self.changed(&name));
                self.join(&doc.markdown());
                self.note.borrow_mut().doc = doc;
                self.edited();
                self.check();
                true
            }
            Some(Err(why)) => {
                self.say(&why);
                false
            }
            None => false,
        }
    }

    /// Where a block's words start on the page.
    fn place(&self, id: BlockId) -> Option<usize> {
        let open = self.note.borrow();
        let at = places(&open.doc).iter().find(|(_, b)| b.id == id)?.0;
        at.checked_sub(long(&open.head))
    }

    /// The block the cursor is in, and how far into its words. Right after typing it is written
    /// down first: only a note that is written down has blocks.
    fn here(self: &Rc<Self>) -> Option<(BlockId, usize)> {
        self.save();
        let open = self.note.borrow();
        let cursor = self.sheet.cursor() + long(&open.head);
        places(&open.doc).into_iter().find(|(at, b)| (at - sign(b)..=at + long(&b.text)).contains(&cursor)).map(|(at, b)| (b.id, cursor.saturating_sub(at)))
    }

    /// The last block that starts before the cursor: what is said goes after it.
    pub fn before(self: &Rc<Self>) -> Option<BlockId> {
        self.save();
        let open = self.note.borrow();
        let cursor = self.sheet.cursor() + long(&open.head);
        places(&open.doc).into_iter().take_while(|(at, _)| *at <= cursor).last().map(|(_, b)| b.id)
    }

    /// The part a key is about: the one the cursor is in.
    pub fn part(self: &Rc<Self>) -> Option<(BlockId, usize)> {
        self.here()
    }

    /// A change to the part a key is about, and the cursor where it was in it.
    pub fn alter(self: &Rc<Self>, op: impl Fn(&Spine, BlockId) -> Option<Op>) {
        let Some((id, into)) = self.part() else { return };
        let asked = op(&self.note.borrow().doc, id);
        let Some(asked) = asked else { return };
        if !self.change(&asked) {
            return;
        }
        if let Some(at) = self.place(id) {
            self.sheet.go(at + into);
        }
    }

    /// Mark the parts that are the editor's words.
    fn edited(&self) {
        let open = self.note.borrow();
        let before = long(&open.head);
        let all: Vec<(usize, usize)> = places(&open.doc).into_iter().filter(|(_, b)| b.kind == Kind::Edited).map(|(at, b)| (at - before, at - before + long(&b.text))).collect();
        self.sheet.edited(&all);
    }

    /// Check the words on the page. A part that reads as it did is not checked again; one that
    /// has not been seen is checked in a moment nothing else is waiting for.
    pub fn check(self: &Rc<Self>) {
        self.outline();
        self.names();
        let parts = self.sheet.prose();
        let cursor = self.sheet.cursor();
        let mut all = Vec::new();
        let mut waiting = VecDeque::new();
        {
            let mut checked = self.checked.borrow_mut();
            let there: HashSet<&str> = parts.iter().map(|(_, text)| text.as_str()).collect();
            checked.retain(|text, _| there.contains(text.as_str()));
            // From the cursor on, and then what is above it.
            let here = parts.iter().position(|(at, text)| at + long(text) >= cursor).unwrap_or(0);
            waiting.extend(parts[here..].iter().chain(&parts[..here]).map(|(_, text)| text).filter(|text| !checked.contains_key(*text)).cloned());
            for (at, text) in &parts {
                let Some(found) = checked.get(text) else { continue };
                let kept = self.kept.borrow();
                let found: Vec<Offer> = found.iter().map(|f| Offer {
                    start: at + f.start, end: at + f.end, was: view::about(text, f), why: f.why.clone(), offers: once(&f.offers), kind: Kind::Hand,
                })
                // The word being typed is not finished yet.
                .filter(|o| !kept.contains(&o.was) && !(self.typing.get() && o.end == cursor) && self.sheet.read(o.start, o.end)
                    && !(self.sheet.opens_item(o.start) && o.offers.iter().any(|offer| offer.to_lowercase() == o.was.to_lowercase()))).collect();
                let spans: Vec<(usize, usize)> = found.iter().map(|o| (o.start, o.end)).collect();
                self.sheet.found(*at, at + long(text), &spans);
                all.extend(found);
            }
        }
        self.findings.replace(all);
        self.footer();
        let more = !waiting.is_empty();
        self.unchecked.replace(waiting);
        if more && !self.at_it.replace(true) {
            self.check_on(Instant::now());
        }
    }

    /// Check what waits, a little at a time. `shown` is when the page last showed what was found.
    fn check_on(self: &Rc<Self>, shown: Instant) {
        let on = self.clone();
        glib::idle_add_local_once(move || {
            let began = Instant::now();
            while began.elapsed() < TURN {
                let Some(text) = on.unchecked.borrow_mut().pop_front() else { break };
                let found = on.checker.borrow_mut().check(&text, &on.table.borrow());
                on.checked.borrow_mut().insert(text, found);
            }
            if !on.unchecked.borrow().is_empty() && shown.elapsed() < SHOWN {
                return on.check_on(shown);
            }
            on.at_it.set(false);
            on.check();
        });
    }

    /// The names in the style sheet, read again when it has changed.
    fn names(&self) {
        let Some(sheet) = self.vault.borrow().as_ref().map(|v| v.root.join("Style sheet.md")) else { return };
        let changed = std::fs::metadata(&sheet).and_then(|m| m.modified()).ok();
        if self.named_at.replace(Some((sheet.clone(), changed))) != Some((sheet.clone(), changed)) {
            self.table.replace(Table::load(&sheet));
            self.checked.borrow_mut().clear();
            self.unchecked.borrow_mut().clear();
        }
    }

    /// The headings, on the left.
    fn outline(&self) {
        let now = self.sheet.headings();
        let same = {
            let was = self.outlined.borrow();
            was.len() == now.len() && was.iter().zip(&now).all(|(a, b)| (a.1, &a.2) == (b.1, &b.2))
        };
        self.outlined.replace(now);
        if !same {
            self.head_rows();
        }
    }

    /// What is offered now, on the line above the bar: the words, what could stand there, and
    /// "Keep mine". One at a time. Nothing found, and the line is not there.
    pub fn footer(self: &Rc<Self>) {
        let suggested = self.suggested();
        let now = suggested.or_else(|| first(&self.findings.borrow(), self.next.get(), self.sheet.cursor()).cloned());
        self.sheet.offered(now.as_ref().map(|o| (o.start, o.end)));
        let same = |a: &Option<Offer>, b: &Option<Offer>| match (a, b) {
            (Some(a), Some(b)) => (&a.was, &a.why, &a.offers) == (&b.was, &b.why, &b.offers),
            (None, None) => true,
            _ => false,
        };
        let was = self.offered.replace(now.clone());
        if same(&was, &now) {
            return;
        }
        self.bare();
        let Some(now) = now else { return };
        self.foot.set_visible(true);
        let about = label(if now.kind == Kind::Edited && !now.why.is_empty() { &now.why } else { &now.was }, "meta");
        about.set_wrap(false);
        about.set_selectable(false);
        about.set_ellipsize(gtk::pango::EllipsizeMode::End);
        about.set_max_width_chars(48);
        about.set_tooltip_text(Some(&now.why));
        self.foot.append(&about);
        for offer in now.offers.iter().take(3) {
            let (on, taken) = (self.clone(), offer.clone());
            self.press(offer, move || on.take(&taken));
        }
        let on = self.clone();
        self.press("Keep mine", move || on.keep());
    }

    fn press(&self, name: &str, act: impl Fn() + 'static) {
        let button = gtk::Button::builder().label(name).focus_on_click(false).build();
        button.add_css_class("offer");
        button.connect_clicked(move |_| act());
        self.foot.append(&button);
        self.offers.borrow_mut().push(button);
    }

    /// The writer takes an offer.
    fn take(self: &Rc<Self>, offer: &str) {
        let Some(now) = self.standing() else { return };
        let next = now.start + long(offer);
        if now.kind == Kind::Edited {
            // The editor's words, and marked as that.
            self.save();
            let rework = {
                let open = self.note.borrow();
                let start = now.start + long(&open.head);
                places(&open.doc).into_iter().find(|(at, b)| (*at..=at + long(&b.text)).contains(&start)).map(|(at, b)| {
                    let text = view::cut(&b.text, 0, start - at) + offer + &view::cut(&b.text, start - at + long(&now.was), usize::MAX);
                    Op::Rework { id: b.id, text, kind: Kind::Edited }
                })
            };
            self.answered(offer);
            if let Some(rework) = rework {
                self.change(&rework);
            }
        } else {
            self.sheet.swap(now.start, now.end, offer);
        }
        self.on_to(next);
    }

    /// The first suggestion is taken. The others about the same part are about it as it reads now.
    fn answered(&self, offer: &str) {
        let mut editing = self.editing.borrow_mut();
        let (part, taken) = editing.remove(0);
        let now = view::cut(&part, 0, taken.start) + offer + &view::cut(&part, taken.end, usize::MAX);
        let by = |place: usize| place + long(offer) + taken.start - taken.end;
        editing.retain(|(of, s)| *of != part || s.end <= taken.start || s.start >= taken.end);
        for (of, s) in editing.iter_mut().filter(|(of, _)| *of == part) {
            of.clone_from(&now);
            if s.start >= taken.end {
                (s.start, s.end) = (by(s.start), by(s.end));
            }
        }
    }

    /// The writer keeps the words as they are.
    fn keep(self: &Rc<Self>) {
        let Some(now) = self.standing() else { return };
        if now.kind == Kind::Edited {
            self.editing.borrow_mut().remove(0);
        } else {
            self.kept.borrow_mut().insert(now.was);
        }
        self.on_to(now.end);
    }

    /// What is offered, if the words it is about are still there. They may have been changed
    /// since the page was last checked.
    fn standing(self: &Rc<Self>) -> Option<Offer> {
        self.check();
        let now = self.offered.borrow().clone();
        now.filter(|o| view::cut(&self.sheet.text(), o.start, o.end) == o.was)
    }

    /// The next thing to answer, after `place`, in view.
    fn on_to(self: &Rc<Self>, place: usize) {
        self.next.set(From::After(place));
        // Only the part just changed is new, and one part takes no time.
        let parts = self.sheet.prose();
        if let Some((_, text)) = parts.iter().find(|(at, text)| (*at..=at + long(text)).contains(&place)) {
            let new = !self.checked.borrow().contains_key(text);
            if new {
                let found = self.checker.borrow_mut().check(text, &self.table.borrow());
                self.checked.borrow_mut().insert(text.clone(), found);
            }
        }
        self.check();
        let now = self.offered.borrow().as_ref().map(|o| o.start);
        if let Some(start) = now.filter(|at| !self.sheet.in_view(*at)) {
            self.sheet.show(start);
        }
    }

    /// The first of the editor's suggestions whose words still stand, where they stand now.
    fn suggested(&self) -> Option<Offer> {
        let text = self.sheet.text();
        let mut editing = self.editing.borrow_mut();
        while let Some((part, first)) = editing.first() {
            // The part as it was read, or as it reads after the suggestions before this one.
            let at = parts(&text).into_iter().find(|(_, now)| now == part).map(|(at, _)| at);
            if let Some(at) = at {
                return Some(Offer {
                    start: at + first.start, end: at + first.end, was: view::cut(part, first.start, first.end), why: first.why.clone(), offers: first.offers.clone(), kind: Kind::Edited,
                });
            }
            editing.remove(0);
        }
        None
    }

    /// Ask the editor to read the open document.
    pub fn read(self: &Rc<Self>) {
        let Some(name) = self.open.borrow().clone() else { return };
        let Some(service) = service() else { return self.say("Erle's service is not set up on this laptop") };
        if !self.save() {
            return;
        }
        let asked = self.note.borrow().doc.clone();
        if self.editor.has_css_class("on") {
            return; // it is reading already
        }
        named(&self.editor, "Reading");
        self.editor.add_css_class("on");
        let on = self.clone();
        glib::spawn_future_local(async move {
            let of = name.clone();
            let answer = gtk::gio::spawn_blocking(move || service.ask("/doc/edit", &serde_json::json!({"name": of}))).await;
            named(&on.editor, "Suggest");
            on.editor.remove_css_class("on");
            match answer {
                Ok(Ok(answer)) => {
                    if on.open.borrow().as_deref() != Some(name.as_str()) {
                        return;
                    }
                    let part = |id: BlockId| asked.blocks().iter().find(|b| b.id == id).map(|b| b.text.clone());
                    let all: Vec<(String, Suggestion)> = client::suggestions(&answer).into_iter().filter_map(|s| Some((part(s.block)?, s))).collect();
                    if all.is_empty() {
                        on.say("The editor has nothing to suggest");
                    }
                    on.editing.replace(all);
                    on.check();
                }
                Ok(Err(why)) => on.say(&why),
                Err(_) => on.say("The editor did not answer"),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erle_core::spine::apply;

    fn offer(start: usize, end: usize) -> Offer {
        Offer { start, end, was: String::new(), why: String::new(), offers: Vec::new(), kind: Kind::Hand }
    }

    #[test]
    fn what_is_offered_first_is_what_is_nearest_and_then_the_next() {
        let all = [offer(5, 9), offer(20, 24), offer(40, 44)];
        let at = |from, cursor| first(&all, from, cursor).map(|o| o.start);
        assert_eq!([0, 7, 12, 17, 22, 90].map(|c| at(From::Cursor, c)), [5, 5, 5, 20, 20, 40].map(Some));
        assert_eq!([0, 9, 24, 44].map(|p| at(From::After(p), 0)), [5, 20, 40, 5].map(Some));
        assert_eq!(first(&[], From::Cursor, 3).map(|o| o.start), None);
    }

    #[test]
    fn every_part_is_found_where_it_stands_in_the_note() {
        let note = "\n---\n\n## Blåbær\nunder\n\n- a\n- b\n\n```\ncode\n```\n\nlast";
        let doc = apply(&Spine::default(), &Op::Absorb { markdown: note.into() }).unwrap();
        for (at, block) in places(&doc) {
            assert_eq!(view::cut(note, at, at + long(&block.text)), block.text);
        }
        assert_eq!(parts(note).into_iter().map(|(_, t)| t).collect::<Vec<_>>(), ["under", "- a\n- b", "last"]);
    }
}
