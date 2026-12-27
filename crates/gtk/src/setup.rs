//! Setup: where the notes are, and whether this computer is the server or another one is. It
//! helps with the one that was picked. Each thing is a row: its name, how it stands, and the one
//! thing to do about it.
use crate::client::{self, Service};
use crate::tree::number;
use crate::{config, first_settings, service, system, Ui};
use adw::prelude::*;
use erle_core::words;
use gtk::glib;
use serde_json::{json, Value};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

/// More notes than this on either side, and it is asked before the two folders become one.
const LOADS: u64 = 500;
const UNWRITTEN: &str = "Couldn't save your settings";

/// What was typed or pasted in a field, on one line: it becomes a line of the settings file.
fn line(typed: &str) -> String {
    typed.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_string()
}

/// An invitation, as the address and the key in it.
fn invited(pasted: &str) -> Option<(String, String)> {
    // What stands before an @ would be shown as if it were the address.
    if pasted.trim().contains(|c: char| c.is_whitespace() || "@?#\\".contains(c)) {
        return None;
    }
    let (address, key) = pasted.trim().strip_prefix("erle://")?.trim_end_matches('/').split_once('/')?;
    let whole = !address.is_empty() && !key.is_empty() && !key.contains('/');
    whole.then(|| (address.to_string(), key.to_string()))
}

/// The question, if there are loads of notes.
fn question(counts: &Value) -> Option<String> {
    let of = |side: &str| counts[side].as_u64().unwrap_or(0);
    let (here, there) = (of("here"), of("there"));
    let said = |n: u64| number(usize::try_from(n).unwrap_or(usize::MAX));
    (here.max(there) > LOADS).then(|| match (here, there) {
        (0, _) => format!("Copy {} notes to this computer?", said(there)),
        (_, 0) => format!("Copy {} notes to the other computer?", said(here)),
        _ => format!("Sync {} notes here with {} there?", said(here), said(there)),
    })
}

/// How it is with the server, in words for the writer. An older service sends only the state.
fn standing(now: &Value) -> String {
    now["say"].as_str().map_or_else(|| words::standing(now["state"].as_str().unwrap_or_default()), String::from)
}

/// Which model reads and where it is, or that none does.
fn editor(answer: &Value) -> String {
    let about = &answer["editor"];
    about["model"].as_str().map_or("Off".into(), |model| format!("{model} on {}", about["at"].as_str().unwrap_or_default()))
}

/// A folder as people write it: `~` for their own.
fn short(folder: &str, home: &str) -> String {
    let rest = folder.strip_prefix(home).filter(|rest| !home.is_empty() && (rest.is_empty() || rest.starts_with('/')));
    rest.map_or_else(|| folder.to_string(), |rest| format!("~{rest}"))
}

fn env_file() -> PathBuf {
    config().join("erle").join("env")
}

/// Change these in the service's settings, as the file is now and not as it was when the page
/// was drawn.
fn write(changes: &[(&str, Option<&str>)]) -> bool {
    let changed = |env: String| changes.iter().fold(env, |env, (name, value)| client::set(&env, name, *value));
    std::fs::read_to_string(env_file()).and_then(|env| std::fs::write(env_file(), changed(env))).is_ok()
}

/// Ask the service without the window waiting for it.
async fn ask(service: &Service, path: &'static str, body: Value) -> Result<Value, String> {
    let service = service.clone();
    gtk::gio::spawn_blocking(move || service.ask(path, &body)).await.unwrap_or_else(|_| Err("Erle isn't answering".into()))
}

/// Nothing in Setup is for copying, and words that can be selected take the focus.
fn label(text: &str, class: &str) -> gtk::Label {
    let label = crate::label(text, class);
    label.set_selectable(false);
    label
}

fn offer(text: &str) -> gtk::Button {
    let button = gtk::Button::builder().label(text).valign(gtk::Align::Center).build();
    button.add_css_class("offer");
    button
}

/// One thing: its name, how it stands under it, and what can be done about it beside it.
/// Gives back how it stands, which may change while it is looked at.
fn row(group: &gtk::Box, name: &str, stands: &str, does: Option<&gtk::Button>) -> gtk::Label {
    let state = label(stands, "meta");
    let words = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).valign(gtk::Align::Center).build();
    words.append(&label(name, "third"));
    words.append(&state);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, system::APART);
    row.append(&words);
    if let Some(does) = does {
        row.append(does);
    }
    group.append(&row);
    state
}

/// Fields under each other, and what they are for. Enter goes to the next one, and from the
/// last one it is done. All but `may_be_empty` of them have to be filled in.
struct Form {
    fields: Vec<gtk::Editable>,
    go: gtk::Button,
}

impl Form {
    fn new(group: &gtk::Box, names: &[&str], may_be_empty: usize, go: &str) -> Self {
        let form = gtk::Box::new(gtk::Orientation::Vertical, system::INSIDE);
        form.add_css_class("form");
        let button = gtk::Button::builder().label(go).halign(gtk::Align::Start).sensitive(false).build();
        button.add_css_class("fill");
        let mut fields: Vec<gtk::Editable> = Vec::new();
        for name in names {
            let field: gtk::Editable = if name.starts_with("Key") {
                gtk::PasswordEntry::builder().placeholder_text(*name).show_peek_icon(true).build().upcast()
            } else {
                gtk::Entry::builder().placeholder_text(*name).build().upcast()
            };
            form.append(&field);
            fields.push(field);
        }
        form.append(&button);
        group.append(&form);
        for (i, field) in fields.iter().enumerate() {
            let (needed, go) = (fields[..fields.len() - may_be_empty].to_vec(), button.clone());
            field.connect_changed(move |_| go.set_sensitive(needed.iter().all(|f| !line(&f.text()).is_empty())));
            let (next, go) = (fields.get(i + 1).cloned(), button.clone());
            let enter = move || match &next {
                Some(next) => { next.grab_focus(); }
                None => { go.activate(); }
            };
            if let Some(entry) = field.downcast_ref::<gtk::Entry>() {
                entry.connect_activate(move |_| enter());
            } else if let Some(entry) = field.downcast_ref::<gtk::PasswordEntry>() {
                entry.connect_activate(move |_| enter());
            }
        }
        Self { fields, go: button }
    }

    /// What to do with what was typed: once at a time, and the button says that it is at it.
    fn done<F: std::future::Future<Output = ()> + 'static>(self, does: impl Fn(Vec<String>) -> F + 'static) {
        let (busy, does, name) = (Rc::new(Cell::new(false)), Rc::new(does), self.go.label().unwrap_or_default());
        let fields = self.fields;
        self.go.connect_clicked(move |go| {
            if busy.replace(true) {
                return;
            }
            let typed = fields.iter().map(|f| line(&f.text())).collect();
            let (busy, does, name, go) = (busy.clone(), does.clone(), name.clone(), go.clone());
            glib::spawn_future_local(async move {
                go.set_label("Connecting");
                does(typed).await;
                go.set_label(&name);
                busy.set(false);
            });
        });
    }
}

impl Ui {
    pub fn setup(self: &Rc<Self>) {
        self.setup_asking(1);
    }

    /// Setup, asking the service up to `times`, a second apart: after a restart it needs a moment.
    fn setup_asking(self: &Rc<Self>, times: u32) {
        if !self.leave() {
            return;
        }
        self.stack.set_visible_child_name("page");
        self.clear();
        self.empty();
        let title = label("Settings", "title");
        self.page.append(&title);
        self.may_need_updating(title);
        let group = |name: &str| {
            self.page.append(&label(name, "part"));
            let group = gtk::Box::new(gtk::Orientation::Vertical, 0);
            group.add_css_class("group");
            group
        };
        let env = std::fs::read_to_string(env_file()).ok();
        let set = |name: &str| env.as_deref().and_then(|e| client::setting(e, name)).filter(|v| !v.is_empty());

        let notes = group("Notes");
        self.page.append(&notes);
        let root = self.vault.borrow().as_ref().map(|v| v.root.display().to_string());
        let change = offer("Change");
        let on = self.clone();
        change.connect_clicked(move |_| on.choose());
        let home = std::env::var("HOME").unwrap_or_default();
        let shown = |folder: &Option<String>, none: &str| folder.as_ref().map_or(none.to_string(), |f| short(f, &home));
        row(&notes, "Folder", &shown(&root, "None yet"), Some(&change));
        // The service may still have another folder, or none.
        let theirs = set("ERLE_FOLDER");
        let ours = env.is_none() || (root.is_some() && theirs == root);
        if let (Some(root), false) = (&root, ours) {
            let same = offer("Use the folder above");
            let (on, root) = (self.clone(), root.clone());
            same.connect_clicked(move |_| if write(&[("ERLE_FOLDER", Some(&root))]) { on.restart() } else { on.say(UNWRITTEN) });
            row(&notes, "Phone notes go to", &shown(&theirs, "Nowhere yet"), Some(&same));
        }

        let server = group("Server");
        let following = set("ERLE_SERVER").is_some();
        if ours {
            self.page.append(&self.choice(&server, following));
        }
        self.page.append(&server);
        if following { self.elsewhere(&server) } else { self.this_one(&server, times) }
    }

    /// Erle puts in its own new versions. Only where that has not worked for days is there
    /// something to press.
    fn may_need_updating(self: &Rc<Self>, title: gtk::Label) {
        let Some(service) = service() else { return };
        let on = self.clone();
        glib::spawn_future_local(async move {
            let stuck = ask(&service, "/update", json!({})).await.is_ok_and(|now| now["stuck"] == true);
            if !stuck || title.root().is_none() {
                return;
            }
            let group = gtk::Box::new(gtk::Orientation::Vertical, 0);
            group.add_css_class("group");
            let get = offer("Download");
            let window = on.window.clone();
            get.connect_clicked(move |_| gtk::UriLauncher::new("https://erle.michelli.no").launch(Some(&window), gtk::gio::Cancellable::NONE, |_| {}));
            row(&group, "Update Erle", "", Some(&get)).set_visible(false);
            on.page.insert_child_after(&group, Some(&title));
        });
    }

    /// This computer, or another one. What is picked is what there is help with.
    fn choice(self: &Rc<Self>, group: &gtk::Box, following: bool) -> gtk::Box {
        let choice = gtk::Box::builder().halign(gtk::Align::Start).build();
        choice.add_css_class("choice");
        let here = gtk::ToggleButton::builder().label("This computer").active(!following).build();
        let there = gtk::ToggleButton::builder().label("Another computer").active(following).group(&here).build();
        choice.append(&here);
        choice.append(&there);
        let (on, group) = (self.clone(), group.clone());
        there.connect_toggled(move |there| {
            on.redraw(&group);
            if there.is_active() {
                on.elsewhere(&group);
            } else if following {
                on.stop_following();
            } else {
                on.this_one(&group, 1);
            }
        });
        choice
    }

    fn redraw(&self, group: &gtk::Box) {
        self.let_go();
        while let Some(old) = group.first_child() {
            group.remove(&old);
        }
    }

    /// This computer is the server: whether its service runs, and which model reads for it.
    fn this_one(self: &Rc<Self>, group: &gtk::Box, times: u32) {
        let Some(service) = service() else {
            let begin = client::have("erle").then(|| offer("Set up"));
            let stands = if begin.is_some() { "Not set up yet" } else { "Not installed" };
            row(group, "Erle", stands, begin.as_ref());
            if let Some(begin) = begin {
                let on = self.clone();
                begin.connect_clicked(move |_| if on.begin() { on.setup_asking(10) });
            }
            return;
        };
        let restart = offer("Restart");
        let on = self.clone();
        restart.connect_clicked(move |_| on.restart());
        let state = row(group, "Erle", "Checking", Some(&restart));
        let (on, group) = (self.clone(), group.clone());
        glib::spawn_future_local(async move {
            let running = on.running(&service, &state, times).await;
            if running && state.root().is_some() {
                on.reads(&group, service).await;
            }
        });
    }

    /// Say whether the service runs, once it is known.
    async fn running(&self, service: &Service, state: &gtk::Label, times: u32) -> bool {
        for attempt in 1..=times {
            let asked = service.clone();
            let running = gtk::gio::spawn_blocking(move || asked.up()).await.unwrap_or(false);
            let old = running && self.stale.get();
            state.set_label(match (running, attempt < times) {
                _ if old => "Restart to use your new settings",
                (true, _) => "Running",
                (false, true) => "Starting",
                (false, false) => "Stopped",
            });
            if running {
                return true;
            }
            if attempt < times {
                glib::timeout_future_seconds(1).await;
            }
        }
        false
    }

    /// The model that reads for this computer, and for those that follow it.
    async fn reads(self: &Rc<Self>, group: &gtk::Box, service: Service) {
        let Ok(now) = ask(&service, "/editor", json!({})).await else { return };
        self.has_ai(!now["editor"].is_null());
        if group.root().is_none() {
            return;
        }
        let on = self.clone();
        if !now["editor"].is_null() {
            let off = offer("Turn off");
            off.connect_clicked(move |_| on.read_by(None));
            row(group, "AI editor", &editor(&now), Some(&off));
            return;
        }
        let choose = offer("Choose an AI");
        row(group, "AI editor", &editor(&now), Some(&choose));
        let group = group.clone();
        choose.connect_clicked(move |choose| {
            choose.set_visible(false);
            let form = Form::new(&group, &["Web address", "Model name", "Key, if it needs one"], 1, "Connect");
            form.fields[0].grab_focus();
            let (on, service) = (on.clone(), service.clone());
            form.done(move |typed| {
                let (on, service) = (on.clone(), service.clone());
                async move {
                    // Asked to read a line first, so that what is written down is known to work.
                    match ask(&service, "/editor/ask", json!({"address": typed[0], "model": typed[1], "key": typed[2]})).await {
                        Ok(_) => on.read_by(Some(&typed)),
                        Err(why) => on.say(&why),
                    }
                }
            });
        });
    }

    /// Have this model read from now on, or none.
    fn read_by(self: &Rc<Self>, chosen: Option<&[String]>) {
        let to = |i: usize| chosen.map(|c| c[i].as_str()).filter(|v| !v.is_empty());
        if write(&[("ERLE_EDITOR", None), ("ERLE_EDITOR_URL", to(0)), ("ERLE_EDITOR_MODEL", to(1)), ("ERLE_EDITOR_KEY", to(2))]) {
            self.restart();
        } else {
            self.say(UNWRITTEN);
        }
    }

    /// Another computer is the server: its address and its key, or how it is with it.
    fn elsewhere(self: &Rc<Self>, group: &gtk::Box) {
        let env = std::fs::read_to_string(env_file()).unwrap_or_default();
        match client::setting(&env, "ERLE_SERVER").filter(|s| !s.is_empty()).zip(service()) {
            Some((server, service)) => self.connected(group, service, &server),
            None => self.unconnected(group),
        }
    }

    /// How it stands with the server, for as long as it is looked at, and what it reads with.
    fn connected(self: &Rc<Self>, group: &gtk::Box, service: Service, server: &str) {
        let stop = offer("Disconnect");
        let on = self.clone();
        stop.connect_clicked(move |_| on.stop_following());
        let state = row(group, server, "Connecting", Some(&stop));
        let reads = row(group, "AI editor", "Checking", None);
        let asked = service.clone();
        let on = self.clone();
        glib::spawn_future_local(async move {
            while state.root().is_some() {
                let says = match ask(&asked, "/follow", json!({})).await {
                    Ok(now) => standing(&now),
                    Err(why) => why,
                };
                state.set_label(if says.is_empty() { "Connecting" } else { &says });
                glib::timeout_future_seconds(2).await;
            }
        });
        glib::spawn_future_local(async move {
            while reads.root().is_some() {
                let now = ask(&service, "/editor", json!({})).await;
                reads.set_label(&now.as_ref().map_or_else(Clone::clone, editor));
                if let Ok(now) = now {
                    on.has_ai(!now["editor"].is_null());
                    break;
                }
                glib::timeout_future_seconds(5).await;
            }
        });
    }

    fn unconnected(self: &Rc<Self>, group: &gtk::Box) {
        let form = Form::new(group, &["Address", "Key"], 0, "Connect");
        if let Some((server, key)) = &*self.followed.borrow() {
            form.fields[0].set_text(server);
            form.fields[1].set_text(key);
        }
        form.fields[0].grab_focus();
        // An invitation says both.
        let (key, go) = (form.fields[1].clone(), form.go.clone());
        form.fields[0].connect_changed(move |address| {
            let link = address.text().trim_start().starts_with("erle:");
            key.set_visible(!link);
            go.set_sensitive(if link { invited(&address.text()).is_some() } else { !line(&address.text()).is_empty() && !line(&key.text()).is_empty() });
        });
        if let Some(address) = form.fields[0].downcast_ref::<gtk::Entry>() {
            let go = form.go.clone();
            address.connect_activate(move |address| if invited(&address.text()).is_some() { go.activate(); });
        }
        let on = self.clone();
        form.done(move |typed| {
            let on = on.clone();
            async move {
                let (server, key) = invited(&typed[0]).unwrap_or_else(|| (typed[0].clone(), typed[1].clone()));
                on.connect(&server, &key).await;
            }
        });
    }

    /// Follow this server, if it answers, and if the writer is sure.
    async fn connect(self: &Rc<Self>, server: &str, key: &str) {
        // It is this computer's own service that keeps the two the same.
        if service().is_none() && !self.begin() {
            return;
        }
        let Some(service) = service() else { return };
        for _ in 0..10 {
            let asked = service.clone();
            if gtk::gio::spawn_blocking(move || asked.up()).await.unwrap_or(false) {
                break;
            }
            glib::timeout_future_seconds(1).await;
        }
        let to = json!({"server": server, "key": key});
        match ask(&service, "/follow/ask", to.clone()).await {
            Err(why) => return self.say(&why),
            Ok(counts) if !self.sure(question(&counts)).await => return,
            Ok(_) => {}
        }
        if !write(&[("ERLE_SERVER", Some(server)), ("ERLE_SERVER_KEY", Some(key))]) {
            return self.say(UNWRITTEN);
        }
        if let Err(why) = ask(&service, "/follow/set", to).await {
            self.say(&why);
        }
        self.setup();
    }

    /// This computer is its own again. What it followed is kept for as long as the window is
    /// open, so that going back is one press.
    fn stop_following(self: &Rc<Self>) {
        let env = std::fs::read_to_string(env_file()).unwrap_or_default();
        let was = client::setting(&env, "ERLE_SERVER").zip(client::setting(&env, "ERLE_SERVER_KEY"));
        if !write(&[("ERLE_SERVER", None), ("ERLE_SERVER_KEY", None)]) {
            self.say(UNWRITTEN);
            return self.setup();
        }
        self.followed.replace(was);
        let on = self.clone();
        glib::spawn_future_local(async move {
            if let Some(service) = service() {
                if let Err(why) = ask(&service, "/follow/set", json!({})).await {
                    on.say(&why);
                }
            }
            on.setup();
        });
    }

    /// Whether to go on, asked only if there is a question.
    async fn sure(&self, question: Option<String>) -> bool {
        let Some(question) = question else { return true };
        let dialog = adw::AlertDialog::new(Some(&question), None);
        dialog.add_responses(&[("cancel", "Cancel"), ("sync", "Sync")]);
        dialog.set_response_appearance("sync", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        dialog.choose_future(&self.window).await == "sync"
    }

    /// Make the service's settings and start it: no key to copy, nothing to type.
    fn begin(self: &Rc<Self>) -> bool {
        let root = self.vault.borrow().as_ref().map(|v| v.root.display().to_string());
        if let Err(why) = first_settings(&env_file(), root.as_deref()) {
            self.say(&why);
            return false;
        }
        self.stale.set(false);
        if !crate::engine::start(&env_file()) {
            self.say("Couldn't start Erle's service");
        }
        true
    }

    /// Where the app keeps the service itself, have it run for this folder.
    pub fn attend(self: &Rc<Self>, root: &std::path::Path) {
        let root = root.display().to_string();
        let env = std::fs::read_to_string(env_file()).unwrap_or_default();
        if client::service(&env).is_none() {
            self.begin();
        } else if client::setting(&env, "ERLE_FOLDER").as_ref() == Some(&root) {
            if !crate::engine::start(&env_file()) {
                self.say("Couldn't start Erle's service");
            }
        } else if !write(&[("ERLE_FOLDER", Some(&root))]) || !crate::engine::restart(&env_file()) {
            self.say(UNWRITTEN);
        }
    }

    /// Start the service again and show Setup while it comes up.
    fn restart(self: &Rc<Self>) {
        let done = crate::engine::restart(&env_file());
        self.stale.set(!done);
        if !done {
            self.say("Couldn't restart Erle's service");
        }
        self.setup_asking(if done { 10 } else { 1 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_asks_only_about_loads_of_notes() {
        assert_eq!(question(&json!({"here": 500, "there": 12})), None);
        assert_eq!(question(&json!({"here": 1240, "there": 312})).as_deref(), Some("Sync 1,240 notes here with 312 there?"));
        assert_eq!(question(&json!({"here": 0, "there": 20002})).as_deref(), Some("Copy 20,002 notes to this computer?"));
        assert_eq!(question(&json!({"here": 1240, "there": 0})).as_deref(), Some("Copy 1,240 notes to the other computer?"));
    }

    #[test]
    fn what_is_pasted_is_one_line_of_the_settings() {
        assert_eq!(line("  laptop:8439\nERLE_EDITOR=1\n"), "laptop:8439ERLE_EDITOR=1");
        assert_eq!(standing(&json!({"state": "in step", "say": "As the service puts it"})), "As the service puts it");
        assert_eq!(standing(&json!({"state": "waiting: out of reach"})), "Waiting. Couldn't connect");
    }

    #[test]
    fn a_folder_is_written_as_people_write_it() {
        assert_eq!(short("/home/me/Notes", "/home/me"), "~/Notes");
        assert_eq!(short("/home/melon/Notes", "/home/me"), "/home/melon/Notes");
        assert_eq!(short("/srv/Notes", ""), "/srv/Notes");
    }

    #[test]
    fn it_says_which_model_reads_and_where() {
        assert_eq!(editor(&json!({"editor": {"model": "mistral-large", "at": "api.mistral.ai"}})), "mistral-large on api.mistral.ai");
        assert_eq!(editor(&json!({"editor": null})), "Off");
    }

    #[test]
    fn an_invitation_is_an_address_and_a_key() {
        // The Android app and the Mac app read the same cases.
        let cases: Vec<Value> = serde_json::from_str(include_str!("../../core/tests/cases/invited.json")).unwrap();
        for case in cases {
            let read = invited(case["link"].as_str().unwrap());
            let two = read.as_ref().map_or((None, None), |(address, key)| (Some(address.as_str()), Some(key.as_str())));
            assert_eq!(two, (case["address"].as_str(), case["key"].as_str()), "{case}");
        }
    }
}
