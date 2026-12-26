//! Erle on a Linux laptop. A native window over the folder: the documents in it, each as it
//! stands, and whose words it is. It reads and changes the notes through the same rules the
//! service uses, so it works whether or not the service is running.
//!
//! It says little. A document is shown as a document. The one line under it says how long it is
//! and whether any of it came from the editor.
mod view;

use adw::prelude::*;
use erle_core::spine::Op;
use erle_vault::{Trouble, Vault};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

struct Ui {
    window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    list: gtk::ListBox,
    page: gtk::Box,
    foot: gtk::Label,
    undo: gtk::Button,
    vault: RefCell<Option<Vault>>,
    open: RefCell<Option<String>>,
}

fn config() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"))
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

    /// One document, as it stands in the folder now.
    fn show(&self, name: &str) {
        self.clear();
        let opened = self.vault.borrow().as_ref().map(|v| v.open(name));
        let Some(Ok(doc)) = opened else {
            self.open.replace(None);
            self.foot.set_label("");
            self.undo.set_sensitive(false);
            return;
        };
        self.page.append(&label(name, "title"));
        for block in doc.blocks().iter().filter(|b| doc.properties() != Some(b.id)) {
            self.page.append(&label(&block.text, view::style(block)));
        }
        self.foot.set_label(&view::whose(&doc));
        self.undo.set_sensitive(true);
        self.open.replace(Some(name.to_string()));
    }

    fn welcome(self: &Rc<Self>) {
        self.clear();
        self.foot.set_label("");
        self.undo.set_sensitive(false);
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
    let foot = gtk::Label::builder().xalign(0.0).build();
    foot.add_css_class("meta");
    foot.add_css_class("foot");
    let undo = gtk::Button::builder().label("Undo").sensitive(false).tooltip_text("Take back Erle's last change").build();
    let head = adw::HeaderBar::builder().title_widget(&adw::WindowTitle::new("", "")).build();
    head.pack_end(&undo);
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

    let ui = Rc::new(Ui { window, toasts, list, page, foot, undo, vault: RefCell::new(None), open: RefCell::new(None) });

    let on = ui.clone();
    ui.list.connect_row_selected(move |_, row| {
        if let Some(name) = row.and_then(|r| r.child()).and_then(|c| c.downcast::<gtk::Label>().ok()).map(|l| l.label().to_string()) {
            on.show(&name);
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
    ui.undo.connect_clicked(move |_| {
        let Some(name) = on.open.borrow().clone() else { return };
        let done = on.vault.borrow().as_ref().map(|v| v.change(&name, &Op::Undo, &erle_vault::clock()));
        if let Some(Err(trouble)) = done {
            on.say(&why(trouble));
        }
        on.show(&name);
    });

    // What was changed in Obsidian, or said from the phone, is there when the window is looked at again.
    let on = ui.clone();
    ui.window.connect_is_active_notify(move |window| {
        let open = on.open.borrow().clone();
        if let (true, Some(name)) = (window.is_active(), open) {
            on.show(&name);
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
