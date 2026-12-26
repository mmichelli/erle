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
        for name in vault.documents() {
            self.list.append(&gtk::Label::builder().label(&name).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build());
        }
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
    }

    /// What the checks find in a block, less what the writer said to keep.
    fn found(&self, names: &Table, text: &str) -> Vec<Found> {
        check::check(text, names).into_iter().filter(|f| !self.kept.borrow().contains(&view::about(text, f))).collect()
    }

    /// The block that is selected, if one is.
    fn selected(&self) -> Option<BlockId> {
        let row = self.blocks.borrow().as_ref()?.selected_row()?;
        self.ids.borrow().get(usize::try_from(row.index()).ok()?).copied()
    }

    /// Ask for one change to the open document, say why if it is refused, and show what stands.
    fn change(self: &Rc<Self>, op: &Op, then: Option<BlockId>) {
        let Some(name) = self.open.borrow().clone() else { return };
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
        let label = |text: &str, class: &str| {
            let label = label(text, class);
            label.set_wrap(false);
            label
        };
        self.foot.append(&label(&view::whose(doc), "meta"));
        // While the editor's suggestions are being answered, the checks wait.
        let suggested = self.editing.borrow().first().cloned();
        if let Some(first) = suggested {
            return self.suggestion(doc, first);
        }
        let (line, good) = view::found_line(found.len());
        let checks = label(&format!("·  {line}"), "meta");
        if good {
            checks.add_css_class("good");
        }
        self.foot.append(&checks);
        let Some((id, first)) = found.into_iter().next() else { return };
        let Some(text) = doc.blocks().iter().find(|b| b.id == id).map(|b| b.text.clone()) else { return };
        let about = view::about(&text, &first);
        let gap = gtk::Box::builder().hexpand(true).build();
        self.foot.append(&gap);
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
        let actions = keys::ACTIONS.iter().find(|a| a.act == Act::Actions).expect("it is an action");
        self.bar.set_label(&format!("Actions    {}", actions.shown(habit)));
    }

    /// Do one thing, whether it was asked for by a key, in the actions bar or with a button.
    fn run(self: &Rc<Self>, act: Act) {
        match act {
            Act::Actions => self.actions(),
            Act::Speak => self.speak(),
            Act::Editor => self.read(),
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
            Act::NewDocument => {
                self.new.grab_focus();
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

        let shown: Rc<RefCell<Vec<Act>>> = Rc::default();
        let habit = self.habit.get();
        let fill = {
            let (found, shown) = (found.clone(), shown.clone());
            move |typed: &str| {
                while let Some(row) = found.row_at_index(0) {
                    found.remove(&row);
                }
                shown.borrow_mut().clear();
                for action in keys::matching(typed) {
                    let row = gtk::Box::new(gtk::Orientation::Horizontal, system::APART);
                    row.append(&gtk::Label::builder().label(action.name).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build());
                    let keys = gtk::Label::new(Some(&action.shown(habit)));
                    keys.add_css_class("keys");
                    row.append(&keys);
                    found.append(&row);
                    shown.borrow_mut().push(action.act);
                }
                found.select_row(found.row_at_index(0).as_ref());
            }
        };
        fill("");
        search.connect_search_changed(move |search| fill(&search.text()));

        let run = {
            let (on, dialog, shown) = (self.clone(), dialog.clone(), shown.clone());
            move |at: i32| {
                let act = usize::try_from(at).ok().and_then(|at| shown.borrow().get(at).copied());
                dialog.close();
                if let Some(act) = act {
                    on.run(act);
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
                on.change(&Op::Rework { id, text, kind: Kind::Hand }, Some(id));
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        field.add_controller(keys);
        row.set_child(Some(&field));
        field.grab_focus();
        self.say("Ctrl+Enter keeps it. Escape leaves it as it was.");
    }

    fn welcome(self: &Rc<Self>) {
        self.clear();
        self.empty();
        let hello = label("Where are your notes?", "welcome");
                self.page.append(&hello);
        let help = label("Erle keeps documents as plain notes in a folder of yours. An Obsidian vault works.", "meta");
        help.set_margin_top(system::INSIDE);
        help.set_margin_bottom(system::PART);
        self.page.append(&help);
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
                self.page.append(&label("Nothing here yet", "title"));
                self.page.append(&label("Name a document on the left, or speak into one from your phone.", "meta"));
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
    // The foot is set in the same column as the document, so they share one left edge.
    let foot = gtk::Box::new(gtk::Orientation::Horizontal, system::CLOSE);
    foot.add_css_class("foot");
    let foot_column = adw::Clamp::builder().maximum_size(system::COLUMN + 2 * (system::SIDE + system::MARGIN)).tightening_threshold(system::COLUMN + 2 * (system::SIDE + system::MARGIN)).child(&foot).build();
    foot_column.add_css_class("footband");
    let tools = gtk::Box::new(gtk::Orientation::Horizontal, system::CLOSE);
    tools.set_sensitive(false);
    let tool = |name: &str, tip: &str| {
        let button = gtk::Button::builder().label(name).tooltip_text(tip).build();
        tools.append(&button);
        button
    };
    let speak = tool("Speak", "Say something into this document. Press again to stop");
    let editor = tool("Editor", "Have your copy editor read this document");
    let bar = gtk::Button::builder().label("Actions").tooltip_text("Everything Erle can do, by name").build();
    bar.add_css_class("bar");
    let head = adw::HeaderBar::builder().title_widget(&bar).build();
    head.pack_end(&tools);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.add_css_class("sheet");
    body.append(&scroll);
    body.append(&foot_column);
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

    let ui = Rc::new(Ui { window, toasts, list, page, blocks: RefCell::new(None), ids: RefCell::new(Vec::new()), foot, tools, vault: RefCell::new(None), open: RefCell::new(None), kept: RefCell::new(HashSet::new()), editing: RefCell::new(Vec::new()), recording: RefCell::new(None), speak, new: new.clone(), write: RefCell::new(None), outline, outlined: RefCell::new(Vec::new()), bar, habit: Cell::new(Habit::VsCode), so_far: RefCell::new(Vec::new()), offers: RefCell::new(Vec::new()) });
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
        let made = on.vault.borrow().as_ref().map(|v| v.create(&name, None, &erle_vault::clock()));
        match made {
            Some(Ok(_)) => {
                entry.set_text("");
                on.list();
                let at = on.vault.borrow().as_ref().and_then(|v| v.documents().iter().position(|d| *d == name));
                if let Some(row) = at.and_then(|at| on.list.row_at_index(at as i32)) {
                    on.list.select_row(Some(&row));
                }
            }
            Some(Err(trouble)) => on.say(&why(trouble)),
            None => on.say("Choose the folder first"),
        }
    });

    for (button, act) in [(&ui.speak, Act::Speak), (&editor, Act::Editor), (&ui.bar, Act::Actions)] {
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

    // What was changed in Obsidian, or said from the phone, is there when the window is looked
    // at again. Not while a part is being written, which would throw the writing away.
    let on = ui.clone();
    ui.window.connect_is_active_notify(move |window| {
        let open = on.open.borrow().clone();
        let writing = gtk::prelude::RootExt::focus(window).is_some_and(|f| f.is::<gtk::TextView>() || f.is::<gtk::Text>());
        if let (true, false, Some(name)) = (window.is_active(), writing, open) {
            on.show(&name, on.selected());
        }
    });

    let asked = std::env::args().skip_while(|a| a != "--folder").nth(1).or_else(|| std::env::var("ERLE_FOLDER").ok());
    match view::folder(asked, &config()) {
        Some(root) => ui.folder(root),
        None => ui.welcome(),
    }
    ui.window.present();
}

fn main() {
    let app = adw::Application::builder().application_id("no.michelli.Erle").flags(gtk::gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(build);
    // The folder is read from the arguments by hand, so GTK is given none.
    app.run_with_args::<&str>(&[]);
}
