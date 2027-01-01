//! Writing in the open document: it is on the page as it stands in the folder, what is typed is
//! written down on its own, and what is written elsewhere is brought in around the cursor.
use super::*;
use crate::offering::{around, long, sure, Edit, Page};
use crate::page::Mark;
use erle_core::answer;
use erle_core::{merge, words};
use erle_vault::Written;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How long after the last key: the words are checked, and the note is written down.
const CHECKED: u64 = 150;
const WRITTEN: u64 = 500;
/// What was found is shown when nobody has typed for so long. Until then nothing new comes up.
const RESTED: u64 = 1200;
/// How often what was found so far is shown while a long document is checked.
const SHOWN: Duration = Duration::from_millis(400);
/// How long to wait before asking for a model that was not there.
const ASK_AGAIN: Duration = Duration::from_secs(20);
/// How long until a note that could not be written is tried again.
const AGAIN: u64 = 5000;
/// The editor reads what was written once the writing has paused for so long, and not more often
/// than this.
const PAUSED: Duration = Duration::from_secs(4);
const EVERY: Duration = Duration::from_secs(20);
/// How long a program that is writing a note leaves it empty, at most.
const EMPTIED: Duration = Duration::from_millis(50);

/// What the writer is about to ask: the page as it read, the words selected in it, and where they
/// say what they want.
pub struct Asking {
    text: String,
    marks: Vec<(usize, usize)>,
    pub field: gtk::Entry,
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

/// The service does it, or this window where there is none. What stands then, and whether it was
/// put beside a part that had changed.
fn by(server: Option<&Service>, vault: &Vault, name: &str, path: &str, asked: &serde_json::Value, here: impl FnOnce(&Vault) -> Result<(Spine, bool), Trouble>) -> Result<(Spine, bool), String> {
    match server.and_then(|s| s.change(path, asked)) {
        Some(done) => done.and_then(|told| Ok((vault.open(name).map_err(why)?, told["beside"] == true))),
        None => here(vault).map_err(why),
    }
}

/// One change to a document that reads as `seen` in the window. What the part read is said with
/// it, so that nothing changed elsewhere since is written over.
fn change(server: Option<&Service>, vault: &Vault, name: &str, seen: &Spine, op: &Op) -> Result<(Spine, bool), String> {
    let was = match op {
        Op::Rework { id, .. } | Op::Cut { id } | Op::Move { id, .. } | Op::Promote { id, .. } => seen.blocks().iter().find(|b| b.id == *id).map(|b| b.text.as_str()),
        Op::Add { .. } | Op::Undo | Op::Redo | Op::Absorb { .. } | Op::Answer { .. } => None,
    };
    let mut asked = serde_json::json!({"name": name, "change": erle_vault::asked(op)});
    if let Some(was) = was {
        asked["was"] = was.into();
    }
    by(server, vault, name, "/doc/change", &asked, |v| match was {
        Some(was) => v.change_as_seen(name, op, was, &erle_vault::clock()),
        None => v.change(name, op, &erle_vault::clock()).map(|doc| (doc, false)),
    })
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
        let other = self.open.borrow().as_deref() != Some(name);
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
        if other {
            self.forget_cards();
            self.offering.borrow_mut().open(&parts(body));
        }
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
        self.looks(From::Cursor);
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
        self.shut();
        self.typing.set(true);
        self.hushed.set(false);
        self.rested.set(false);
        let on = self.clone();
        self.later(&self.resting, RESTED, move || {
            on.rested.set(true);
            if on.open.borrow().is_some() {
                on.looks(From::Cursor);
                on.footer();
            }
        });
        self.soon();
        self.save_in(WRITTEN);
        self.read_soon();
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
        self.shut();
        self.typing.set(false);
        self.rest();
        self.looks(From::Cursor);
        self.soon();
    }

    /// The writer is somewhere else, and what is there is offered first.
    pub fn looks(&self, from: From) {
        self.next.set(from);
        self.offering.borrow_mut().go();
    }

    /// Nobody waits for the writer to stop typing: something was asked for, or answered.
    pub fn rest(&self) {
        self.rested.set(true);
        if let Some(timer) = self.resting.take() {
            timer.remove();
        }
    }

    /// Put the line over the bar away, until the text changes.
    pub fn hush(self: &Rc<Self>) {
        self.hushed.set(true);
        self.footer();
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
        // Text that comes in above the cursor takes it along. The writer has not moved it.
        let still = self.said_at.get() == Some(self.sheet.cursor());
        let ends = self.join(&stands);
        if still {
            self.said_at.set(Some(self.sheet.cursor()));
        }
        self.note.borrow_mut().doc = doc;
        self.save();
        self.edited();
        self.soon();
        self.read_soon();
        ends
    }

    /// Ask for one change to the document, say why if it is refused, and show what stands. Gives
    /// back whether it was done.
    pub fn change(self: &Rc<Self>, op: &Op) -> bool {
        let Some(name) = self.open.borrow().clone() else { return false };
        if !self.save() {
            return false;
        }
        let done = self.vault.borrow().as_ref().map(|v| change(self.server().as_ref(), v, &name, &self.note.borrow().doc, op));
        self.done(&name, done)
    }

    /// Have the page read so, and mark what is new in it as words of this kind.
    fn rewrite(self: &Rc<Self>, page: &str, kind: Kind) -> bool {
        let Some(name) = self.open.borrow().clone() else { return false };
        if !self.save() {
            return false;
        }
        let (was, now) = {
            let open = self.note.borrow();
            (open.was.clone(), format!("{}{}{}", open.head, page.trim_end_matches('\n'), open.tail))
        };
        let asked = serde_json::json!({"name": name, "was": was, "now": now, "together": true, "edited": kind == Kind::Edited});
        let done = self.vault.borrow().as_ref().map(|v| {
            by(self.server().as_ref(), v, &name, "/doc/write", &asked, |v| v.write_together(kind, &name, &was, &now, &erle_vault::clock()).map(|doc| (doc, false)))
        });
        self.done(&name, done)
    }

    /// Show what stands after a change, or say why it was not done.
    fn done(self: &Rc<Self>, name: &str, done: Option<Result<(Spine, bool), String>>) -> bool {
        match done {
            Some(Ok((doc, beside))) => {
                self.seen.set(self.changed(name));
                self.join(&doc.markdown());
                self.note.borrow_mut().doc = doc;
                self.edited();
                self.check();
                self.read_soon();
                if beside {
                    self.say(&words::say("beside"));
                }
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

    /// The last block that starts before the cursor: what is said goes after it. While nobody has
    /// put the cursor anywhere, that is the last one there is.
    pub fn before(self: &Rc<Self>) -> Option<BlockId> {
        self.save();
        let open = self.note.borrow();
        let cursor = if self.sheet.unplaced() { usize::MAX } else { self.sheet.cursor() + long(&open.head) };
        places(&open.doc).into_iter().take_while(|(at, _)| *at <= cursor).last().map(|(_, b)| b.id)
    }

    /// The cursor to the end of a part, so that what is said next goes after it.
    pub fn go_after(&self, id: BlockId) -> bool {
        let long = self.note.borrow().doc.blocks().iter().find(|b| b.id == id).map(|b| long(&b.text));
        let Some((at, long)) = self.place(id).zip(long) else { return false };
        self.sheet.go(at + long);
        true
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
            let (mut again, mut carried) = (self.again.borrow_mut(), self.carried.borrow_mut());
            let there: HashSet<&str> = parts.iter().map(|(_, text)| text.as_str()).collect();
            // One part was changed: what was found in it stands until it has been checked again.
            let gone: Vec<&String> = checked.keys().filter(|text| !there.contains(text.as_str())).collect();
            let new: Vec<&&str> = there.iter().filter(|text| !checked.contains_key(**text)).collect();
            if let ([old], [new]) = (gone[..].as_ref(), new[..].as_ref()) {
                let (found, new) = (checking::carried(old, new, &checked[*old]), new.to_string());
                let read = self.answering.get() && (carried.contains(*old) || self.typed.borrow().contains(*old)) && !self.typist_away();
                if read { carried.insert(new.clone()) } else { again.insert(new.clone()) };
                checked.insert(new, found);
            }
            for all in [&mut again, &mut carried] {
                all.retain(|text| there.contains(text.as_str()));
            }
            checked.retain(|text, _| there.contains(text.as_str()));
            // From the cursor on, and then what is above it.
            let here = parts.iter().position(|(at, text)| at + long(text) >= cursor).unwrap_or(0);
            waiting.extend(parts[here..].iter().chain(&parts[..here]).map(|(_, text)| text).filter(|text| !checked.contains_key(*text) || again.contains(*text)).cloned());
            for (at, text) in &parts {
                let Some(found) = checked.get(text) else { continue };
                let offering = self.offering.borrow();
                let found: Vec<Offer> = found.iter().map(|f| Offer {
                    start: at + f.start, end: at + f.end, was: view::about(text, f), why: f.why.clone(), offers: once(&f.offers), kind: Kind::Hand, slip: Some(f.kind), sure: f.sure,
                    around: around(text, f.start, f.end), asked: false, to: None,
                })
                // The word being typed is not finished yet.
                .filter(|o| !offering.mine(o) && !(self.typing.get() && o.end == cursor) && self.sheet.read(o.start, o.end)
                    && !(self.sheet.opens_item(o.start) && o.offers.iter().any(|offer| offer.to_lowercase() == o.was.to_lowercase()))).collect();
                let spans: Vec<_> = found.iter().filter_map(|o| Some((o.start, o.end, o.slip?))).collect();
                self.sheet.found(*at, at + long(text), &spans);
                all.extend(found);
            }
        }
        self.fix_all.set_visible(!sure(&all).is_empty());
        self.findings.replace(all);
        self.footer();
        self.found_next();
        let more = !waiting.is_empty();
        self.unchecked.replace(waiting);
        self.dots();
        self.wordy();
        if !more {
            self.typist();
        } else if !self.at_it.replace(true) {
            self.check_on(Instant::now());
        }
    }

    /// Whether anything on the page is still being read.
    pub fn reading_on(&self) -> bool {
        self.typist.get() || self.at_it.get()
    }

    /// Whether the service's model was not there a moment ago.
    fn typist_away(&self) -> bool {
        self.no_typist.get().is_some_and(|at| at.elapsed() < ASK_AGAIN)
    }

    /// The dictionary answers at once, by how a word looks. The model in the service knows better
    /// which word was meant, so it is asked next, one part at a time.
    fn typist(self: &Rc<Self>) {
        if self.typist.get() {
            return;
        }
        if self.typist_away() {
            return self.all_read();
        }
        let next = {
            let (checked, mut typed) = (self.checked.borrow(), self.typed.borrow_mut());
            typed.retain(|text| checked.contains_key(text));
            let next = self.sheet.prose().into_iter().map(|(_, text)| text).find(|text| !text.trim().is_empty() && checked.contains_key(text) && !typed.contains(text));
            next
        };
        let Some((text, service)) = next.zip(service()) else { return self.all_read() };
        self.typist.set(true);
        let on = self.clone();
        glib::spawn_future_local(async move {
            let words = text.clone();
            let found = gtk::gio::spawn_blocking(move || service.check(&words)).await.ok().flatten();
            on.typist.set(false);
            let Some(found) = found else {
                on.no_typist.set(Some(Instant::now()));
                // What waited for it is the dictionary's now.
                on.again.borrow_mut().extend(on.carried.take());
                // It may still be on its way. Nobody has to type for it to be asked again.
                let later = on.clone();
                on.later(&on.asking_typist, ASK_AGAIN.as_millis() as u64 + 100, move || later.typist());
                return on.check();
            };
            // Gone from the page while it was read, or the names have changed: then it is not wanted.
            if let Some(was) = on.checked.borrow_mut().get_mut(&text) {
                *was = found;
                on.carried.borrow_mut().remove(&text);
                on.typed.borrow_mut().insert(text);
            }
            on.check();
        });
    }

    /// Check what waits, one part after the other. `shown` is when the page last showed what was
    /// found.
    fn check_on(self: &Rc<Self>, shown: Instant) {
        let on = self.clone();
        glib::spawn_future_local(async move {
            while shown.elapsed() < SHOWN {
                let Some(text) = on.unchecked.borrow_mut().pop_front() else { break };
                if on.checked.borrow().contains_key(&text) && !on.again.borrow().contains(&text) {
                    continue; // it was with the checker when this was asked
                }
                let names = on.table.borrow().clone();
                let found = on.checker.check(text.clone(), names.clone()).await;
                // The names have changed since: it is asked once more.
                if std::sync::Arc::ptr_eq(&names, &on.table.borrow()) {
                    on.again.borrow_mut().remove(&text);
                    on.checked.borrow_mut().insert(text, found.unwrap_or_default());
                }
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
            self.table.replace(Table::load(&sheet).into());
            self.checked.borrow_mut().clear();
            self.unchecked.borrow_mut().clear();
            self.again.borrow_mut().clear();
            self.carried.borrow_mut().clear();
            self.typed.borrow_mut().clear();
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
    /// a cross to leave them as they are. One at a time. Nothing found, and the line is not there.
    pub fn footer(self: &Rc<Self>) {
        let text = self.sheet.text();
        let mut now = self.offering.borrow_mut().settle(&Page::new(&text, &parts(&text)), &self.findings.borrow(), self.next.get(), self.sheet.cursor());
        let shown = now.as_ref().zip(self.offered.borrow().as_ref()).is_some_and(|(now, was)| now.same(was));
        if !self.rested.get() && !shown {
            // What is shown may go while somebody types. Nothing else comes in its place yet.
            self.offering.borrow_mut().go();
            now = None;
        }
        if self.hushed.get() {
            now = None;
        }
        let (card, changed) = self.card_about(&text, now.as_ref());
        let about = card.or_else(|| now.as_ref().map(|o| ((o.start, o.end), o.slip.map_or(Mark::Editor, Mark::Slip))));
        self.sheet.offered(about.map(|(words, _)| words), about.map_or(Mark::Editor, |(_, mark)| mark));
        let was = self.offered.replace(now.clone());
        self.sheet.goes(now.as_ref().and_then(|o| o.to));
        // The line is where the writer says what they want, until that is sent.
        if self.asking.borrow().is_some() || !changed && (was.is_none() && now.is_none() || was.zip(now.as_ref()).is_some_and(|(a, b)| a.same(b))) {
            return;
        }
        self.bare();
        if self.draw_card() {
            return;
        }
        let Some(now) = now else { return };
        self.foot.set_visible(true);
        let about = label(if now.why.is_empty() { &now.was } else { &now.why }, "meta");
        about.set_wrap(false);
        about.set_selectable(false);
        about.set_ellipsize(gtk::pango::EllipsizeMode::End);
        about.set_max_width_chars(48);
        about.set_tooltip_text(Some(&now.was));
        let mut buttons = Vec::new();
        if now.to.is_some() {
            let on = self.clone();
            buttons.push(self.press("Move it", move || on.take("")));
        }
        let lit = cards::lit(&now);
        for (at, offer) in now.offers.iter().take(cards::MOST).enumerate() {
            let (on, taken) = (self.clone(), offer.clone());
            buttons.push(self.answer(cards::lettered(if offer.is_empty() { "Remove" } else { offer }, if at == 0 { &lit } else { &[] }), move || on.take(&taken)));
        }
        if self.has_meanings(&now) {
            let on = self.clone();
            buttons.push(self.press("Meanings", move || on.show_meanings()));
        }
        let on = self.clone();
        buttons.push(self.press("Keep", move || on.keep()));
        self.lay(&about, &buttons);
    }

    /// The reason and the answers on one line, and the cross that closes it. Where there is no room
    /// for that the answers stand under the reason.
    fn lay(self: &Rc<Self>, about: &gtk::Label, buttons: &[gtk::Button]) {
        let close = gtk::Button::builder().icon_name("window-close-symbolic").tooltip_text("Close").build();
        close.update_property(&[gtk::accessible::Property::Label("Close")]);
        close.add_css_class("offer");
        close.set_focus_on_click(false);
        let on = self.clone();
        close.connect_clicked(move |_| on.hush());
        let wide = |one: &gtk::Widget| one.measure(gtk::Orientation::Horizontal, -1).1 + system::CLOSE;
        let needed = wide(about.upcast_ref()) + buttons.iter().map(|b| wide(b.upcast_ref())).sum::<i32>() + wide(close.upcast_ref()) + system::APART + system::JOINED;
        let room = self.stack.width() - 2 * system::CLOSE;
        if needed <= room {
            self.foot.remove_css_class("two");
            self.foot.append(about);
            buttons.iter().for_each(|button| self.foot.append(button));
            self.foot.append(&close);
            return;
        }
        self.foot.add_css_class("two");
        let top = gtk::Box::new(gtk::Orientation::Horizontal, system::CLOSE);
        about.set_hexpand(true);
        top.append(about);
        top.append(&close);
        let both = gtk::Box::new(gtk::Orientation::Vertical, 0);
        both.append(&top);
        cards::rows(&both, buttons, room - 2 * system::INSIDE);
        self.foot.append(&both);
        let tall = both.measure(gtk::Orientation::Vertical, -1).1;
        self.sheet.cover(system::COVERED - system::BUTTON + tall);
    }

    /// The window has another width: what stands over the bar is laid out for it.
    pub fn laid_again(self: &Rc<Self>) {
        if self.offered.take().is_some() {
            self.footer();
        }
    }

    fn press(&self, name: &str, act: impl Fn() + 'static) -> gtk::Button {
        self.answer(gtk::Button::with_label(name), act)
    }

    fn answer(&self, button: gtk::Button, act: impl Fn() + 'static) -> gtk::Button {
        button.set_focus_on_click(false);
        button.add_css_class("offer");
        button.connect_clicked(move |_| act());
        self.offers.borrow_mut().push(button.clone());
        button
    }

    /// The writer takes an offer.
    pub fn take(self: &Rc<Self>, offer: &str) {
        let Some(now) = self.standing() else { return };
        let next = now.start + long(offer);
        if now.asked {
            // Whole paragraphs, or a paragraph to another place: the page is written as it reads
            // with it.
            let was = self.sheet.text();
            let page = answer::taken(&was, now.start, now.end, now.to, offer);
            self.offering.borrow_mut().take(offer);
            if !self.rewrite(&page, if now.to.is_some() { Kind::Hand } else { Kind::Edited }) {
                return;
            }
            let before: HashSet<String> = parts(&was).into_iter().map(|(_, text)| text).collect();
            self.offering.borrow_mut().sent(parts(&page).iter().map(|(_, text)| text.as_str()).filter(|text| !before.contains(*text)));
        } else if now.kind == Kind::Edited {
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
            self.offering.borrow_mut().take(offer);
            if let Some(rework) = rework {
                self.change(&rework);
            }
        } else {
            self.offering.borrow_mut().take(offer);
            self.sheet.swap(now.start, now.end, offer);
            self.was_put_right(&now, offer);
        }
        self.on_to(next);
    }

    /// Everything that is sure is put right, as one change. What can be right is left to be asked.
    pub fn fix_all(self: &Rc<Self>) {
        if self.open.borrow().is_none() {
            return;
        }
        self.check();
        let text: Vec<char> = self.sheet.text().chars().collect();
        let stands = |o: &&Offer| text.get(o.start..o.end).is_some_and(|now| now.iter().copied().eq(o.was.chars()));
        let all: Vec<Offer> = sure(&self.findings.borrow()).into_iter().filter(stands).cloned().collect();
        if all.is_empty() {
            return self.say(if self.reading_on() {
                "Still reading. Try again in a moment"
            } else if self.findings.borrow().is_empty() {
                "Nothing to fix"
            } else {
                "What is left could be more than one thing. Take it one at a time"
            });
        }
        self.sheet.swap_all(&all.iter().map(|o| (o.start, o.end, o.offers[0].clone())).collect::<Vec<_>>());
        for one in all.iter().rev() {
            self.was_put_right(one, &one.offers[0]);
        }
        self.on_to(0);
    }

    /// The writer keeps the words as they are.
    pub fn keep(self: &Rc<Self>) {
        let Some(now) = self.standing() else { return };
        self.offering.borrow_mut().keep();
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
        self.after(place);
        self.go_on();
        self.in_view();
    }

    /// Look at the page again, where it was just changed at `place`.
    pub fn after(self: &Rc<Self>, place: usize) {
        self.next.set(From::After(place));
        self.rest();
        self.answering.set(true);
        self.check();
        self.answering.set(false);
    }

    /// Bring what is offered into view.
    fn in_view(&self) {
        let now = self.offered.borrow().as_ref().map(|o| o.start);
        if let Some(start) = now.filter(|at| !self.sheet.in_view(*at)) {
            self.sheet.show(start);
        }
    }

    /// Whether a model is chosen, here or on the server that is followed. Nothing one said is
    /// shown once it is not.
    pub fn who_reads(self: &Rc<Self>) {
        let Some(service) = service() else { return };
        let on = self.clone();
        glib::spawn_future_local(async move {
            let Ok(Ok(said)) = gtk::gio::spawn_blocking(move || service.ask("/editor", &serde_json::json!({}))).await else { return };
            on.has_ai(!said["editor"].is_null());
        });
    }

    /// Whether there is an AI to ask. What needs one is shown only then.
    pub fn has_ai(self: &Rc<Self>, now: bool) {
        if self.model.replace(Some(now)) == Some(now) {
            return;
        }
        self.editor.set_visible(now);
        if now {
            self.read_soon();
        } else {
            self.offering.borrow_mut().forget();
            if self.open.borrow().is_some() {
                self.footer();
            }
        }
    }

    /// What was written is read once the writing has paused, and not more than three times a
    /// minute.
    fn read_soon(self: &Rc<Self>) {
        if self.model.get() != Some(true) {
            return;
        }
        let since = self.read_at.get().map_or(EVERY, |at| at.elapsed());
        let on = self.clone();
        self.later(&self.pausing, PAUSED.max(EVERY.saturating_sub(since)).as_millis() as u64, move || {
            if on.open.borrow().is_some() && on.offering.borrow().unread(&parts(&on.sheet.text())) {
                on.read(false);
            }
        });
    }

    /// The writer asks the editor about the words that are selected, or with none, about the page.
    /// What they want is written on the line above the bar, or said.
    pub fn ask(self: &Rc<Self>) {
        if self.asking.borrow().is_some() {
            return self.unask();
        }
        if self.open.borrow().is_none() {
            return;
        }
        self.shut();
        self.foot.remove_css_class("two");
        let text = self.sheet.text();
        let marks: Vec<(usize, usize)> = self.sheet.selected().into_iter().collect();
        let field = gtk::Entry::builder().width_chars(44).has_frame(false).build();
        field.update_property(&[gtk::accessible::Property::Label("What would you like changed?")]);
        self.bare();
        self.offered.replace(None);
        self.foot.set_visible(true);
        self.foot.append(&field);
        let on = self.clone();
        self.foot.append(&self.press("Ask", move || on.send()));
        self.asking.replace(Some(Asking { text, marks, field: field.clone() }));
        let on = self.clone();
        field.connect_activate(move |_| on.send());
        let on = self.clone();
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key != gdk::Key::Escape {
                return glib::Propagation::Proceed;
            }
            on.unask();
            glib::Propagation::Stop
        });
        field.add_controller(keys);
        field.grab_focus();
    }

    /// Nothing is asked after all.
    pub fn unask(self: &Rc<Self>) {
        if self.asking.take().is_some() {
            self.bare();
            self.offered.replace(None);
            self.sheet.view.grab_focus();
            self.footer();
        }
    }

    /// What the writer wants is sent, and the answers are offered one at a time.
    pub fn send(self: &Rc<Self>) {
        if self.asking.borrow().is_some() && self.recording.borrow().is_some() {
            return self.speak(); // what is being said is part of it, and is sent when it is heard
        }
        let Some((text, marks, note)) = self.asking.borrow().as_ref().map(|a| (a.text.clone(), a.marks.clone(), a.field.text().trim().to_string())) else { return };
        if marks.is_empty() && note.is_empty() {
            return;
        }
        let (Some(name), Some(service)) = (self.open.borrow().clone(), service()) else { return self.say("Set Erle up in Settings first") };
        self.unask();
        self.sheet.unselect();
        named(&self.editor, "Reading");
        self.editor.add_css_class("on");
        let on = self.clone();
        glib::spawn_future_local(async move {
            let marks: Vec<_> = marks.iter().map(|(start, end)| serde_json::json!({"start": start, "end": end})).collect();
            let asked = serde_json::json!({"text": text, "marks": marks, "note": note});
            let answer = gtk::gio::spawn_blocking(move || service.ask("/ask", &asked)).await;
            if !on.asked.get() {
                named(&on.editor, "Suggest");
                on.editor.remove_css_class("on");
            }
            if on.open.borrow().as_deref() != Some(name.as_str()) {
                return;
            }
            match answer {
                Ok(Ok(answer)) => {
                    let all: Vec<Edit> = client::answers(&answer).into_iter().filter_map(|(found, to)| Edit::answer(&text, found, to)).collect();
                    let none = all.is_empty();
                    on.offering.borrow_mut().suggested(all, !none);
                    on.rest();
                    on.hushed.set(false);
                    on.check();
                    if none { on.say("No suggestions") } else { on.in_view() }
                }
                Ok(Err(why)) => on.say(&why),
                Err(_) => on.say("The editor didn't answer"),
            }
        });
    }

    /// Have the editor read the open document. By itself it says nothing when it has nothing to
    /// say, and nothing when it cannot be reached.
    pub fn read(self: &Rc<Self>, asked: bool) {
        let Some(name) = self.open.borrow().clone() else { return };
        let service = if asked { service() } else { self.server() };
        let Some(service) = service else {
            if asked {
                self.say("Set Erle up in Settings first");
            }
            return;
        };
        if !self.save() {
            return;
        }
        if asked {
            named(&self.editor, "Reading");
            self.editor.add_css_class("on");
            self.asked.set(true);
        }
        if self.reading.replace(true) {
            return; // what it is reading already is what was asked for
        }
        self.read_at.set(Some(Instant::now()));
        let then = self.note.borrow().doc.clone();
        self.offering.borrow_mut().sent(parts(&self.sheet.text()).iter().map(|(_, text)| text.as_str()));
        let on = self.clone();
        glib::spawn_future_local(async move {
            let of = name.clone();
            let answer = gtk::gio::spawn_blocking(move || service.ask("/doc/edit", &serde_json::json!({"name": of}))).await;
            on.reading.set(false);
            let asked = on.asked.replace(false);
            named(&on.editor, "Suggest");
            on.editor.remove_css_class("on");
            if on.open.borrow().as_deref() != Some(name.as_str()) {
                // Another document is open by now. It may have been asked for that one.
                return if asked { on.read(true) } else { on.read_soon() };
            }
            match answer {
                Ok(Ok(answer)) if asked || on.model.get() == Some(true) => {
                    let part = |id: BlockId| then.blocks().iter().find(|b| b.id == id).map(|b| b.text.clone());
                    let all = client::suggestions(&answer).into_iter().filter_map(|s| Some(Edit::of(part(s.block)?, s))).collect();
                    on.offering.borrow_mut().suggested(all, asked);
                    if asked {
                        on.rest();
                        on.hushed.set(false);
                    }
                    on.check();
                    if asked && !on.offering.borrow().any() {
                        on.say("No suggestions");
                    } else if asked {
                        on.in_view();
                    }
                }
                Ok(Err(why)) if asked => on.say(&why),
                Err(_) if asked => on.say("The editor didn't answer"),
                _ => {}
            }
            on.read_soon();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erle_core::spine::apply;

    #[test]
    fn every_part_is_found_where_it_stands_in_the_note() {
        let note = "\n---\n\n## Blåbær\nunder\n\n- a\n- b\n\n```\ncode\n```\n\nlast";
        let doc = apply(&Spine::default(), &Op::Absorb { markdown: note.into() }).unwrap();
        for (at, block) in places(&doc) {
            assert_eq!(view::cut(note, at, at + long(&block.text)), block.text);
        }
        assert_eq!(parts(note).into_iter().map(|(_, t)| t).collect::<Vec<_>>(), ["under", "- a\n- b", "last"]);
    }

    /// A note as this window read it, and as somebody else has written in it since, with the part
    /// a change is about.
    fn since(before: &str, after: &str) -> (tempfile::TempDir, Vault, Spine, BlockId) {
        let disk = tempfile::tempdir().unwrap();
        let vault = Vault { root: disk.path().to_path_buf() };
        vault.create("Doc", None, "then").unwrap();
        let first = vault.change("Doc", &Op::Add { after: None, level: 0, text: before.into(), kind: Kind::Hand }, "then").unwrap();
        let id = first.blocks()[0].id;
        vault.change("Doc", &Op::Rework { id, text: after.into(), kind: Kind::Hand }, "then").unwrap();
        (disk, vault, first, id)
    }

    #[test]
    fn a_change_to_a_part_somebody_else_changed_writes_over_nothing() {
        let (_disk, vault, seen, id) = since("Its big.", "From the phone.");
        let (doc, beside) = change(None, &vault, "Doc", &seen, &Op::Rework { id, text: "It's big.".into(), kind: Kind::Edited }).unwrap();
        assert_eq!((doc.markdown().trim(), beside), ("From the phone.\n\nIt's big.", true));
        assert_eq!(change(None, &vault, "Doc", &seen, &Op::Cut { id }).map(|_| ()), Err(words::say("changed")));
        assert!(vault.open("Doc").unwrap().markdown().contains("From the phone."));
        // What is about no part has nothing to say of one.
        assert!(change(None, &vault, "Doc", &seen, &Op::Undo).is_ok_and(|(doc, beside)| doc.blocks().len() == 1 && !beside));
    }

    #[test]
    fn the_service_is_told_what_the_part_read_here() {
        let (_disk, vault, seen, id) = since("Its big.", "From the phone.");
        let (service, asked) = client::tests::fake(200, r#"{"name":"Doc","blocks":[],"beside":true}"#);
        let (_, beside) = change(Some(&service), &vault, "Doc", &seen, &Op::Cut { id }).unwrap();
        assert!(asked.join().unwrap().contains(r#""was":"Its big.""#), "the service is not told");
        assert!(beside);
    }
}
