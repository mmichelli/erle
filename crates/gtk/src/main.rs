//! Erle on a Linux laptop. A native window over the folder: the documents in it, each as it
//! stands, and whose words it is. It reads and changes the notes through the same rules the
//! service uses, so it works whether or not the service is running.
//!
//! It says little. A document is shown as a document. The one line under it says how long it is
//! and whether any of it came from the editor.
mod client;
mod view;

use adw::prelude::*;
use client::{Service, Suggestion};
use erle_core::check::{self, Found};
use erle_core::names::Table;
use erle_core::spine::{BlockId, Kind, Op, Spine};
use gtk::{gdk, glib};
use std::collections::HashSet;
use erle_vault::{Trouble, Vault};
use std::cell::RefCell;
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
        self.foot.append(&label(&format!("“{about}”"), "meta"));
        for (pick, offer) in first.offers.iter().take(3).enumerate() {
            let button = gtk::Button::builder().label(offer).build();
            button.add_css_class("offer");
            let (on, text, first) = (self.clone(), text.clone(), first.clone());
            // The writer chose it, so it is the writer's: by hand.
            button.connect_clicked(move |_| on.change(&Op::Rework { id, text: check::accept(&text, &first, pick), kind: Kind::Hand }, Some(id)));
            self.foot.append(&button);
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
        }
        let keep = gtk::Button::builder().label("Keep mine").build();
        keep.add_css_class("offer");
        let on = self.clone();
        keep.connect_clicked(move |_| next(&on));
        self.foot.append(&keep);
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
        hello.set_margin_top(96);
        self.page.append(&hello);
        let help = label("Erle keeps documents as plain notes in a folder of yours. An Obsidian vault works.", "meta");
        help.set_margin_top(12);
        help.set_margin_bottom(32);
        self.page.append(&help);
        let choose = gtk::Button::builder().label("Choose the folder").halign(gtk::Align::Start).build();
        choose.add_css_class("fill");
        let ui = self.clone();
        choose.connect_clicked(move |_| {
            let then = ui.clone();
            gtk::FileDialog::builder().title("Your notes").build().select_folder(Some(&ui.window), gtk::gio::Cancellable::NONE, move |picked| {
                if let Some(root) = picked.ok().and_then(|f| f.path()) {
                    let kept = view::remembered(&config());
                    let saved = std::fs::create_dir_all(kept.parent().expect("it is in a folder")).and_then(|()| std::fs::write(&kept, root.display().to_string()));
                    if saved.is_err() {
                        then.say("The folder will be asked for again next time");
                    }
                    then.folder(root);
                }
            });
        });
        self.page.append(&choose);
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
    css.load_from_string(&view::css(style.is_dark()));
    gtk::style_context_add_provider_for_display(&gtk::gdk::Display::default().expect("a display"), &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    style.connect_dark_notify(move |style| css.load_from_string(&view::css(style.is_dark())));

    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Single).vexpand(true).build();
    let new = gtk::Entry::builder().placeholder_text("New document").build();
    new.add_css_class("new");
    let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
    side.add_css_class("sidebar");
    side.append(&gtk::ScrolledWindow::builder().child(&list).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build());
    side.append(&new);
    let side_bar = adw::ToolbarView::new();
    side_bar.add_top_bar(&adw::HeaderBar::builder().title_widget(&adw::WindowTitle::new("Erle", "")).build());
    side_bar.set_content(Some(&side));

    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.add_css_class("page");
    let column = adw::Clamp::builder().maximum_size(720).child(&page).build();
    let scroll = gtk::ScrolledWindow::builder().child(&column).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build();
    scroll.add_css_class("sheet");
    let foot = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    foot.add_css_class("foot");
    let tools = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    tools.set_sensitive(false);
    let tool = |name: &str, tip: &str| {
        let button = gtk::Button::builder().label(name).tooltip_text(tip).build();
        tools.append(&button);
        button
    };
    let speak = tool("Speak", "Say something into this document. Press again to stop");
    let editor = tool("Editor", "Have your copy editor read this document");
    let (up, down) = (tool("Up", "Move the selected part up"), tool("Down", "Move the selected part down"));
    let heading = tool("Heading", "Make the selected part a heading, a smaller one, or text again");
    let cut = tool("Cut", "Take the selected part out");
    let undo = tool("Undo", "Take back Erle's last change");
    let head = adw::HeaderBar::builder().title_widget(&adw::WindowTitle::new("", "")).build();
    head.pack_end(&tools);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.add_css_class("sheet");
    body.append(&scroll);
    body.append(&foot);
    let main = adw::ToolbarView::new();
    main.add_top_bar(&head);
    main.set_content(Some(&body));

    let split = adw::NavigationSplitView::new();
    split.set_sidebar(Some(&adw::NavigationPage::new(&side_bar, "Documents")));
    split.set_content(Some(&adw::NavigationPage::new(&main, "Document")));
    split.set_min_sidebar_width(220.0);
    split.set_max_sidebar_width(280.0);
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&split));
    let window = adw::ApplicationWindow::builder().application(app).title("Erle").default_width(1100).default_height(760).content(&toasts).build();

    let ui = Rc::new(Ui { window, toasts, list, page, blocks: RefCell::new(None), ids: RefCell::new(Vec::new()), foot, tools, vault: RefCell::new(None), open: RefCell::new(None), kept: RefCell::new(HashSet::new()), editing: RefCell::new(Vec::new()), recording: RefCell::new(None), speak });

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

    let on = ui.clone();
    ui.speak.connect_clicked(move |_| on.speak());
    let on = ui.clone();
    editor.connect_clicked(move |_| on.read());
    let on = ui.clone();
    undo.connect_clicked(move |_| on.change(&Op::Undo, on.selected()));
    let on = ui.clone();
    cut.connect_clicked(move |_| match on.selected() {
        Some(id) => on.change(&Op::Cut { id }, None),
        None => on.say("Select a part first"),
    });
    let on = ui.clone();
    heading.connect_clicked(move |_| {
        let (Some(id), Some(name)) = (on.selected(), on.open.borrow().clone()) else { return on.say("Select a part first") };
        let level = on.vault.borrow().as_ref().and_then(|v| v.open(&name).ok()).and_then(|d| d.blocks().iter().find(|b| b.id == id).map(|b| b.level));
        if let Some(level) = level {
            on.change(&Op::Promote { id, level: view::next_level(level) }, Some(id));
        }
    });
    for (button, is_up) in [(up, true), (down, false)] {
        let on = ui.clone();
        button.connect_clicked(move |_| {
            let (Some(id), Some(name)) = (on.selected(), on.open.borrow().clone()) else { return on.say("Select a part first") };
            let op = on.vault.borrow().as_ref().and_then(|v| v.open(&name).ok()).and_then(|d| view::step(&d, id, is_up));
            if let Some(op) = op {
                on.change(&op, Some(id));
            }
        });
    }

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
