//! Erle on a Linux laptop. A native window over the folder: the documents in it, each as it
//! stands, and whose words it is. It reads and changes the notes through the same rules the
//! service uses, so it works whether or not the service is running.
//!
//! It says little. A document is shown as a document. The one line under it says how long it is
//! and whether any of it came from the editor.
mod client;
mod keys;
mod system;
mod view;

use adw::prelude::*;
use client::{Service, Suggestion};
use erle_core::check::{self, Found};
use erle_core::names::Table;
use erle_core::spine::{BlockId, Kind, Op, Spine};
use gtk::{gdk, glib};
use std::collections::HashSet;
use erle_vault::{Trouble, Vault};
use keys::{Act, Habit, Heard};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

struct Ui {
    window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    list: gtk::ListBox,
    page: gtk::Box,
    /// The document's blocks, one row each. Made anew for each document shown.
    blocks: RefCell<Option<gtk::ListBox>>,
    /// The block each row shows, in order.
    ids: RefCell<Vec<BlockId>>,
    foot: gtk::Box,
    tools: gtk::Box,
    vault: RefCell<Option<Vault>>,
    open: RefCell<Option<String>>,
    /// The rules, loaded once: loading them for each part made every correction wait.
    checker: RefCell<check::Checker>,
    /// Words the writer said to keep as they are, for as long as the window is open.
    kept: RefCell<HashSet<String>>,
    /// What the editor suggested and the writer has not yet answered, first one first.
    editing: RefCell<Vec<Suggestion>>,
    /// The recorder, while the microphone is open, and the file it writes.
    recording: RefCell<Option<(std::process::Child, tempfile::TempPath)>>,
    speak: gtk::Button,
    /// The field a new document is named in, and the one a new part is written in.
    new: gtk::Entry,
    write: RefCell<Option<gtk::Entry>>,
    /// The headings of the open document, under the list of documents.
    outline: gtk::ListBox,
    outlined: RefCell<Vec<BlockId>>,
    /// The actions bar in the middle of the title bar, which says its own keys.
    bar: gtk::Button,
    habit: Cell<Habit>,
    /// The presses of a binding not yet finished: the `d` of `dd`.
    so_far: RefCell<Vec<String>>,
    /// What "Take the first offer" and "Keep mine" would press now.
    offers: RefCell<Vec<gtk::Button>>,
    /// The notes that say how Erle behaves, under the documents, and which is which row.
    /// The bar at the bottom: each thing it does, with the keys that do the same.
    shown_keys: Vec<(gtk::Label, Act)>,
    /// The running service still has settings from before a change: a restart did not work.
    stale: Cell<bool>,
    notes: RefCell<Vec<String>>,
    /// What the name being typed on the left is for.
    naming: RefCell<Naming>,
    /// Whether the document is shown for ordering: each part on one line.
    ordering: Cell<bool>,
    order: gtk::Button,
    /// When the open note was last changed on disk, as last shown.
    seen: Cell<Option<std::time::SystemTime>>,
}

/// What a name typed in the field on the left makes.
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

fn config() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"))
}

/// The service on this laptop, from its own settings file, read each time so a change is seen.
fn service() -> Option<Service> {
    client::service(&std::fs::read_to_string(config().join("erle").join("env")).ok()?)
}

fn label(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::builder().label(text).xalign(0.0).wrap(true).selectable(class != "title" && class != "meta").build();
    label.add_css_class(class);
    label
}

fn why(trouble: Trouble) -> String {
    match trouble {
        Trouble::Name => "That name cannot be used".into(),
        Trouble::NotThere => "It is not there any more".into(),
        Trouble::Taken => "There is one of that name already".into(),
        Trouble::Changed => "That part has changed".into(),
        Trouble::Refused(refused) => {
            let why = refused.why();
            why[..1].to_uppercase() + &why[1..]
        }
        Trouble::Folder(_) => "The folder could not be read or written".into(),
    }
}

impl Ui {
    fn say(&self, text: &str) {
        self.toasts.add_toast(adw::Toast::new(text));
    }

    fn clear(&self) {
        while let Some(child) = self.page.first_child() {
            self.page.remove(&child);
        }
    }

    /// The names in the sidebar, as the folder has them now.
    fn list(&self) {
        while let Some(row) = self.list.row_at_index(0) {
            self.list.remove(&row);
        }
        let Some(vault) = &*self.vault.borrow() else { return };
        let row = |name: &str| gtk::Label::builder().label(name).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
        for name in vault.documents() {
            self.list.append(&row(&name));
        }
        self.notes.replace(vault.adjustments());
    }

    fn empty(&self) {
        self.open.replace(None);
        self.blocks.replace(None);
        self.ids.borrow_mut().clear();
        self.tools.set_sensitive(false);
        self.write.replace(None);
        self.offers.borrow_mut().clear();
        self.outlined.borrow_mut().clear();
        while let Some(row) = self.outline.row_at_index(0) {
            self.outline.remove(&row);
        }
        while let Some(child) = self.foot.first_child() {
            self.foot.remove(&child);
        }
        self.foot.set_visible(false);
    }

    /// What the checks find in a block, less what the writer said to keep.
    fn found(&self, names: &Table, text: &str) -> Vec<Found> {
        self.checker.borrow_mut().check(text, names).into_iter().filter(|f| !self.kept.borrow().contains(&view::about(text, f))).collect()
    }

    /// The block that is selected, if one is.
    fn selected(&self) -> Option<BlockId> {
        let row = self.blocks.borrow().as_ref()?.selected_row()?;
        self.ids.borrow().get(usize::try_from(row.index()).ok()?).copied()
    }

    /// Ask for one change to the open document, say why if it is refused, and show what stands.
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

    fn change(self: &Rc<Self>, op: &Op, then: Option<BlockId>) {
        let Some(name) = self.open.borrow().clone() else { return };
        // The server is truth: where the service keeps this folder, it makes the change.
        if let Some(service) = self.server() {
            if let Err(trouble) = service.ask("/doc/change", &serde_json::json!({"name": name, "change": erle_vault::asked(op)})) {
                self.say(&trouble);
            }
            return self.show(&name, then);
        }
        let done = self.vault.borrow().as_ref().map(|v| v.change(&name, op, &erle_vault::clock()));
        if let Some(Err(trouble)) = done {
            self.say(&why(trouble));
        }
        self.show(&name, then);
    }

    /// One document, as it stands in the folder now, with `select` selected if it is still there.
    fn show(self: &Rc<Self>, name: &str, select: Option<BlockId>) {
        self.clear();
        self.empty();
        let opened = self.vault.borrow().as_ref().map(|v| (v.open(name), Table::load(&v.root.join("Style sheet.md"))));
        let Some((Ok(doc), names)) = opened else { return };
        self.open.replace(Some(name.to_string()));
        self.tools.set_sensitive(true);
        self.seen.set(self.changed(name));
        self.page.append(&label(name, "title"));

        let rows = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Single).activate_on_single_click(false).build();
        rows.add_css_class("blocks");
        let mut all: Vec<(BlockId, Found)> = Vec::new();
        for block in doc.blocks().iter().filter(|b| doc.properties() != Some(b.id)) {
            let found = if block.prose() { self.found(&names, &block.text) } else { Vec::new() };
            let text = label("", view::style(block));
            text.set_selectable(false);
            let spans: Vec<(usize, usize)> = match self.editing.borrow().first() {
                Some(first) => if first.block == block.id { vec![(first.start, first.end)] } else { Vec::new() },
                None => found.iter().map(|f| (f.start, f.end)).collect(),
            };
            text.set_markup(&view::marked(&block.text, &spans));
            if self.ordering.get() {
                // For ordering, a part is its first line and no more.
                text.set_wrap(false);
                text.set_lines(1);
                text.set_ellipsize(gtk::pango::EllipsizeMode::End);
                text.set_markup(&view::marked(block.text.lines().next().unwrap_or(""), &[]));
                text.add_css_class("ordered");
            }
            rows.append(&text);
            self.ids.borrow_mut().push(block.id);
            if block.level > 0 {
                let heading = gtk::Label::builder().label(&block.text).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
                heading.set_margin_start(system::INSIDE * (i32::from(block.level) - 1));
                self.outline.append(&heading);
                self.outlined.borrow_mut().push(block.id);
            }
            all.extend(found.into_iter().map(|f| (block.id, f)));
        }
        self.page.append(&rows);

        let write = gtk::Entry::builder().placeholder_text("Write here").build();
        write.add_css_class("write");
        let on = self.clone();
        write.connect_activate(move |entry| {
            let text = entry.text().trim().to_string();
            if !text.is_empty() {
                let after = on.selected().or_else(|| on.ids.borrow().last().copied());
                on.change(&Op::Add { after, level: 0, text, kind: Kind::Hand }, None);
            }
        });
        self.page.append(&write);
        self.write.replace(Some(write));

        // Enter or a double click on a block: write it again by hand, in place.
        let on = self.clone();
        let from = doc.clone();
        rows.connect_row_activated(move |_, row| on.rewrite(row, &from));
        if let Some(at) = select.and_then(|id| self.ids.borrow().iter().position(|b| *b == id)) {
            rows.select_row(rows.row_at_index(at as i32).as_ref());
        }
        self.blocks.replace(Some(rows));
        self.footer(&doc, all);
    }

    /// The line under the document: whose it is, how the checks stand, and the first thing
    /// found with what could stand there instead. One at a time.
    fn footer(self: &Rc<Self>, doc: &Spine, found: Vec<(BlockId, Found)>) {
        self.foot.set_visible(true);
        // While the editor's suggestions are being answered, the checks wait.
        let suggested = self.editing.borrow().first().cloned();
        if let Some(first) = suggested {
            return self.suggestion(doc, first);
        }
        // Nothing found, nothing said: the line is not there.
        self.foot.set_visible(false);
        let Some((id, first)) = found.into_iter().next() else { return };
        let Some(text) = doc.blocks().iter().find(|b| b.id == id).map(|b| b.text.clone()) else { return };
        self.foot.set_visible(true);
        let about = view::about(&text, &first);
        for (pick, offer) in first.offers.iter().take(3).enumerate() {
            let button = gtk::Button::builder().label(offer).build();
            button.add_css_class("offer");
            let (on, text, first) = (self.clone(), text.clone(), first.clone());
            // The writer chose it, so it is the writer's: by hand.
            button.connect_clicked(move |_| on.change(&Op::Rework { id, text: check::accept(&text, &first, pick), kind: Kind::Hand }, Some(id)));
            self.foot.append(&button);
            self.offers.borrow_mut().push(button);
        }
        let keep = gtk::Button::builder().label("Keep mine").build();
        keep.add_css_class("offer");
        let on = self.clone();
        keep.connect_clicked(move |_| {
            on.kept.borrow_mut().insert(about.clone());
            let open = on.open.borrow().clone();
            if let Some(name) = open {
                on.show(&name, Some(id));
            }
        });
        self.foot.append(&keep);
        self.offers.borrow_mut().push(keep);
    }

    /// One suggestion of the editor's under the document: why, what could stand there, and
    /// "Keep mine". Nothing changes unless the writer picks.
    fn suggestion(self: &Rc<Self>, doc: &Spine, first: Suggestion) {
        self.foot.set_visible(true);
        let Some(text) = doc.blocks().iter().find(|b| b.id == first.block).map(|b| b.text.clone()) else {
            // The part it was about has gone: on to the next.
            self.editing.borrow_mut().remove(0);
            return;
        };
        let was = view::cut(&text, first.start, first.end);
        self.foot.append(&gtk::Box::builder().hexpand(true).build());
        let why = label(if first.why.is_empty() { &was } else { &first.why }, "meta");
        why.set_wrap(false);
        why.set_ellipsize(gtk::pango::EllipsizeMode::End);
        why.set_tooltip_text(Some(&first.why));
        self.foot.append(&why);
        let next = |on: &Rc<Self>| {
            on.editing.borrow_mut().remove(0);
            let open = on.open.borrow().clone();
            if let Some(name) = open {
                on.show(&name, None);
            }
        };
        for offer in first.offers.iter().take(3) {
            let button = gtk::Button::builder().label(offer).build();
            button.add_css_class("offer");
            let (on, first, was, offer) = (self.clone(), first.clone(), was.clone(), offer.clone());
            button.connect_clicked(move |_| {
                let Some(name) = on.open.borrow().clone() else { return };
                let Some(service) = service() else { return on.say("Erle's service is not set up on this laptop") };
                let body = serde_json::json!({"name": name, "block": first.block, "start": first.start, "end": first.end, "was": was, "offer": offer});
                let on = on.clone();
                glib::spawn_future_local(async move {
                    let done = gtk::gio::spawn_blocking(move || service.ask("/doc/accept", &body)).await;
                    if let Ok(Err(why)) = done {
                        on.say(&why);
                    }
                    next(&on);
                });
            });
            self.foot.append(&button);
            self.offers.borrow_mut().push(button);
        }
        let keep = gtk::Button::builder().label("Keep mine").build();
        keep.add_css_class("offer");
        let on = self.clone();
        keep.connect_clicked(move |_| next(&on));
        self.foot.append(&keep);
        self.offers.borrow_mut().push(keep);
    }

    /// Ask the editor to read the open document.
    fn read(self: &Rc<Self>) {
        let Some(name) = self.open.borrow().clone() else { return };
        let Some(service) = service() else { return self.say("Erle's service is not set up on this laptop") };
        self.say("The editor is reading");
        let on = self.clone();
        glib::spawn_future_local(async move {
            let asked = name.clone();
            let answer = gtk::gio::spawn_blocking(move || service.ask("/doc/edit", &serde_json::json!({"name": asked}))).await;
            match answer {
                Ok(Ok(answer)) => {
                    let all = client::suggestions(&answer);
                    if all.is_empty() {
                        on.say("The editor has nothing to suggest");
                    }
                    on.editing.replace(all);
                    if on.open.borrow().as_deref() == Some(name.as_str()) {
                        on.show(&name, None);
                    }
                }
                Ok(Err(why)) => on.say(&why),
                Err(_) => on.say("The editor did not answer"),
            }
        });
    }

    /// Open the microphone, or close it and have what was said added to the document.
    fn speak(self: &Rc<Self>) {
        let Some(name) = self.open.borrow().clone() else { return };
        let running = self.recording.borrow_mut().take();
        let Some((mut child, wav)) = running else {
            let Some(service) = service() else { return self.say("Erle's service is not set up on this laptop") };
            drop(service);
            let Ok(file) = tempfile::Builder::new().prefix("erle-said-").suffix(".wav").tempfile() else { return self.say("Nothing could be recorded") };
            let wav = file.into_temp_path();
            let Some((program, args)) = client::recorder(client::have, &wav) else { return self.say("No recorder was found: install pipewire, alsa-utils or ffmpeg") };
            match std::process::Command::new(program).args(args).stdin(std::process::Stdio::null()).spawn() {
                Ok(child) => {
                    self.recording.replace(Some((child, wav)));
                    self.speak.set_label("Stop");
                    self.speak.add_css_class("live");
                }
                Err(_) => self.say("The microphone could not be opened"),
            }
            return;
        };
        self.speak.set_label("Speak");
        self.speak.remove_css_class("live");
        // Asked to stop, so it finishes the file. Killed only if it will not.
        let asked = std::process::Command::new("kill").args(["-INT", &child.id().to_string()]).status().is_ok_and(|s| s.success());
        if !asked {
            let _ = child.kill();
        }
        let Some(service) = service() else { return };
        let after = self.selected();
        let on = self.clone();
        glib::spawn_future_local(async move {
            let said = name.clone();
            let done = gtk::gio::spawn_blocking(move || {
                let _ = child.wait();
                let done = service.say(&said, after, &wav);
                drop(wav); // the recording is deleted here, heard or not
                done
            })
            .await;
            match done {
                Ok(Ok(_)) => {}
                Ok(Err(why)) => on.say(&why),
                Err(_) => on.say("Nothing was heard"),
            }
            if on.open.borrow().as_deref() == Some(name.as_str()) {
                on.show(&name, None);
            }
        });
    }

    /// One of the notes that say how Erle behaves, to be written as plain text. Ctrl+Enter
    /// keeps it; what stood there before can be put back.
    fn note(self: &Rc<Self>, note: &str) {
        self.clear();
        self.empty();
        self.editing.borrow_mut().clear();
        let (name, about) = view::setting(note);
        self.page.append(&label(&name, "title"));
        let about = label(about, "meta");
        about.set_margin_bottom(system::APART);
        self.page.append(&about);
        let text = match self.server() {
            Some(service) => service.ask("/note", &serde_json::json!({"name": note})).ok().and_then(|n| n["text"].as_str().map(String::from)),
            None => self.vault.borrow().as_ref().and_then(|v| v.adjustment(note).ok()),
        }
        .unwrap_or_default();
        let field = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).vexpand(true).build();
        field.add_css_class("note");
        field.buffer().set_text(&text);
        let keep = {
            let (on, field, note) = (self.clone(), field.clone(), note.to_string());
            move || {
                let buffer = field.buffer();
                let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).trim_end().to_string() + "\n";
                if let Some(service) = on.server() {
                    let done = service.ask("/note/change", &serde_json::json!({"name": note, "text": text, "who": "by hand"}));
                    return on.say(&done.map_or_else(|why| why, |_| "Kept".to_string()));
                }
                let done = on.vault.borrow().as_ref().map(|v| v.adjust_by(&note, &text, &erle_vault::clock(), "by hand"));
                on.say(match done {
                    Some(Ok(())) => "Kept",
                    Some(Err(Trouble::Refused(_))) => "There is nothing to keep",
                    _ => "It could not be written",
                });
            }
        };
        let keys = gtk::EventControllerKey::new();
        let kept = keep.clone();
        keys.connect_key_pressed(move |_, key, _, held| {
            let enter = matches!(key, gdk::Key::Return | gdk::Key::KP_Enter) && held.contains(gdk::ModifierType::CONTROL_MASK);
            let save = key == gdk::Key::s && held.contains(gdk::ModifierType::CONTROL_MASK);
            if enter || save {
                kept();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        field.add_controller(keys);
        self.page.append(&field);

        self.foot.set_visible(true);
        let back = gtk::Button::builder().label("Put back").tooltip_text("As it was before it was last kept").build();
        back.add_css_class("offer");
        let (on, note) = (self.clone(), note.to_string());
        back.connect_clicked(move |_| {
            let done = match on.server() {
                Some(service) => Some(service.ask("/note/back", &serde_json::json!({"name": note})).map(|_| ()).map_err(|_| Trouble::NotThere)),
                None => on.vault.borrow().as_ref().map(|v| v.take_back(&note, &erle_vault::clock())),
            };
            match done {
                Some(Ok(())) => {
                    on.list();
                    on.note(&note);
                }
                _ => on.say("There is nothing to put back"),
            }
        });
        self.foot.append(&back);
        let keep_button = gtk::Button::builder().label("Keep").build();
        keep_button.add_css_class("offer");
        keep_button.connect_clicked(move |_| keep());
        self.foot.append(&keep_button);
    }

    /// Setup: where the notes are, whether the service is running, and the editor, which is
    /// off unless the writer turns it on.
    fn setup(self: &Rc<Self>) {
        self.setup_asking(1);
    }

    /// Setup, asking the service up to `times`, a second apart: after a restart it needs a moment.
    fn setup_asking(self: &Rc<Self>, times: u32) {
        // Nothing on this page is for copying, and a selectable heading takes the focus.
        let label = |text: &str, class: &str| {
            let label = label(text, class);
            label.set_selectable(false);
            label
        };
        self.clear();
        self.empty();
        self.page.append(&label("Setup", "title"));
        let part = |name: &str| {
            let heading = label(name, "h3");
            self.page.append(&heading);
        };
        let env_file = config().join("erle").join("env");
        let env = std::fs::read_to_string(&env_file).ok();

        part("Your notes");
        let root = self.vault.borrow().as_ref().map(|v| v.root.clone());
        self.page.append(&label(&root.as_ref().map_or("Not chosen".to_string(), |r| r.display().to_string()), "text"));
        let theirs = env.as_deref().and_then(|e| client::setting(e, "ERLE_FOLDER"));
        if let (Some(root), Some(_)) = (&root, &env) {
            if theirs.as_deref() != Some(&root.display().to_string()) {
                let tell = gtk::Button::builder().label("Use it for what I say on the phone").halign(gtk::Align::Start).margin_top(system::CLOSE).build();
                tell.add_css_class("offer");
                let (on, file, root) = (self.clone(), env_file.clone(), root.display().to_string());
                tell.connect_clicked(move |_| {
                    // The file as it is now, not as it was when the page was drawn: the editor may have been switched since.
                    let Ok(env) = std::fs::read_to_string(&file) else { return on.say("The service's settings could not be read") };
                    match std::fs::write(&file, client::set(&env, "ERLE_FOLDER", Some(&root))) {
                        Ok(()) => on.restart(),
                        Err(_) => on.say("The service's settings could not be written"),
                    }
                });
                self.page.append(&tell);
            }
        }
        let change = gtk::Button::builder().label("Choose another folder").halign(gtk::Align::Start).margin_top(system::CLOSE).build();
        change.add_css_class("offer");
        let on = self.clone();
        change.connect_clicked(move |_| on.choose());
        self.page.append(&change);

        part("The service");
        let state = label(if env.is_some() { "Asking" } else { "Not set up on this laptop" }, "text");
        self.page.append(&state);
        if env.is_none() && client::have("erle") {
            // No key to copy, nothing to type: make the settings and start it.
            let begin = gtk::Button::builder().label("Set it up").halign(gtk::Align::Start).margin_top(system::CLOSE).build();
            begin.add_css_class("fill");
            let (on, file) = (self.clone(), env_file.clone());
            let root = root.as_ref().map(|r| r.display().to_string());
            begin.connect_clicked(move |_| match first_settings(&file, root.as_deref()) {
                Ok(()) => {
                    let started = std::process::Command::new("systemctl").args(["--user", "enable", "--now", "erle"]).status().is_ok_and(|s| s.success());
                    on.stale.set(false);
                    if !started {
                        on.say("The service could not be started from here");
                    }
                    on.setup_asking(10);
                }
                Err(why) => on.say(&why),
            });
            self.page.append(&begin);
        }
        if self.stale.get() {
            self.page.append(&label("Still running with the old settings", "meta"));
        }
        if let Some(service) = service() {
            let state = state.clone();
            glib::spawn_future_local(async move {
                for attempt in 0..times {
                    if attempt > 0 {
                        glib::timeout_future_seconds(1).await;
                    }
                    let service = service.clone();
                    let answer = gtk::gio::spawn_blocking(move || service.ask("/docs", &serde_json::json!({}))).await;
                    let (running, say) = match answer {
                        Ok(Ok(_)) => (true, "Running".to_string()),
                        Ok(Err(why)) if why == "Erle's service is not running" => (false, if attempt + 1 < times { "Starting".to_string() } else { "Not running".to_string() }),
                        Ok(Err(why)) => (true, format!("Running. {why}")),
                        Err(_) => (false, "Not running".to_string()),
                    };
                    state.set_label(&say);
                    if running {
                        break;
                    }
                }
            });
        }
        let restart = gtk::Button::builder().label("Restart the service").halign(gtk::Align::Start).build();
        restart.add_css_class("offer");
        let on = self.clone();
        restart.connect_clicked(move |_| on.restart());

        if let Some(env) = env {
            part("The editor");
            let row = gtk::Box::new(gtk::Orientation::Horizontal, system::INSIDE);
            let switch = gtk::Switch::builder().active(client::setting(&env, "ERLE_EDITOR").as_deref() == Some("1")).valign(gtk::Align::Center).build();
            row.append(&switch);
            let what = label("Sends the document to Anthropic when you press Edit", "text");
            what.set_hexpand(true);
            row.append(&what);
            self.page.append(&row);
            let on = self.clone();
            let back = Rc::new(Cell::new(false));
            switch.connect_state_set(move |switch, wanted| {
                if back.replace(false) {
                    return glib::Propagation::Proceed;
                }
                let written = std::fs::read_to_string(&env_file).and_then(|now| std::fs::write(&env_file, client::set(&now, "ERLE_EDITOR", wanted.then_some("1"))));
                if written.is_err() {
                    on.say("The service's settings could not be written");
                    // Put the switch back where the file still is.
                    back.set(true);
                    let switch = switch.clone();
                    glib::idle_add_local_once(move || switch.set_active(!wanted));
                    return glib::Propagation::Stop;
                }
                // It takes effect when the service starts again, so start it again.
                let on = on.clone();
                glib::idle_add_local_once(move || on.restart());
                glib::Propagation::Proceed
            });
        }
        if config().join("erle").join("env").exists() {
            restart.set_margin_top(system::GROUP);
            self.page.append(&restart);
        }
    }

    /// Start the service again and show Setup while it comes up.
    fn restart(self: &Rc<Self>) {
        let done = std::process::Command::new("systemctl").args(["--user", "restart", "erle"]).status().is_ok_and(|s| s.success());
        self.stale.set(!done);
        if done {
            self.setup_asking(10);
        } else {
            self.say("The service could not be restarted from here");
            self.setup();
        }
    }

    /// Ask for a name in the field on the left, for a document, one of a kind, or a new kind.
    fn name(&self, naming: Naming) {
        self.new.set_placeholder_text(Some(&match &naming {
            Naming::Document => "New document".to_string(),
            Naming::From(kind) => format!("New {}", kind.to_lowercase()),
            Naming::Kind => "New kind of document".to_string(),
        }));
        self.naming.replace(naming);
        self.new.grab_focus();
    }

    /// The name was typed: make what it is for, and open it.
    fn named(self: &Rc<Self>, name: &str) {
        let naming = self.naming.replace(Naming::Document);
        self.new.set_placeholder_text(Some("New document"));
        let when = erle_vault::clock();
        let made = match &naming {
            Naming::Kind if self.server().is_some() => {
                let made = self.server().expect("it was there").ask("/note/change", &serde_json::json!({"name": format!("Templates/Writing/{name}"), "text": "# \n", "who": "by hand"}));
                if let Err(trouble) = &made {
                    self.say(trouble);
                    return;
                }
                Some(Ok(()))
            }
            Naming::Kind => self.vault.borrow().as_ref().map(|v| v.adjust_by(&format!("Templates/Writing/{name}"), "# \n", &when, "by hand")),
            Naming::From(_) | Naming::Document if self.server().is_some() => {
                let template = if let Naming::From(kind) = &naming { Some(kind.clone()) } else { None };
                let made = self.server().expect("it was there").ask("/doc/new", &serde_json::json!({"name": name, "template": template}));
                if let Err(trouble) = &made {
                    self.say(trouble);
                    return;
                }
                Some(Ok(()))
            }
            Naming::From(kind) => self.vault.borrow().as_ref().map(|v| v.create(name, Some(kind), &when).map(|_| ())),
            Naming::Document => self.vault.borrow().as_ref().map(|v| v.create(name, None, &when).map(|_| ())),
        };
        match made {
            Some(Ok(())) => {
                self.new.set_text("");
                self.list();
                if naming == Naming::Kind {
                    self.list.unselect_all();
                    self.note(&format!("Templates/Writing/{name}"));
                } else {
                    let at = self.vault.borrow().as_ref().and_then(|v| v.documents().iter().position(|d| d == name));
                    self.list.select_row(at.and_then(|at| self.list.row_at_index(at as i32)).as_ref());
                }
            }
            Some(Err(trouble)) => self.say(&why(trouble)),
            None => self.say("Choose the folder first"),
        }
    }

    /// When the note of that name was last changed on disk.
    fn changed(&self, name: &str) -> Option<std::time::SystemTime> {
        let root = self.vault.borrow().as_ref().map(|v| v.root.clone())?;
        std::fs::metadata(root.join(format!("{name}.md"))).and_then(|m| m.modified()).ok()
    }

    /// Show the open document again if it was changed elsewhere: said into from the phone,
    /// or written in Obsidian. Not while a part is being written here.
    fn follow(self: &Rc<Self>) {
        let Some(name) = self.open.borrow().clone() else { return };
        let writing = gtk::prelude::RootExt::focus(&self.window).is_some_and(|f| f.is::<gtk::TextView>() || f.is::<gtk::Text>());
        if writing || self.changed(&name) == self.seen.get() {
            return;
        }
        if self.changed(&name).is_none() {
            // It was deleted or renamed elsewhere.
            self.clear();
            self.empty();
            self.list();
            return;
        }
        self.show(&name, self.selected());
    }

    /// Select the part `by` places on from the one selected, and bring it into view.
    fn go(&self, by: i32) {
        let Some(rows) = self.blocks.borrow().clone() else { return };
        let at = rows.selected_row().map_or(if by > 0 { 0 } else { self.ids.borrow().len() as i32 - 1 }, |r| r.index() + by);
        if let Some(row) = rows.row_at_index(at) {
            rows.select_row(Some(&row));
            row.grab_focus();
        }
    }

    /// Select the document `by` places on in the list.
    fn document(&self, by: i32) {
        let at = self.list.selected_row().map_or(0, |r| r.index() + by);
        if let Some(row) = self.list.row_at_index(at) {
            self.list.select_row(Some(&row));
        }
    }

    /// The open document and the part selected in it, or a word about what is missing.
    fn part(&self) -> Option<(Spine, BlockId)> {
        let name = self.open.borrow().clone()?;
        let doc = self.vault.borrow().as_ref().and_then(|v| v.open(&name).ok())?;
        match self.selected() {
            Some(id) => Some((doc, id)),
            None => {
                self.say("Select a part first");
                None
            }
        }
    }

    fn keys(&self, habit: Habit) {
        self.habit.set(habit);
        self.so_far.borrow_mut().clear();
        let kept = config().join("erle").join("keys");
        let _ = std::fs::create_dir_all(kept.parent().expect("it is in a folder")).and_then(|()| std::fs::write(kept, habit.name()));
        for (keys, act) in &self.shown_keys {
            keys.set_label(&keys::ACTIONS.iter().find(|a| a.act == *act).expect("it is an action").shown(habit));
        }
    }

    /// Do one thing, whether it was asked for by a key, in the actions bar or with a button.
    fn run(self: &Rc<Self>, act: Act) {
        match act {
            Act::Actions => self.actions(),
            Act::Speak => self.speak(),
            Act::Editor => self.read(),
            Act::Order => {
                self.ordering.set(!self.ordering.get());
                if self.ordering.get() { self.order.add_css_class("on") } else { self.order.remove_css_class("on") }
                let open = self.open.borrow().clone();
                if let Some(name) = open {
                    self.show(&name, self.selected());
                }
            }
            Act::Next => self.go(1),
            Act::Previous => self.go(-1),
            Act::NextDocument => self.document(1),
            Act::PreviousDocument => self.document(-1),
            Act::MoveUp | Act::MoveDown => {
                let Some((doc, id)) = self.part() else { return };
                if let Some(op) = view::step(&doc, id, act == Act::MoveUp) {
                    self.change(&op, Some(id));
                }
            }
            Act::Heading => {
                let Some((doc, id)) = self.part() else { return };
                if let Some(level) = doc.blocks().iter().find(|b| b.id == id).map(|b| b.level) {
                    self.change(&Op::Promote { id, level: view::next_level(level) }, Some(id));
                }
            }
            Act::Rewrite => {
                let Some((doc, _)) = self.part() else { return };
                let row = self.blocks.borrow().as_ref().and_then(gtk::ListBox::selected_row);
                if let Some(row) = row {
                    self.rewrite(&row, &doc);
                }
            }
            Act::Write => {
                let write = self.write.borrow().clone();
                if let Some(write) = write {
                    write.grab_focus();
                }
            }
            Act::Cut => {
                let Some((_, id)) = self.part() else { return };
                self.change(&Op::Cut { id }, None);
            }
            Act::Undo => self.change(&Op::Undo, self.selected()),
            Act::Accept | Act::KeepMine => {
                let offers = self.offers.borrow().clone();
                let button = if act == Act::Accept { offers.first().filter(|_| offers.len() > 1) } else { offers.last() };
                match button {
                    Some(button) => button.emit_clicked(),
                    None => self.say("Nothing is offered"),
                }
            }
            Act::NewDocument => self.name(Naming::Document),
            Act::NewKind => self.name(Naming::Kind),
            Act::Whose => {
                let open = self.open.borrow().clone();
                let doc = open.and_then(|name| self.vault.borrow().as_ref().and_then(|v| v.open(&name).ok()));
                if let Some(doc) = doc {
                    let [(_, said), (_, repaired), (_, edited), (_, hand)] = doc.whose();
                    self.say(&format!("{} said · {hand} by hand · {edited} the editor’s · 0 anyone else’s", said + repaired));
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
        let search = gtk::SearchEntry::builder().placeholder_text("What do you want to do?").build();
        search.add_css_class("ask");
        let found = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).build();
        found.add_css_class("actions");
        let scroll = gtk::ScrolledWindow::builder().child(&found).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).max_content_height(system::ROW * 9).build();
        let all = gtk::Box::new(gtk::Orientation::Vertical, 0);
        all.append(&search);
        all.append(&scroll);
        let dialog = adw::Dialog::builder().child(&all).content_width(system::COLUMN - system::PART * 2).build();
        dialog.add_css_class("palette");

        let shown: Rc<RefCell<Vec<Pick>>> = Rc::default();
        let habit = self.habit.get();
        let kinds = self.vault.borrow().as_ref().map(Vault::templates).unwrap_or_default();
        let notes = self.notes.borrow().clone();
        let fill = {
            let (found, shown) = (found.clone(), shown.clone());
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
                for action in keys::matching(typed) {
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
        search.connect_search_changed(move |search| fill(&search.text()));

        let run = {
            let (on, dialog, shown) = (self.clone(), dialog.clone(), shown.clone());
            move |at: i32| {
                let pick = usize::try_from(at).ok().and_then(|at| shown.borrow().get(at).cloned());
                dialog.close();
                match pick {
                    Some(Pick::Act(act)) => on.run(act),
                    Some(Pick::From(kind)) => on.name(Naming::From(kind)),
                    Some(Pick::Note(note)) => {
                        on.list.unselect_all();
                        on.note(&note);
                    }
                    None => {}
                }
            }
        };
        let (pick, list) = (run.clone(), found.clone());
        search.connect_activate(move |_| pick(list.selected_row().map_or(0, |r| r.index())));
        found.connect_row_activated(move |_, row| run(row.index()));
        // Down and Up walk the list while the words are still being typed.
        let arrows = gtk::EventControllerKey::new();
        arrows.set_propagation_phase(gtk::PropagationPhase::Capture);
        let list = found.clone();
        arrows.connect_key_pressed(move |_, key, _, _| {
            let by = match key { gdk::Key::Down => 1, gdk::Key::Up => -1, _ => return glib::Propagation::Proceed };
            let at = list.selected_row().map_or(0, |r| r.index() + by);
            if let Some(row) = list.row_at_index(at) {
                list.select_row(Some(&row));
            }
            glib::Propagation::Stop
        });
        search.add_controller(arrows);
        dialog.present(Some(&self.window));
        search.grab_focus();
    }

    /// Put a block's words in a field where it stands. Ctrl+Enter keeps what is written, as
    /// written by hand. Escape leaves it as it was.
    fn rewrite(self: &Rc<Self>, row: &gtk::ListBoxRow, doc: &Spine) {
        let Some(id) = usize::try_from(row.index()).ok().and_then(|at| self.ids.borrow().get(at).copied()) else { return };
        let Some(block) = doc.blocks().iter().find(|b| b.id == id) else { return };
        let field = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).build();
        field.buffer().set_text(&block.text);
        let was = block.text.clone();
        let keys = gtk::EventControllerKey::new();
        let (on, of) = (self.clone(), field.clone());
        keys.connect_key_pressed(move |_, key, _, held| {
            if key == gdk::Key::Escape {
                let open = on.open.borrow().clone();
                if let Some(name) = open {
                    on.show(&name, Some(id));
                }
                return glib::Propagation::Stop;
            }
            if matches!(key, gdk::Key::Return | gdk::Key::KP_Enter) && held.contains(gdk::ModifierType::CONTROL_MASK) {
                let buffer = of.buffer();
                let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).trim().to_string();
                on.reworked(id, &was, text);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        field.add_controller(keys);
        row.set_child(Some(&field));
        field.grab_focus();
    }

    /// Keep a rewrite of the part that read `was` when it was opened. The note may have changed
    /// since, here or elsewhere. Nothing that changed is written over: the part is found by
    /// what it read, and if it reads so no longer the rewrite is added beside it.
    fn reworked(self: &Rc<Self>, id: BlockId, was: &str, text: String) {
        let Some(name) = self.open.borrow().clone() else { return };
        let op = Op::Rework { id, text, kind: Kind::Hand };
        // The same rule whoever writes: the service while it answers, the folder otherwise.
        let beside = match self.server() {
            Some(service) => service
                .ask("/doc/change", &serde_json::json!({"name": name, "change": erle_vault::asked(&op), "was": was}))
                .map(|done| done["beside"].as_bool().unwrap_or(false)),
            None => match self.vault.borrow().as_ref().map(|v| v.change_as_seen(&name, &op, was, &erle_vault::clock())) {
                Some(Ok((_, beside))) => Ok(beside),
                Some(Err(trouble)) => Err(why(trouble)),
                None => return,
            },
        };
        match beside {
            Ok(true) => self.say("That part had changed. Yours is beside it"),
            Ok(false) => {}
            Err(trouble) => self.say(&trouble),
        }
        self.show(&name, Some(id));
    }

    fn welcome(self: &Rc<Self>) {
        self.clear();
        self.empty();
        let hello = label("Where are your notes?", "welcome");
                self.page.append(&hello);
        let choose = gtk::Button::builder().label("Choose the folder").halign(gtk::Align::Start).build();
        choose.add_css_class("fill");
        let ui = self.clone();
        choose.connect_clicked(move |_| ui.choose());
        self.page.append(&choose);
    }

    /// Ask where the notes are, and remember it.
    fn choose(self: &Rc<Self>) {
        let then = self.clone();
        gtk::FileDialog::builder().title("Your notes").build().select_folder(Some(&self.window), gtk::gio::Cancellable::NONE, move |picked| {
            if let Some(root) = picked.ok().and_then(|f| f.path()) {
                let kept = view::remembered(&config());
                let saved = std::fs::create_dir_all(kept.parent().expect("it is in a folder")).and_then(|()| std::fs::write(&kept, root.display().to_string()));
                if saved.is_err() {
                    then.say("The folder will be asked for again next time");
                }
                then.folder(root);
            }
        });
    }

    fn folder(self: &Rc<Self>, root: PathBuf) {
        self.vault.replace(Some(Vault { root }));
        self.list();
        match self.list.row_at_index(0) {
            Some(first) => self.list.select_row(Some(&first)),
            None => {
                self.clear();
                self.empty();
                self.new.grab_focus();
            }
        }
    }
}

fn build(app: &adw::Application) {
    let css = gtk::CssProvider::new();
    let style = adw::StyleManager::default();
    css.load_from_string(&system::css(style.is_dark()));
    gtk::style_context_add_provider_for_display(&gtk::gdk::Display::default().expect("a display"), &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    style.connect_dark_notify(move |style| css.load_from_string(&system::css(style.is_dark())));

    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Single).build();
    let new = gtk::Entry::builder().placeholder_text("New document").build();
    new.add_css_class("new");
    let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
    side.add_css_class("sidebar");
    let over = |text: &str| {
        let label = gtk::Label::builder().label(text).xalign(0.0).build();
        label.add_css_class("over");
        label
    };
    let outline = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build();
    outline.add_css_class("outline");
    let lists = gtk::Box::new(gtk::Orientation::Vertical, 0);
    lists.append(&over("Documents"));
    lists.append(&list);
    lists.append(&over("In this document"));
    lists.append(&outline);
    side.append(&gtk::ScrolledWindow::builder().child(&lists).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build());
    side.append(&new);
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
    // The bar: the three steps and everything else, each with its keys. It floats over the page.
    let tools = gtk::Box::new(gtk::Orientation::Horizontal, system::JOINED);
    tools.set_sensitive(false);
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
    let speak = tool(&tools, "Speak", Act::Speak);
    let order = tool(&tools, "Order", Act::Order);
    let editor = tool(&tools, "Edit", Act::Editor);
    let float = gtk::Box::new(gtk::Orientation::Horizontal, system::JOINED);
    float.add_css_class("floatbar");
    float.set_halign(gtk::Align::Center);
    float.append(&tools);
    let bar = tool(&float, "Actions", Act::Actions);
    let low = gtk::Box::new(gtk::Orientation::Vertical, system::CLOSE);
    low.set_valign(gtk::Align::End);
    low.set_halign(gtk::Align::Center);
    low.set_margin_bottom(system::GROUP);
    low.append(&foot);
    low.append(&float);
    let body = gtk::Overlay::new();
    body.add_css_class("sheet");
    body.set_child(Some(&scroll));
    body.add_overlay(&low);
    let head = adw::HeaderBar::builder().title_widget(&gtk::Label::new(None)).build();
    let main = adw::ToolbarView::new();
    main.add_top_bar(&head);
    main.set_content(Some(&body));

    let split = adw::NavigationSplitView::new();
    split.set_sidebar(Some(&adw::NavigationPage::new(&side_bar, "Documents")));
    split.set_content(Some(&adw::NavigationPage::new(&main, "Document")));
    split.set_min_sidebar_width(f64::from(system::LIST));
    split.set_max_sidebar_width(f64::from(system::LIST));
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&split));
    let window = adw::ApplicationWindow::builder().application(app).title("Erle").default_width(system::WIDE).default_height(system::TALL).content(&toasts).build();

    let ui = Rc::new(Ui { window, toasts, list, page, blocks: RefCell::new(None), ids: RefCell::new(Vec::new()), foot, tools, shown_keys, stale: Cell::new(false), vault: RefCell::new(None), open: RefCell::new(None), kept: RefCell::new(HashSet::new()), checker: RefCell::default(), editing: RefCell::new(Vec::new()), recording: RefCell::new(None), speak, new: new.clone(), write: RefCell::new(None), outline, outlined: RefCell::new(Vec::new()), bar, habit: Cell::new(Habit::VsCode), so_far: RefCell::new(Vec::new()), offers: RefCell::new(Vec::new()), notes: RefCell::new(Vec::new()), naming: RefCell::new(Naming::Document), ordering: Cell::new(false), order, seen: Cell::new(None) });
    ui.keys(Habit::named(&std::fs::read_to_string(config().join("erle").join("keys")).unwrap_or_default()));

    let on = ui.clone();
    ui.list.connect_row_selected(move |_, row| {
        if let Some(name) = row.and_then(|r| r.child()).and_then(|c| c.downcast::<gtk::Label>().ok()).map(|l| l.label().to_string()) {
            on.editing.borrow_mut().clear();
            on.show(&name, None);
        }
    });
    let on = ui.clone();
    new.connect_activate(move |entry| {
        let name = entry.text().trim().to_string();
        if !name.is_empty() {
            on.named(&name);
        }
    });

    for (button, act) in [(&ui.speak, Act::Speak), (&ui.order, Act::Order), (&editor, Act::Editor), (&ui.bar, Act::Actions)] {
        let on = ui.clone();
        button.connect_clicked(move |_| on.run(act));
    }

    // A heading in the list on the left goes to it in the document.
    let on = ui.clone();
    ui.outline.connect_row_activated(move |_, row| {
        let id = usize::try_from(row.index()).ok().and_then(|at| on.outlined.borrow().get(at).copied());
        let at = id.and_then(|id| on.ids.borrow().iter().position(|b| *b == id));
        let rows = on.blocks.borrow().clone();
        if let (Some(at), Some(rows)) = (at, rows) {
            if let Some(row) = rows.row_at_index(at as i32) {
                rows.select_row(Some(&row));
                row.grab_focus();
            }
        }
    });

    // The keyboard, in the habit chosen. A press that is nobody's is left for the window.
    let keyboard = gtk::EventControllerKey::new();
    keyboard.set_propagation_phase(gtk::PropagationPhase::Capture);
    let on = ui.clone();
    keyboard.connect_key_pressed(move |_, key, _, held| {
        if matches!(key, gdk::Key::Shift_L | gdk::Key::Shift_R | gdk::Key::Control_L | gdk::Key::Control_R | gdk::Key::Alt_L | gdk::Key::Alt_R | gdk::Key::Super_L | gdk::Key::Super_R) {
            return glib::Propagation::Proceed;
        }
        let focus = gtk::prelude::RootExt::focus(&on.window);
        let writing = focus.is_some_and(|f| f.is::<gtk::TextView>() || f.is::<gtk::Text>());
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
        }
    });
    let on = Rc::downgrade(&ui);
    glib::timeout_add_seconds_local(2, move || match on.upgrade() {
        Some(on) => {
            on.follow();
            glib::ControlFlow::Continue
        }
        None => glib::ControlFlow::Break,
    });

    let asked = std::env::args().skip_while(|a| a != "--folder").nth(1).or_else(|| std::env::var("ERLE_FOLDER").ok());
    match view::folder(asked, &config()) {
        Some(root) => ui.folder(root),
        None => ui.welcome(),
    }
    ui.window.present();
}

/// The service's first settings: a key of its own making, and the folder. Readable by the
/// writer alone, and never written over.
fn first_settings(file: &std::path::Path, folder: Option<&str>) -> Result<(), String> {
    use std::io::Write;
    let made = std::process::Command::new("erle").arg("key").output().map_err(|_| "Erle's service is not installed".to_string())?;
    let key = String::from_utf8_lossy(&made.stdout).trim().to_string();
    if !made.status.success() || key.len() < 20 {
        return Err("A key could not be made".into());
    }
    let mut env = client::set("", "ERLE_KEY", Some(&key));
    if let Some(folder) = folder {
        env = client::set(&env, "ERLE_FOLDER", Some(folder));
    }
    std::fs::create_dir_all(file.parent().expect("it is in a folder")).map_err(|_| "The settings could not be written".to_string())?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(file).and_then(|mut f| f.write_all(env.as_bytes())).map_err(|_| "The settings could not be written".to_string())
}

/// `erle-app say`, for a keyboard shortcut of the desktop's: the first press starts listening,
/// the second stops and has what was said typed where the cursor is. No window.
fn say() -> Result<(), String> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let (wav, pid) = (runtime.join("erle-say.wav"), runtime.join("erle-say.pid"));
    if let Ok(running) = std::fs::read_to_string(&pid) {
        let _ = std::fs::remove_file(&pid);
        let stopped = std::process::Command::new("kill").args(["-INT", running.trim()]).status().is_ok_and(|s| s.success());
        if stopped {
            // The recorder writes the end of the file as it stops.
            std::thread::sleep(std::time::Duration::from_millis(400));
            let service = service().ok_or("Erle's service is not set up on this laptop")?;
            let typed = service.type_it(&wav).map(|_| ());
            let _ = std::fs::remove_file(&wav);
            return typed;
        }
        // It was not running any more: this press starts anew.
    }
    let (program, args) = client::recorder(client::have, &wav).ok_or("No recorder was found: install pipewire, alsa-utils or ffmpeg")?;
    let child = std::process::Command::new(program).args(args).spawn().map_err(|_| "The microphone could not be opened".to_string())?;
    std::fs::write(&pid, child.id().to_string()).map_err(|_| "Nothing could be recorded".to_string())
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("say") {
        if let Err(why) = say() {
            eprintln!("{why}");
            let _ = std::process::Command::new("notify-send").args(["Erle", &why]).status();
            std::process::exit(1);
        }
        return;
    }
    let app = adw::Application::builder().application_id("no.michelli.Erle").flags(gtk::gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(build);
    // The folder is read from the arguments by hand, so GTK is given none.
    app.run_with_args::<&str>(&[]);
}
