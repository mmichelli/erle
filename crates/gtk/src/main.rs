//! Erle on a Linux laptop. A native window over the folder: the documents in it, each as it
//! stands, and whose words it is. It reads and changes the notes through the same rules the
//! service uses, so it works whether or not the service is running.
//!
//! It says little. A document is shown as a document. The one line under it says how long it is
//! and whether any of it came from the editor.
#![cfg_attr(windows, windows_subsystem = "windows")]
mod cards;
mod checking;
mod client;
mod drawing;
mod engine;
mod files;
mod keys;
mod marks;
mod offering;
mod page;
mod recording;
mod seek;
mod setup;
mod system;
mod tree;
mod view;
mod writing;

use adw::prelude::*;
use client::Service;
use erle_core::check::{Found, Kind as Slip};
use erle_core::names::Table;
use erle_core::spine::{Block, BlockId, Kind, Op, Spine};
use gtk::{gdk, glib};
use std::collections::{BTreeMap, HashMap, HashSet};
use erle_vault::{Trouble, Vault};
use keys::{Act, Habit, Heard, Writing};
use page::Page;
use std::cell::{Cell, RefCell};
use recording::Recording;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::SystemTime;
use offering::{From, Offer, Offering};
use writing::Open;

struct Ui {
    window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    list: gtk::ListBox,
    scroll: gtk::ScrolledWindow,
    /// What is shown: `writing`, the page a document is written on, or `page`, everything else.
    stack: gtk::Stack,
    sheet: Rc<Page>,
    page: gtk::Box,
    /// The name of what is shown, in the title bar.
    head: gtk::Label,
    foot: gtk::Box,
    /// What stands in the foot's place when there is more to show, and what it is about.
    card: gtk::Box,
    cards: cards::Cards,
    tools: gtk::Box,
    vault: RefCell<Option<Vault>>,
    open: RefCell<Option<String>>,
    /// The open document as it was last seen in the folder.
    note: RefCell<Open>,
    saving: Rc<Cell<Option<glib::SourceId>>>,
    checking: Rc<Cell<Option<glib::SourceId>>>,
    /// The note could not be written the last time. It is tried again, and said once.
    failing: Cell<bool>,
    /// Whether the last thing the writer did was to type.
    typing: Cell<bool>,
    /// The writer has stopped typing for a while: what was found may be shown. And the wait for it.
    rested: Cell<bool>,
    resting: Rc<Cell<Option<glib::SourceId>>>,
    /// The writer closed the line over the bar. It stays closed until the text changes.
    hushed: Cell<bool>,
    /// What is still to be written down when something else is shown.
    leaving: RefCell<Option<Box<dyn Fn()>>>,
    /// The dictionary and the rules, which work off to the side.
    checker: checking::Checking,
    /// What was found in each part, by how it reads, and the names it was checked against.
    checked: RefCell<HashMap<String, Vec<Found>>>,
    /// The parts in `checked` that changed since, with what was found before. They are checked
    /// again: those in `again` by the dictionary first, `carried` by the service's model at once, for it
    /// had read them and the dictionary would take back for a moment what it alone knows.
    again: RefCell<HashSet<String>>,
    carried: RefCell<HashSet<String>>,
    /// The writer just answered an offer.
    answering: Cell<bool>,
    /// The parts not checked yet, in the order they are taken, and whether that is going on.
    unchecked: RefCell<std::collections::VecDeque<String>>,
    /// Which of them the service's model has read as well, whether it is reading, and when it was
    /// last not there.
    typed: RefCell<HashSet<String>>,
    typist: Cell<bool>,
    no_typist: Cell<Option<std::time::Instant>>,
    asking_typist: Rc<Cell<Option<glib::SourceId>>>,
    at_it: Cell<bool>,
    table: RefCell<std::sync::Arc<Table>>,
    named_at: RefCell<Option<(PathBuf, Option<SystemTime>)>>,
    /// Everything found on the page, the one offered on now, and which one is next.
    findings: RefCell<Vec<Offer>>,
    offering: RefCell<Offering>,
    offered: RefCell<Option<Offer>>,
    next: Cell<From>,
    /// Whether a model is chosen; whether it is reading, and was asked to; when it last began, and
    /// the wait for a pause in the writing.
    model: Cell<Option<bool>>,
    reading: Cell<bool>,
    asked: Cell<bool>,
    /// What the writer is about to ask, while they write or say it.
    asking: RefCell<Option<writing::Asking>>,
    read_at: Cell<Option<std::time::Instant>>,
    pausing: Rc<Cell<Option<glib::SourceId>>>,
    /// The recorder, while the microphone is open, and the file it writes.
    recording: RefCell<Option<(Recording, tempfile::TempPath)>>,
    /// What was said into a document and nobody has answered for yet, and whether it is being sent.
    said: RefCell<Vec<client::Said>>,
    /// Where the cursor was when the last of it was said. It goes along with the words only if
    /// it is still there.
    said_at: Cell<Option<usize>>,
    /// What has been answered for: the document, what it was said after, and which part it became.
    landed: RefCell<Vec<(String, Option<u32>, u32)>>,
    saying: Cell<bool>,
    speak: gtk::Button,
    split: adw::OverlaySplitView,
    seek: seek::Seek,
    /// What the list on the left shows, row by row, the documents it is made from, the folders
    /// in it that are open, and the one a new document goes in.
    items: RefCell<Vec<tree::Item>>,
    documents: RefCell<Vec<String>>,
    /// When each last changed, as the list was last laid out, and how many of a folder it shows.
    changed_at: RefCell<BTreeMap<String, u64>>,
    most: RefCell<HashMap<String, usize>>,
    unfolded: RefCell<HashSet<String>>,
    /// The documents that were open, the last one last.
    been: RefCell<Vec<String>>,
    here: RefCell<String>,
    /// The headings of the open document: place, level and words.
    outlined: RefCell<Vec<(usize, u8, String)>>,
    /// The button in the title bar that opens the actions.
    bar: gtk::Button,
    habit: Cell<Habit>,
    /// The presses of a binding not yet finished: the `d` of `dd`.
    so_far: RefCell<Vec<String>>,
    /// What "Accept" and "Keep what I wrote" would press now.
    offers: RefCell<Vec<gtk::Button>>,
    /// The notes that say how Erle behaves, under the documents, and which is which row.
    /// The bar at the bottom: what has words on it, with the keys that do the same.
    shown_keys: Vec<(gtk::Label, Act)>,
    /// The buttons that show no keys. They are said when one is pointed at.
    tips: Vec<(gtk::Button, &'static str, Act)>,
    /// The running service still has settings from before a change: a restart did not work.
    stale: Cell<bool>,
    /// The server this computer followed until just now, and its key.
    followed: RefCell<Option<(String, String)>>,
    notes: RefCell<Vec<String>>,
    order: gtk::Button,
    editor: gtk::Button,
    others: gtk::Button,
    fix_all: gtk::Button,
    /// When the open note was last changed on disk, as last shown.
    seen: Cell<Option<SystemTime>>,
}

/// What a name that is typed makes.
#[derive(Clone, PartialEq)]
enum Naming {
    Document,
    /// A document that starts with this template's headings.
    From(String),
    /// A template.
    Kind,
}

/// One row of the actions bar: something Erle does, or a new document of one kind.
#[derive(Clone)]
enum Pick {
    Act(Act),
    From(String),
    /// One of the notes that say how Erle behaves.
    Note(String),
}

/// Where settings are kept: `~/.config`, or on Windows the folder Windows gives programs for theirs.
fn config() -> PathBuf {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let given = set("XDG_CONFIG_HOME").or_else(|| set("APPDATA").filter(|_| cfg!(windows)));
    given.unwrap_or_else(|| set("HOME").unwrap_or_default().join(".config"))
}

/// The service on this laptop, from its own settings file, read each time so a change is seen.
fn service() -> Option<Service> {
    client::service(&std::fs::read_to_string(config().join("erle").join("env")).ok()?)
}

fn label(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::builder().label(text).xalign(0.0).wrap(true).selectable(!["title", "meta", "welcome"].contains(&class)).build();
    label.add_css_class(class);
    label
}

/// Call a button in the bar something else. Its keys stay what they are.
fn named(button: &gtk::Button, name: &str) {
    if let Some(label) = button.child().and_then(|c| c.first_child()).and_then(|c| c.downcast::<gtk::Label>().ok()) {
        label.set_label(name);
    }
}

fn why(trouble: Trouble) -> String {
    erle_core::words::say(trouble.code())
}

impl Ui {
    fn say(self: &Rc<Self>, text: &str) {
        let toast = adw::Toast::new(text);
        // What is put right in Settings is one press from there.
        if text.contains("Settings") || ["no editor", "no sign-in"].iter().any(|code| text == erle_core::words::say(code)) {
            toast.set_button_label(Some("Open Settings"));
            let on = Rc::downgrade(self);
            toast.connect_button_clicked(move |_| if let Some(on) = on.upgrade() { on.run(Act::Setup) });
        }
        self.toasts.add_toast(toast);
    }

    /// The round button in the bar shows whether the microphone is open.
    fn listens(&self, live: bool) {
        self.speak.set_icon_name(if live { "media-playback-stop-symbolic" } else { "audio-input-microphone-symbolic" });
        if live { self.speak.add_css_class("live") } else { self.speak.remove_css_class("live") }
        self.speak_keys();
    }

    /// It has no words on it, so its name and its keys are said when it is pointed at, and to a
    /// screen reader.
    fn speak_keys(&self) {
        let name = if self.speak.has_css_class("live") { "Stop" } else { "Speak" };
        let keys = Act::Speak.shown(self.habit.get());
        self.speak.set_tooltip_text(Some(&format!("{name} ({keys})")));
        self.speak.update_property(&[gtk::accessible::Property::Label(name)]);
    }

    /// What has the focus is about to go. Left alone the focus lands on a row in the list, which
    /// opens that document.
    fn let_go(&self) {
        gtk::prelude::GtkWindowExt::set_focus(&self.window, gtk::Widget::NONE);
    }

    fn clear(&self) {
        self.let_go();
        while let Some(child) = self.page.first_child() {
            self.page.remove(&child);
        }
    }

    /// Nothing is open.
    fn empty(&self) {
        self.open.replace(None);
        self.note.replace(Open::default());
        for timer in [&self.saving, &self.checking, &self.resting, &self.asking_typist, &self.pausing] {
            if let Some(timer) = timer.take() {
                timer.remove();
            }
        }
        self.typing.set(false);
        self.rested.set(true);
        self.hushed.set(false);
        self.findings.borrow_mut().clear();
        self.fix_all.set_visible(false);
        self.offered.replace(None);
        self.asking.replace(None);
        self.head.set_label("");
        self.tools.set_sensitive(false);
        self.outlined.borrow_mut().clear();
        self.head_rows();
        self.shut();
        self.bare();
    }

    /// Nothing over the bar: no line, and no card.
    fn bare(&self) {
        self.offers.borrow_mut().clear();
        for over in [&self.foot, &self.card] {
            // Left alone the focus would go to the list, which opens what it is on.
            if over.focus_child().is_some() {
                self.sheet.view.grab_focus();
            }
            while let Some(child) = over.first_child() {
                over.remove(&child);
            }
            over.set_visible(false);
        }
        self.sheet.cover(system::COVERED);
    }

    /// The service, if it keeps the same folder as this window and is running. Then it is the
    /// one that writes.
    fn server(&self) -> Option<Service> {
        let env = std::fs::read_to_string(config().join("erle").join("env")).ok()?;
        let root = self.vault.borrow().as_ref().map(|v| v.root.clone())?;
        let theirs = PathBuf::from(client::setting(&env, "ERLE_FOLDER")?);
        let service = (theirs.canonicalize().ok()? == root.canonicalize().ok()?).then(|| client::service(&env)).flatten()?;
        // If it is not answering, work goes on in the folder, and it finds the changes there
        // when it is back.
        service.up().then_some(service)
    }

    /// Open the microphone, or close it and have what was said added to the document.
    fn speak(self: &Rc<Self>) {
        let Some(name) = self.open.borrow().clone() else { return };
        let running = self.recording.borrow_mut().take();
        let Some((mut recording, wav)) = running else {
            let Some(service) = service() else { return self.say("Set Erle up in Settings first") };
            drop(service);
            let Ok(file) = tempfile::Builder::new().prefix("erle-said-").suffix(".wav").tempfile() else { return self.say("That didn't record. Try again") };
            let wav = file.into_temp_path();
            match Recording::start(&wav) {
                Ok(recording) => {
                    self.recording.replace(Some((recording, wav)));
                    self.listens(true);
                    // One that ends by itself is not shown as listening. What it heard is kept.
                    let on = Rc::downgrade(self);
                    glib::timeout_add_seconds_local(1, move || {
                        let Some(on) = on.upgrade() else { return glib::ControlFlow::Break };
                        let over = on.recording.borrow_mut().as_mut().map(|(recording, _)| recording.over());
                        if over == Some(true) {
                            on.speak();
                        }
                        if over == Some(false) { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
                    });
                }
                Err(why) => self.say(&why),
            }
            return;
        };
        self.listens(false);
        recording.stop();
        let on = self.clone();
        if self.asking.borrow().is_some() {
            let Some(service) = service() else { return };
            // It is about the page, and not in it.
            glib::spawn_future_local(async move {
                let said = gtk::gio::spawn_blocking(move || recording.finish(&wav).and_then(|()| service.words(&wav))).await;
                let field = on.asking.borrow().as_ref().map(|a| a.field.clone());
                match (said, field) {
                    (Ok(Ok(said)), Some(field)) if !said.is_empty() => {
                        field.set_text(format!("{} {said}", field.text()).trim());
                        on.send();
                    }
                    (Ok(Err(why)), _) => on.say(&why),
                    (_, None) => {}
                    _ => on.say("Didn't catch that. Try again"),
                }
            });
            return;
        }
        let after = self.before();
        self.said_at.set(Some(self.sheet.cursor()));
        let landed = self.landed.borrow().len();
        glib::spawn_future_local(async move {
            // The file is deleted here. What was said is held in memory until it is answered for.
            let said = gtk::gio::spawn_blocking(move || recording.finish(&wav).and_then(|()| client::Said::new(&name, after, &wav))).await;
            match said {
                Ok(Ok(mut said)) => {
                    said.after = client::follows(&on.landed.borrow()[landed..], &said.name, said.after);
                    on.said.borrow_mut().push(said);
                }
                Ok(Err(why)) => return on.say(&why),
                Err(_) => return on.say("Didn't catch that. Try again"),
            }
            on.send_said().await;
        });
    }

    /// Send what was said, the oldest first, again and again until the service answers.
    async fn send_said(self: Rc<Self>) {
        const LATER: &str = "Recording saved. Erle will write it up as soon as it can";
        if self.saying.replace(true) {
            return;
        }
        let mut told = false;
        loop {
            let Some(said) = self.said.borrow().first().cloned() else { break };
            let (name, after) = (said.name.clone(), said.after);
            let answer = gtk::gio::spawn_blocking(move || service()?.say(&said)).await.ok().flatten();
            let Some(answer) = answer else {
                if !told {
                    self.say(LATER);
                }
                told = true;
                glib::timeout_future_seconds(5).await;
                continue;
            };
            told = false;
            let new = client::answered(&mut self.said.borrow_mut(), &answer);
            if let Some(new) = new {
                self.landed.borrow_mut().push((name.clone(), after, new));
            }
            match answer {
                Ok(said) if said["later"] == true => self.say(LATER),
                Ok(_) => {}
                Err(why) => self.say(&why),
            }
            if self.open.borrow().as_deref() == Some(name.as_str()) {
                // The words may have been shown already, by the clock.
                let before = self.before();
                let stayed = self.said_at.get() == Some(self.sheet.cursor()) && !self.sheet.composing() && (before == after || before == new);
                let ends = self.follow();
                if stayed && new.is_some_and(|id| self.go_after(id)) {
                    self.said_at.set(Some(self.sheet.cursor()));
                } else if let Some(ends) = ends {
                    self.sheet.show(ends);
                }
            }
        }
        self.saying.set(false);
    }

    /// One of the notes that say how Erle behaves, to be written as plain text. It is kept when
    /// something else is shown; what stood there before can be put back.
    fn setting(self: &Rc<Self>, note: &str) {
        if !self.leave() {
            return;
        }
        self.stack.set_visible_child_name("page");
        self.clear();
        self.empty();
        self.offering.borrow_mut().open(&[]);
        let (name, about) = view::setting(note);
        self.page.append(&label(&name, "title"));
        let about = label(about, "meta");
        about.set_margin_bottom(system::APART);
        self.page.append(&about);
        let text = self.vault.borrow().as_ref().and_then(|v| v.adjustment(note).ok()).unwrap_or_default();
        let field = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).vexpand(true).build();
        field.add_css_class("note");
        field.buffer().set_text(&text);
        let (on, of, kept, was) = (self.clone(), note.to_string(), field.buffer(), text);
        self.leaving.replace(Some(Box::new(move || {
            let text = kept.text(&kept.start_iter(), &kept.end_iter(), true).trim_end().to_string() + "\n";
            if text.trim() == was.trim() {
                return;
            }
            if let Err(trouble) = on.adjust(&of, &text) {
                on.say(&trouble);
            }
        })));
        self.page.append(&field);
        field.grab_focus();

        self.foot.set_visible(true);
        let back = gtk::Button::builder().label("Go back a version").tooltip_text("Undo your last saved change").build();
        back.add_css_class("offer");
        let (on, note) = (self.clone(), note.to_string());
        back.connect_clicked(move |_| {
            // What is on the page is not kept: what stood there before is what is wanted.
            on.leaving.take();
            let done = match on.server().and_then(|s| s.change("/note/back", &serde_json::json!({"name": note}))) {
                Some(done) => Some(done.map(|_| ()).map_err(|_| Trouble::NotThere)),
                None => on.vault.borrow().as_ref().map(|v| v.take_back(&note, &erle_vault::clock())),
            };
            match done {
                Some(Ok(())) => {
                    on.list();
                    on.setting(&note);
                }
                _ => on.say("There's no earlier version"),
            }
        });
        self.foot.append(&back);
    }

    /// Write one of the notes that say how Erle behaves: the service does, where it keeps the
    /// folder and is there.
    fn adjust(&self, note: &str, text: &str) -> Result<(), String> {
        if let Some(asked) = self.server().and_then(|s| s.change("/note/change", &serde_json::json!({"name": note, "text": text, "who": "by hand"}))) {
            return asked.map(drop);
        }
        let vault = self.vault.borrow();
        let vault = vault.as_ref().ok_or("Choose your notes folder first")?;
        vault.adjust_by(note, text, &erle_vault::clock(), "by hand").map_err(why)
    }

    /// The name was typed: make what it is for, and open it.
    fn named(self: &Rc<Self>, name: &str, naming: &Naming) {
        let when = erle_vault::clock();
        let template = if let Naming::From(kind) = naming { Some(kind.clone()) } else { None };
        // The service makes it, if it keeps this folder and is there.
        let asked = self.server().filter(|_| *naming != Naming::Kind).and_then(|s| s.change("/doc/new", &serde_json::json!({"name": name, "template": template})));
        if let Some(Err(trouble)) = &asked {
            return self.say(trouble);
        }
        let made = match naming {
            _ if asked.is_some() => Some(Ok(())),
            Naming::Kind => match self.adjust(&format!("Templates/Writing/{name}"), "# \n") {
                Ok(()) => Some(Ok(())),
                Err(trouble) => return self.say(&trouble),
            },
            Naming::From(kind) => self.vault.borrow().as_ref().map(|v| v.create(name, Some(kind), &when).map(|_| ())),
            Naming::Document => self.vault.borrow().as_ref().map(|v| v.create(name, None, &when).map(|_| ())),
        };
        match made {
            Some(Ok(())) => {
                self.list();
                if *naming == Naming::Kind {
                    self.list.unselect_all();
                    self.setting(&format!("Templates/Writing/{name}"));
                } else {
                    self.pick(name);
                    self.run(Act::Rewrite);
                }
            }
            Some(Err(trouble)) => self.say(&why(trouble)),
            None => self.say("Choose your notes folder first"),
        }
    }

    /// When the note of that name was last changed on disk.
    fn changed(&self, name: &str) -> Option<SystemTime> {
        let root = self.vault.borrow().as_ref().map(|v| v.root.clone())?;
        std::fs::metadata(root.join(format!("{name}.md"))).and_then(|m| m.modified()).ok()
    }

    fn keys(&self, habit: Habit) {
        self.habit.set(habit);
        self.sheet.view.set_editable(habit != Habit::Vim);
        self.so_far.borrow_mut().clear();
        let kept = config().join("erle").join("keys");
        let _ = std::fs::create_dir_all(kept.parent().expect("it is in a folder")).and_then(|()| std::fs::write(kept, habit.name()));
        for (keys, act) in &self.shown_keys {
            keys.set_label(&act.shown(habit));
        }
        self.speak_keys();
        for (button, name, act) in &self.tips {
            let keys = act.shown(habit);
            button.set_tooltip_text(Some(&format!("{name} ({keys})")));
        }
    }

    /// Do one thing, whether it was asked for by a key, in the actions bar or with a button.
    fn run(self: &Rc<Self>, act: Act) {
        // Whatever else is opened or done, the card makes room for it.
        if !matches!(act, Act::Accept | Act::Dismiss | Act::Others | Act::Who | Act::Learnt) {
            self.close_card();
        }
        match act {
            // Its keys can still be pressed.
            act if act.asks_ai() && self.model.get() == Some(false) => self.say(&erle_core::words::say("no editor")),
            Act::Actions => self.actions(),
            Act::Speak => self.speak(),
            Act::Editor => self.read(true),
            Act::Ask => self.ask(),
            Act::Order => {
                // The same page, each line cut where the column ends. The caret stays where it
                // was, and everything that can be typed or done on the page can be done here.
                let lines = !self.order.has_css_class("on");
                if lines { self.order.add_css_class("on") } else { self.order.remove_css_class("on") }
                // It is asked for in the actions. The bar shows it for as long as it is on, to be ended.
                self.order.set_visible(lines);
                self.sheet.view.set_wrap_mode(if lines { gtk::WrapMode::None } else { gtk::WrapMode::WordChar });
                self.sheet.view.grab_focus();
            }
            Act::Next | Act::Previous => {
                let by = if act == Act::Next { 1 } else { -1 };
                self.sheet.line(by);
            }
            Act::NextDocument => self.document(1),
            Act::PreviousDocument => self.document(-1),
            Act::MoveUp | Act::MoveDown => self.alter(|doc, id| view::step(doc, id, act == Act::MoveUp)),
            Act::Heading => self.alter(|doc, id| {
                let level = doc.blocks().iter().find(|b| b.id == id)?.level;
                Some(Op::Promote { id, level: view::next_level(level) })
            }),
            Act::Rewrite | Act::Write => {
                if self.open.borrow().is_none() {
                    return;
                }
                self.sheet.view.set_editable(true);
                self.sheet.view.grab_focus();
                if act == Act::Write {
                    self.sheet.after();
                }
            }
            Act::Cut => self.alter(|_, id| Some(Op::Cut { id })),
            Act::Undo | Act::Redo => {
                if act == Act::Undo { self.sheet.undo() } else { self.sheet.redo() }
            }
            Act::Others => self.ask_others(),
            Act::Who => if self.open.borrow().is_some() { self.who_did(self.sheet.cursor()) },
            Act::Learnt => self.show_learnt(),
            Act::FixAll => self.fix_all(),
            Act::Dismiss if self.only_shows() => self.close_card(),
            Act::Accept | Act::Dismiss => {
                if self.hushed.replace(false) {
                    // The line was closed. It is shown again before anything is answered.
                    return self.check();
                }
                let offers = self.offers.borrow().clone();
                let button = if act == Act::Accept { offers.first().filter(|_| offers.len() > 1) } else { offers.last() };
                match button {
                    Some(button) => button.emit_clicked(),
                    None => self.say("There's no suggestion here"),
                }
            }
            Act::Files | Act::NewDocument => self.files(Naming::Document),
            Act::NewKind => self.files(Naming::Kind),
            Act::Seek => self.seek(),
            Act::SeekNext => self.seek_by(1),
            Act::SeekPrevious => self.seek_by(-1),
            Act::Side => self.split.set_show_sidebar(!self.split.shows_sidebar()),
            Act::Whose => {
                self.save();
                let doc = self.open.borrow().as_ref().map(|_| self.note.borrow().doc.clone());
                if let Some(doc) = doc {
                    let [(_, said), (_, repaired), (_, edited), (_, hand)] = doc.whose();
                    self.say(&format!("You said {} words, typed {hand} and took {edited} from the editor", said + repaired));
                }
            }
            Act::Setup => {
                self.list.unselect_all();
                self.setup();
            }
            Act::Folder => self.choose(),
            Act::KeysVsCode => self.keys(Habit::VsCode),
            Act::KeysVim => self.keys(Habit::Vim),
            Act::KeysEmacs => self.keys(Habit::Emacs),
        }
    }

    /// The actions bar, open: type a few words of what you want, Enter does the first.
    fn actions(self: &Rc<Self>) {
        let palette = files::Palette::new("What do you want to do?", "actions");
        let ai = self.model.get() == Some(true);
        let shown: Rc<RefCell<Vec<Pick>>> = Rc::default();
        let habit = self.habit.get();
        let kinds = self.vault.borrow().as_ref().map(Vault::templates).unwrap_or_default();
        let notes = self.notes.borrow().clone();
        let fill = {
            let (found, shown) = (palette.list.clone(), shown.clone());
            move |typed: &str| {
                while let Some(row) = found.row_at_index(0) {
                    found.remove(&row);
                }
                shown.borrow_mut().clear();
                let add = |name: &str, keys: &str, pick: Pick| {
                    let row = gtk::Box::new(gtk::Orientation::Horizontal, system::APART);
                    row.append(&gtk::Label::builder().label(name).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build());
                    let keys = gtk::Label::new(Some(keys));
                    keys.add_css_class("keys");
                    row.append(&keys);
                    found.append(&row);
                    shown.borrow_mut().push(pick);
                };
                for action in keys::matching(typed, ai) {
                    add(action.name, &action.shown(habit), Pick::Act(action.act));
                    if action.act == Act::NewDocument {
                        // One for each kind of document the folder has a template for.
                        for kind in &kinds {
                            add(&format!("New document: {kind}"), "", Pick::From(kind.clone()));
                        }
                    }
                }
                // A kind can also be asked for by its own name.
                if !keys::asks_for(typed, "New document") {
                    for kind in kinds.iter().filter(|k| keys::asks_for(typed, &format!("New document: {k}"))) {
                        add(&format!("New document: {kind}"), "", Pick::From(kind.clone()));
                    }
                }
                for note in notes.iter().filter(|n| keys::asks_for(typed, &format!("Erle: {}", view::setting(n).0))) {
                    add(&format!("Erle: {}", view::setting(note).0), "", Pick::Note(note.clone()));
                }
                found.select_row(found.row_at_index(0).as_ref());
            }
        };
        fill("");
        palette.field.connect_search_changed(move |field| fill(&field.text()));
        let on = self.clone();
        palette.on_pick(move |at| {
            let pick = shown.borrow().get(at).cloned();
            match pick {
                Some(Pick::Act(act)) => on.run(act),
                Some(Pick::From(kind)) => on.files(Naming::From(kind)),
                Some(Pick::Note(note)) => {
                    on.list.unselect_all();
                    on.setting(&note);
                }
                None => {}
            }
        });
        palette.open(&self.window);
    }

    fn welcome(self: &Rc<Self>) {
        self.stack.set_visible_child_name("page");
        self.clear();
        self.empty();
        let hello = label("Where are your notes?", "welcome");
        self.page.append(&hello);
        let choose = gtk::Button::builder().label("Choose a folder").halign(gtk::Align::Start).build();
        choose.add_css_class("fill");
        let ui = self.clone();
        choose.connect_clicked(move |_| ui.choose());
        self.page.append(&choose);
    }

    /// Ask where the notes are, and remember it.
    fn choose(self: &Rc<Self>) {
        let then = self.clone();
        gtk::FileDialog::builder().title("Choose your notes folder").build().select_folder(Some(&self.window), gtk::gio::Cancellable::NONE, move |picked| {
            if let Some(root) = picked.ok().and_then(|f| f.path()) {
                let kept = view::remembered(&config());
                let saved = std::fs::create_dir_all(kept.parent().expect("it is in a folder")).and_then(|()| std::fs::write(&kept, root.display().to_string()));
                if saved.is_err() {
                    then.say("Couldn't remember that folder, so you'll be asked again next time");
                }
                then.folder(root);
            }
        });
    }

    fn folder(self: &Rc<Self>, root: PathBuf) {
        if !self.leave() {
            return;
        }
        self.vault.replace(Some(Vault { root: root.clone() }));
        if cfg!(windows) {
            self.attend(&root);
        }
        self.clear();
        self.empty();
        self.unfolded.borrow_mut().clear();
        self.been.borrow_mut().clear();
        self.most.borrow_mut().clear();
        self.stand("");
        self.list();
        if !self.pick_first() {
            // An empty folder: the first thing to do is to name a document.
            let on = self.clone();
            glib::idle_add_local_once(move || on.files(Naming::Document));
        }
    }
}

fn build(app: &adw::Application) {
    faces();
    let css = gtk::CssProvider::new();
    let style = adw::StyleManager::default();
    css.load_from_string(&system::css(style.is_dark()));
    gtk::style_context_add_provider_for_display(&gtk::gdk::Display::default().expect("a display"), &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    style.connect_dark_notify(move |style| css.load_from_string(&system::css(style.is_dark())));

    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Single).build();
    let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
    side.add_css_class("sidebar");
    // Looks like the field it opens: finding a document, or naming a new one.
    let inside = gtk::Box::new(gtk::Orientation::Horizontal, system::CLOSE);
    inside.append(&gtk::Image::from_icon_name("system-search-symbolic"));
    inside.append(&gtk::Label::builder().label("Find or create").xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build());
    let files = gtk::Button::builder().child(&inside).build();
    files.add_css_class("find");
    side.append(&files);
    let side_scroll = gtk::ScrolledWindow::builder().child(&list).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build();
    side.append(&side_scroll);
    let side_bar = adw::ToolbarView::new();
    side_bar.add_top_bar(&adw::HeaderBar::builder().title_widget(&adw::WindowTitle::new("Erle", "")).build());
    side_bar.set_content(Some(&side));

    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.add_css_class("page");
    let column = adw::Clamp::builder().maximum_size(system::COLUMN + 2 * (system::SIDE + system::MARGIN)).tightening_threshold(system::COLUMN + 2 * (system::SIDE + system::MARGIN)).child(&page).build();
    let scroll = gtk::ScrolledWindow::builder().child(&column).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build();
    scroll.add_css_class("sheet");
    // What Erle has to say about the document stands above the bar, as one quiet line.
    let foot = gtk::Box::new(gtk::Orientation::Horizontal, system::CLOSE);
    foot.add_css_class("foot");
    foot.add_css_class("floatbar");
    foot.set_halign(gtk::Align::Center);
    foot.set_visible(false);
    // The bar: speaking, which is round, and the few other things done all the time, each with its
    // keys. It floats over the page.
    let tools = gtk::Box::new(gtk::Orientation::Horizontal, system::JOINED);
    tools.set_sensitive(false);
    let float = gtk::Box::new(gtk::Orientation::Horizontal, system::JOINED);
    float.add_css_class("floatbar");
    float.set_halign(gtk::Align::Center);
    let mut shown_keys = Vec::new();
    let mut tool = |into: &gtk::Box, name: &str, act: Act| {
        let inside = gtk::Box::new(gtk::Orientation::Horizontal, system::CLOSE);
        inside.append(&gtk::Label::new(Some(name)));
        let keys = gtk::Label::new(None);
        keys.add_css_class("keys");
        inside.append(&keys);
        let button = gtk::Button::builder().child(&inside).build();
        into.append(&button);
        shown_keys.push((keys, act));
        button
    };
    let speak = gtk::Button::from_icon_name("audio-input-microphone-symbolic");
    speak.add_css_class("round");
    tools.append(&speak);
    let order = tool(&tools, "Order", Act::Order);
    order.set_visible(false);
    let editor = tool(&tools, "Suggest", Act::Editor);
    // Until it is known that there is an AI to ask.
    editor.set_visible(false);
    let others = tool(&tools, "Other words", Act::Others);
    others.set_sensitive(false);
    // The writer goes on typing where they were.
    others.set_focus_on_click(false);
    let fix_all = tool(&tools, "Fix all", Act::FixAll);
    fix_all.set_visible(false);
    fix_all.set_focus_on_click(false);
    float.append(&tools);
    let bar = gtk::Button::builder().icon_name("open-menu-symbolic").build();
    bar.update_property(&[gtk::accessible::Property::Label("Actions")]);
    let low = gtk::Box::new(gtk::Orientation::Vertical, system::CLOSE);
    low.set_valign(gtk::Align::End);
    low.set_halign(gtk::Align::Center);
    low.set_margin_bottom(system::GROUP);
    let seek = seek::Seek::new();
    low.append(&seek.bar);
    low.append(&foot);
    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.add_css_class("card");
    card.set_halign(gtk::Align::Center);
    card.set_visible(false);
    low.append(&card);
    low.append(&float);
    let body = gtk::Overlay::new();
    body.add_css_class("sheet");
    let sheet = Page::new(style.is_dark());
    let stack = gtk::Stack::new();
    stack.add_named(&scroll, Some("page"));
    stack.add_named(&sheet.scroll, Some("writing"));
    body.set_child(Some(&stack));
    body.add_overlay(&low);
    let name = gtk::Label::builder().ellipsize(gtk::pango::EllipsizeMode::End).build();
    let head = adw::HeaderBar::builder().title_widget(&name).build();
    head.pack_end(&bar);
    let main = adw::ToolbarView::new();
    main.add_top_bar(&head);
    main.set_content(Some(&body));

    let split = adw::OverlaySplitView::builder().sidebar(&side_bar).content(&main).min_sidebar_width(f64::from(system::LIST)).max_sidebar_width(f64::from(system::LIST)).build();
    let hidden = config().join("erle").join("sidebar-hidden");
    split.set_show_sidebar(!hidden.exists());
    let show = gtk::Button::builder().icon_name("sidebar-show-symbolic").tooltip_text("Sidebar").build();
    head.pack_start(&show);
    // It is as it was left. In a narrow window it lies over the page, and that is not kept.
    split.connect_show_sidebar_notify(move |split| {
        if split.is_collapsed() {
            return;
        }
        let _ = if split.shows_sidebar() { std::fs::remove_file(&hidden) } else { std::fs::create_dir_all(hidden.parent().expect("it is in a folder")).and_then(|()| std::fs::write(&hidden, "")) };
    });
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&split));
    let window = adw::ApplicationWindow::builder().application(app).title("Erle").default_width(system::WIDE).default_height(system::TALL).width_request(system::LEAST.0).height_request(system::LEAST.1).content(&toasts).build();
    // The last that fits is the one that holds, so the narrower comes after.
    for (width, collapsed) in [(system::TIGHT, false), (system::NARROW, true)] {
        let under = adw::Breakpoint::new(adw::BreakpointCondition::new_length(adw::BreakpointConditionLengthType::MaxWidth, f64::from(width), adw::LengthUnit::Px));
        under.add_setter(&split, "collapsed", Some(&collapsed.to_value()));
        for (keys, _) in &shown_keys {
            under.add_setter(keys, "visible", Some(&false.to_value()));
        }
        window.add_breakpoint(under);
    }
    // While the window changes from one to the other nothing in it is shown for a moment, and the
    // caret would go to the list, which opens what it is on. It stays where it is.
    let (held, of) = (Rc::new(RefCell::new(None::<glib::WeakRef<gtk::Widget>>)), window.downgrade());
    let (hold, from) = (held.clone(), of.clone());
    toasts.connect_unmap(move |_| {
        hold.replace(from.upgrade().and_then(|window| gtk::prelude::GtkWindowExt::focus(&window)).map(|focus| focus.downgrade()));
    });
    toasts.connect_map(move |_| {
        if let (Some(window), Some(focus)) = (of.upgrade(), held.take().and_then(|focus| focus.upgrade())) {
            gtk::prelude::GtkWindowExt::set_focus(&window, Some(&focus));
            // GTK still moves it on from there, once, right after this.
            glib::idle_add_local_once(move || gtk::prelude::GtkWindowExt::set_focus(&window, Some(&focus)));
        }
    });

    let ui = Rc::new(Ui { window, toasts, list, scroll: side_scroll, stack, sheet, page, head: name, foot, card, cards: cards::Cards::default(), tools, shown_keys, tips: vec![(files.clone(), "Files", Act::Files), (bar.clone(), "Actions", Act::Actions)], stale: Cell::new(false), followed: RefCell::default(), vault: RefCell::new(None), open: RefCell::new(None), note: RefCell::default(), saving: Rc::default(), checking: Rc::default(), failing: Cell::new(false), typing: Cell::new(false), rested: Cell::new(true), resting: Rc::default(), hushed: Cell::new(false), leaving: RefCell::new(None), checker: checking::Checking::default(), checked: RefCell::default(), again: RefCell::default(), carried: RefCell::default(), answering: Cell::new(false), unchecked: RefCell::default(), typed: RefCell::default(), typist: Cell::new(false), no_typist: Cell::new(None), asking_typist: Rc::default(), at_it: Cell::new(false), table: RefCell::default(), named_at: RefCell::new(None), findings: RefCell::default(), offered: RefCell::new(None), next: Cell::new(From::Cursor), offering: RefCell::default(), model: Cell::new(None), reading: Cell::new(false), asked: Cell::new(false), asking: RefCell::new(None), read_at: Cell::new(None), pausing: Rc::default(), recording: RefCell::new(None), said: RefCell::default(), said_at: Cell::new(None), landed: RefCell::default(), saying: Cell::new(false), speak, split, seek, items: RefCell::default(), documents: RefCell::default(), changed_at: RefCell::default(), most: RefCell::default(), unfolded: RefCell::default(), been: RefCell::default(), here: RefCell::default(), outlined: RefCell::new(Vec::new()), bar, habit: Cell::new(Habit::VsCode), so_far: RefCell::new(Vec::new()), offers: RefCell::new(Vec::new()), notes: RefCell::new(Vec::new()), order, editor, others, fix_all, seen: Cell::new(None) });
    ui.keys(Habit::named(&std::fs::read_to_string(config().join("erle").join("keys")).unwrap_or_default()));

    let on = ui.clone();
    ui.list.connect_row_selected(move |_, row| {
        if let Some(row) = row {
            on.selected_row(row.index());
        }
    });
    let on = ui.clone();
    ui.list.connect_row_activated(move |_, row| on.pressed(row.index()));
    // The rows move when a document or a folder opens, so the second press of a double click
    // would land on another one.
    let twice = gtk::GestureClick::builder().propagation_phase(gtk::PropagationPhase::Capture).build();
    twice.connect_pressed(|gesture, presses, _, _| {
        if presses > 1 {
            gesture.set_state(gtk::EventSequenceState::Claimed);
        }
    });
    ui.list.add_controller(twice);
    let on = ui.clone();
    style.connect_dark_notify(move |style| on.sheet.dark(style.is_dark()));
    let on = ui.clone();
    ui.sheet.on_typed(move || on.typed());
    let on = ui.clone();
    ui.sheet.on_moved(move || on.moved());
    let on = ui.clone();
    ui.sheet.on_pressed(move |place| on.pressed_word(place));
    // A press outside the card puts it away, and does what it does.
    let outside = gtk::GestureClick::builder().propagation_phase(gtk::PropagationPhase::Capture).button(0).build();
    let on = ui.clone();
    outside.connect_pressed(move |_, _, x, y| {
        let inside = on.window.pick(x, y, gtk::PickFlags::DEFAULT).is_some_and(|there| there == on.card || there.is_ancestor(&on.card));
        if !inside {
            on.close_card();
        }
    });
    ui.window.add_controller(outside);
    let on = ui.clone();
    ui.sheet.on_link(move |to| {
        if to.starts_with("http://") || to.starts_with("https://") {
            gtk::UriLauncher::new(&to).launch(Some(&on.window), gtk::gio::Cancellable::NONE, |_| {});
            return;
        }
        on.list_again();
        let from = on.open.borrow().clone().unwrap_or_default();
        let to = tree::meant(&on.documents.borrow(), &to, &from).cloned();
        match to {
            Some(name) => on.pick(&name),
            None => on.say("Couldn't find that document"),
        }
    });
    // Nothing that was typed is lost with the window. If it cannot be written, the first try to
    // close says so.
    let (on, warned) = (ui.clone(), Cell::new(false));
    ui.window.connect_close_request(move |_| {
        if on.leave() || warned.replace(true) { glib::Propagation::Proceed } else { glib::Propagation::Stop }
    });
    ui.listen_seek();
    let (on, wide) = (Rc::downgrade(&ui), Cell::new(0));
    ui.window.connect_realize(move |window| {
        let (on, wide) = (on.clone(), wide.clone());
        if let Some(surface) = window.surface() {
            surface.connect_layout(move |_, now, _| {
                if wide.replace(now) != now {
                    let on = on.clone();
                    glib::idle_add_local_once(move || if let Some(on) = on.upgrade() { on.laid_again() });
                }
            });
        }
    });
    let on = Rc::downgrade(&ui);
    let near = move |_: &gtk::Adjustment| {
        if let Some(on) = on.upgrade() {
            // Not while the list is being laid out.
            glib::idle_add_local_once(move || on.more());
        }
    };
    ui.scroll.vadjustment().connect_value_changed(near.clone());
    ui.scroll.vadjustment().connect_changed(near);

    for (button, act) in [(&show, Act::Side), (&files, Act::Files), (&ui.speak, Act::Speak), (&ui.order, Act::Order), (&ui.editor, Act::Editor), (&ui.others, Act::Others), (&ui.fix_all, Act::FixAll), (&ui.bar, Act::Actions)] {
        let on = ui.clone();
        button.connect_clicked(move |_| on.run(act));
    }

    // The keyboard, in the habit chosen. A press that is nobody's is left for the window.
    let keyboard = gtk::EventControllerKey::new();
    keyboard.set_propagation_phase(gtk::PropagationPhase::Capture);
    let on = ui.clone();
    keyboard.connect_key_pressed(move |_, key, _, held| {
        if matches!(key, gdk::Key::Shift_L | gdk::Key::Shift_R | gdk::Key::Control_L | gdk::Key::Control_R | gdk::Key::Alt_L | gdk::Key::Alt_R | gdk::Key::Super_L | gdk::Key::Super_R) {
            return glib::Propagation::Proceed;
        }
        let focus = gtk::prelude::RootExt::focus(&on.window);
        let page = on.sheet.view.has_focus();
        if key == gdk::Key::Escape && on.carded() {
            on.close_card();
            on.sheet.view.grab_focus();
            return glib::Propagation::Stop;
        }
        if page && key == gdk::Key::Escape && on.habit.get() == Habit::Vim && (on.sheet.view.is_editable() || !on.so_far.borrow().is_empty()) {
            on.sheet.view.set_editable(false);
            on.so_far.borrow_mut().clear();
            return glib::Propagation::Stop;
        }
        if page && key == gdk::Key::Escape && on.offered.borrow().is_some() {
            on.hush();
            return glib::Propagation::Stop;
        }
        let writing = if page {
            if on.sheet.view.is_editable() { Writing::Page } else { Writing::Nothing }
        } else if focus.is_some_and(|f| f.is::<gtk::TextView>() || f.is::<gtk::Text>()) {
            Writing::Field
        } else {
            Writing::Nothing
        };
        let pressed = keys::press(held.contains(gdk::ModifierType::CONTROL_MASK), held.contains(gdk::ModifierType::ALT_MASK), held.contains(gdk::ModifierType::SHIFT_MASK), key.to_unicode(), key.name().as_deref().unwrap_or(""));
        // The actions bar opens on VS Code's keys in every habit, so nobody is ever locked out.
        let heard = if pressed == "Ctrl+Shift+p" { Heard::Run(Act::Actions) } else { keys::hear(on.habit.get(), &mut on.so_far.borrow_mut(), pressed, writing) };
        match heard {
            Heard::Run(act) => {
                on.run(act);
                glib::Propagation::Stop
            }
            Heard::More => glib::Propagation::Stop,
            Heard::Nothing => glib::Propagation::Proceed,
        }
    });
    ui.window.add_controller(keyboard);

    // One copy of every document, in the folder. What the phone says into it, or Obsidian
    // writes, is shown here within a couple of seconds, and at once when the window is come back to.
    let on = ui.clone();
    ui.window.connect_is_active_notify(move |window| {
        if window.is_active() {
            on.follow();
            on.list_again();
            on.who_reads();
        }
    });
    let on = Rc::downgrade(&ui);
    let beat = Cell::new(0);
    glib::timeout_add_seconds_local(3, move || match on.upgrade() {
        Some(on) => {
            // Often until it is known, for the service may still be starting. Then now and then.
            beat.set((beat.get() + 1) % 10);
            if beat.get() == 0 || on.model.get().is_none() {
                on.who_reads();
            }
            glib::ControlFlow::Continue
        }
        None => glib::ControlFlow::Break,
    });
    let on = Rc::downgrade(&ui);
    glib::timeout_add_seconds_local(2, move || match on.upgrade() {
        Some(on) => {
            on.follow();
            if !on.typing.get() {
                on.list_again();
            }
            glib::ControlFlow::Continue
        }
        None => glib::ControlFlow::Break,
    });

    let asked = std::env::args().skip_while(|a| a != "--folder").nth(1).or_else(|| std::env::var("ERLE_FOLDER").ok());
    match view::folder(asked, &config()) {
        Some(root) => ui.folder(root),
        None => ui.welcome(),
    }
    if ui.open.borrow().is_some() {
        ui.sheet.view.grab_focus();
    }
    ui.window.present();
}

/// The service's first settings: a key of its own making, and the folder. Readable by the
/// writer alone, and never written over.
fn first_settings(file: &std::path::Path, folder: Option<&str>) -> Result<(), String> {
    use std::io::Write;
    let made = engine::program().arg("key").output().map_err(|_| "Erle's service isn't installed".to_string())?;
    let key = String::from_utf8_lossy(&made.stdout).trim().to_string();
    if !made.status.success() || key.len() < 20 {
        return Err("Couldn't create a key".into());
    }
    let mut env = client::set("", "ERLE_KEY", Some(&key));
    if let Some(folder) = folder {
        env = client::set(&env, "ERLE_FOLDER", Some(folder));
    }
    std::fs::create_dir_all(file.parent().expect("it is in a folder")).map_err(|_| "Couldn't save your settings".to_string())?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(file).and_then(|mut f| f.write_all(env.as_bytes())).map_err(|_| "Couldn't save your settings".to_string())
}

/// `erle-app say`, for a keyboard shortcut of the desktop's: the first press listens, the second
/// has it stop, and what was said is typed where the cursor is. No window.
fn say() -> Result<(), String> {
    const SHUT: &str = "That didn't record. Try again";
    let place = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let (wav, stop) = (place.join(format!("erle-say-{}.wav", std::process::id())), place.join("erle-say.stop"));
    // Held for as long as somebody listens, and let go of however that ends.
    let one = std::fs::File::create(place.join("erle-say.lock")).map_err(|_| SHUT)?;
    if one.try_lock().is_err() {
        return std::fs::write(&stop, "").map_err(|_| SHUT.into());
    }
    let _ = std::fs::remove_file(&stop);
    let mut listening = Recording::start(&wav)?;
    let began = std::time::Instant::now();
    // A microphone that was forgotten is closed.
    while !stop.exists() && !listening.over() && began.elapsed().as_secs() < 30 * 60 {
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    let _ = std::fs::remove_file(&stop);
    listening.stop();
    let heard = listening.finish(&wav);
    // The next one may begin while this one is heard.
    drop(one);
    let typed = heard.and_then(|()| service().ok_or("Set Erle up in Settings first")?.type_it(&wav).map(|_| ()));
    let _ = std::fs::remove_file(&wav);
    typed
}

/// On Windows the faces travel with the program, in `fonts` beside its `bin`: nobody has
/// installed them, so the text layout is handed each file. On Linux they are installed.
#[cfg(windows)]
fn faces() {
    use gtk::pango::prelude::FontMapExt;
    let Some(dir) = std::env::current_exe().ok().and_then(|program| Some(program.parent()?.parent()?.join("fonts"))) else { return };
    // Any text has the one layout all of it shares: asked of a label before a word is drawn.
    let Some(map) = gtk::Label::new(None).pango_context().font_map() else { return };
    for file in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if file.path().extension().is_some_and(|kind| kind == "ttf") {
            if let Err(why) = map.add_font_file(file.path()) {
                eprintln!("{}: {why}", file.path().display());
            }
        }
    }
}

#[cfg(not(windows))]
fn faces() {}

/// A few seconds of a small window, where the desktop has no notices to send.
fn tell(why: String) {
    let app = adw::Application::builder().application_id("no.michelli.Erle.Say").flags(gtk::gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(move |app| {
        let text = gtk::Label::builder().label(&why).wrap(true).margin_top(24).margin_bottom(24).margin_start(24).margin_end(24).build();
        let window = gtk::Window::builder().application(app).title("Erle").default_width(320).resizable(false).child(&text).build();
        window.present();
        glib::timeout_add_seconds_local_once(4, move || window.close());
    });
    app.run_with_args::<&str>(&[]);
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("say") {
        if let Err(why) = say() {
            eprintln!("{why}");
            if !std::process::Command::new("notify-send").args(["Erle", &why]).status().is_ok_and(|done| done.success()) {
                tell(why);
            }
            std::process::exit(1);
        }
        return;
    }
    let app = adw::Application::builder().application_id("no.michelli.Erle").flags(gtk::gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(build);
    // The folder is read from the arguments by hand, so GTK is given none.
    app.run_with_args::<&str>(&[]);
}
