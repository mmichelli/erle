//! Files: jump to a document by its name, by what is in it, or by what it is about, or make a
//! new one. Before anything is typed it shows where the writer has been and then the newest, so
//! that Enter goes back to the last.

use crate::tree::{leaf, placed, within, AT_ONCE};
use crate::{system, Naming, Ui};
use adw::prelude::*;
use erle_core::find::{pattern, Looking};
use erle_vault::Vault;
use gtk::{gdk, glib};
use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

/// One row: something to go to.
#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    /// A document whose name answers.
    Named(String),
    /// What is typed, as the name of a new one.
    New(String),
    /// A document with those words in it, or about that, and the line that says so.
    Inside(String, String),
}

/// The documents whose names answer, the closest first, and of those the newest. Then what was
/// typed as a new one, unless there is one of that name. With nothing typed, those that were open
/// (`been`, the last one last, and it is open now), and then the newest.
fn named(documents: &[String], changed: &BTreeMap<String, u64>, been: &[String], here: &str, typed: &str) -> Vec<Hit> {
    let newest = |d: &String| Reverse(changed.get(d).copied());
    if typed.is_empty() {
        let mut all: Vec<&String> = documents.iter().filter(|d| been.last() != Some(*d)).collect();
        all.sort_by_cached_key(|d| (Reverse(been.iter().position(|b| b == *d)), newest(d), d.to_lowercase()));
        return all.into_iter().take(AT_ONCE).cloned().map(Hit::Named).collect();
    }
    let Some(looking) = Looking::of(typed) else { return Vec::new() };
    let mut all: Vec<(u8, &String)> = documents.iter().filter_map(|d| looking.name(d).map(|how| (how, d))).collect();
    all.sort_by_key(|(how, d)| (*how, newest(d), *d));
    let there = pattern(typed).is_some() || all.first().is_some_and(|(how, _)| *how == 0);
    let new = (!there).then(|| Hit::New(placed(typed, here)));
    all.into_iter().take(AT_ONCE).map(|(_, d)| Hit::Named(d.clone())).chain(new).collect()
}

/// Words as they are shown, with what is looked for in heavier letters.
fn heavier(text: &str, looking: Option<&Looking>) -> String {
    let mut out = String::new();
    let mut at = 0;
    for mark in looking.map(|l| l.marks(text)).unwrap_or_default() {
        out += &glib::markup_escape_text(&text[at..mark.start]);
        out += &format!("<b>{}</b>", glib::markup_escape_text(&text[mark.clone()]));
        at = mark.end;
    }
    out + &glib::markup_escape_text(&text[at..])
}

fn words(markup: &str) -> gtk::Label {
    gtk::Label::builder().label(markup).use_markup(true).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build()
}

fn row(hit: &Hit, looking: Option<&Looking>) -> gtk::Box {
    let (name, aside, line) = match hit {
        Hit::Named(name) => (heavier(leaf(name), looking), within(name).to_string(), None),
        Hit::New(name) => (glib::markup_escape_text(leaf(name)).to_string(), if within(name).is_empty() { "New".into() } else { format!("New in {}", within(name)) }, None),
        Hit::Inside(name, line) => (glib::markup_escape_text(leaf(name)).to_string(), within(name).to_string(), Some(line)),
    };
    let top = gtk::Box::new(gtk::Orientation::Horizontal, system::APART);
    let name = words(&name);
    name.set_hexpand(true);
    top.append(&name);
    let aside = gtk::Label::builder().label(aside.replace('/', " / ")).ellipsize(gtk::pango::EllipsizeMode::Start).build();
    aside.add_css_class("small");
    top.append(&aside);
    let all = gtk::Box::new(gtk::Orientation::Vertical, 0);
    all.append(&top);
    if let Some(line) = line {
        let line = words(&heavier(line, looking));
        line.add_css_class("small");
        all.append(&line);
    }
    all
}

/// A field in the middle of the window with a list under it. Actions and Files are both one.
pub struct Palette {
    pub dialog: adw::Dialog,
    pub field: gtk::SearchEntry,
    pub list: gtk::ListBox,
}

impl Palette {
    pub fn new(asks: &str, class: &str) -> Palette {
        let field = gtk::SearchEntry::builder().placeholder_text(asks).search_delay(0).build();
        field.add_css_class("ask");
        let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).build();
        list.add_css_class(class);
        let scroll = gtk::ScrolledWindow::builder().child(&list).hscrollbar_policy(gtk::PolicyType::Never).min_content_height(system::ROW * 9).max_content_height(system::ROW * 9).build();
        let all = gtk::Box::new(gtk::Orientation::Vertical, 0);
        all.append(&field);
        all.append(&scroll);
        let dialog = adw::Dialog::builder().child(&all).content_width(system::COLUMN - system::PART * 2).build();
        dialog.add_css_class("palette");
        // Down and Up walk the list while the words are still being typed, and so do the keys
        // for that in Emacs and in Vim.
        let arrows = gtk::EventControllerKey::new();
        arrows.set_propagation_phase(gtk::PropagationPhase::Capture);
        let (rows, shown) = (list.clone(), dialog.clone());
        arrows.connect_key_pressed(move |_, key, _, held| {
            let ctrl = held.contains(gdk::ModifierType::CONTROL_MASK);
            let by = match key {
                gdk::Key::Down => 1,
                gdk::Key::Up => -1,
                gdk::Key::n | gdk::Key::j if ctrl => 1,
                gdk::Key::p | gdk::Key::k if ctrl => -1,
                // A search field would only empty itself.
                gdk::Key::Escape => {
                    shown.close();
                    return glib::Propagation::Stop;
                }
                gdk::Key::g if ctrl => {
                    shown.close();
                    return glib::Propagation::Stop;
                }
                _ => return glib::Propagation::Proceed,
            };
            let at = rows.selected_row().map_or(0, |r| r.index() + by);
            if let Some(row) = rows.row_at_index(at) {
                rows.select_row(Some(&row));
                // A list scrolls to what has the focus, and the focus is in the field.
                if let Some(place) = row.compute_bounds(&rows) {
                    scroll.vadjustment().clamp_page(f64::from(place.y()), f64::from(place.y() + place.height()));
                }
            }
            glib::Propagation::Stop
        });
        field.add_controller(arrows);
        Palette { dialog, field, list }
    }

    /// What Enter, or a click, does with the row it is on.
    pub fn on_pick(&self, pick: impl Fn(usize) + 'static) {
        let (pick, dialog) = (Rc::new(pick), self.dialog.clone());
        let run = move |at: i32| {
            dialog.close();
            pick(usize::try_from(at).unwrap_or(0));
        };
        let (entered, list) = (run.clone(), self.list.clone());
        self.field.connect_activate(move |_| entered(list.selected_row().map_or(0, |r| r.index())));
        self.list.connect_row_activated(move |_, row| run(row.index()));
    }

    pub fn open(&self, over: &adw::ApplicationWindow) {
        self.list.select_row(self.list.row_at_index(0).as_ref());
        self.dialog.present(Some(over));
        self.field.grab_focus();
    }
}

impl Ui {
    /// Jump to a document, or name a new one.
    pub fn files(self: &Rc<Self>, naming: Naming) {
        let Some(root) = self.vault.borrow().as_ref().map(|v| v.root.clone()) else { return };
        self.list();
        let palette = Palette::new(&match &naming {
            Naming::Document => "Find or create a document".to_string(),
            Naming::From(kind) => format!("New {}", kind.to_lowercase()),
            Naming::Kind => "Name your template".to_string(),
        }, "files");
        let hits: Rc<RefCell<Vec<Hit>>> = Rc::default();
        // Counts what was typed: an answer to what was typed before is let go.
        let turn = Rc::new(Cell::new(0u64));
        let service = self.server();

        let fill = {
            let (on, naming, list, hits) = (self.clone(), naming.clone(), palette.list.clone(), hits.clone());
            move |typed: String| {
                turn.set(turn.get() + 1);
                let now = match naming {
                    Naming::Document => named(&on.documents.borrow(), &on.changed_at.borrow(), &on.been.borrow(), &on.here.borrow(), &typed),
                    _ if typed.is_empty() => Vec::new(),
                    Naming::From(_) => vec![Hit::New(placed(&typed, &on.here.borrow()))],
                    Naming::Kind => vec![Hit::New(typed.clone())],
                };
                let looking = Looking::of(&typed).map(Rc::new);
                list.remove_all();
                for hit in &now {
                    list.append(&row(hit, looking.as_deref()));
                }
                list.select_row(list.row_at_index(0).as_ref());
                hits.replace(now);
                let Some(looking) = looking.filter(|_| naming == Naming::Document) else { return };

                // What is inside comes under what is there, so that nothing moves.
                let add = {
                    let (list, hits) = (list.clone(), hits.clone());
                    move |found: Vec<(String, String)>| {
                        for (name, line) in found {
                            let there = hits.borrow().iter().any(|h| matches!(h, Hit::Named(n) | Hit::Inside(n, _) if *n == name));
                            if !there {
                                let hit = Hit::Inside(name, line);
                                list.append(&row(&hit, Some(&looking)));
                                hits.borrow_mut().push(hit);
                            }
                        }
                        if list.selected_row().is_none() {
                            list.select_row(list.row_at_index(0).as_ref());
                        }
                    }
                };
                let (mine, turn, root, service) = (turn.get(), turn.clone(), root.clone(), service.clone());
                glib::spawn_future_local(async move {
                    // The next letter is often on its way.
                    glib::timeout_future(Duration::from_millis(80)).await;
                    if turn.get() != mine {
                        return;
                    }
                    let words = typed.clone();
                    let inside = gtk::gio::spawn_blocking(move || Looking::of(&words).map(|l| Vault { root }.find(&l, AT_ONCE))).await;
                    if turn.get() != mine {
                        return;
                    }
                    add(inside.ok().flatten().unwrap_or_default());
                    let Some(service) = service.filter(|_| pattern(&typed).is_none()) else { return };
                    glib::timeout_future(Duration::from_millis(120)).await;
                    if turn.get() != mine {
                        return;
                    }
                    let near = gtk::gio::spawn_blocking(move || service.near(&typed)).await;
                    if turn.get() == mine {
                        add(near.unwrap_or_default());
                    }
                });
            }
        };
        fill(String::new());
        palette.field.connect_search_changed(move |field| fill(field.text().trim().to_string()));
        let (on, field) = (self.clone(), palette.field.clone());
        palette.on_pick(move |at| {
            let Some(hit) = hits.borrow().get(at).cloned() else { return };
            match hit {
                Hit::Named(name) => on.pick(&name),
                Hit::New(name) => return on.named(&name, &naming),
                Hit::Inside(name, line) => {
                    on.pick(&name);
                    on.seek_from_here(field.text().trim(), &line);
                }
            }
            on.sheet.view.grab_focus();
        });
        palette.open(&self.window);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(all: &[&str]) -> Vec<String> {
        all.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn the_closest_name_is_found_first_and_a_new_one_unless_it_is_there() {
        let all = names(&["Old price list", "Work/Pricing", "Prices/Oslo", "Plan"]);
        let changed = BTreeMap::from([("Plan".to_string(), 9), ("Prices/Oslo".to_string(), 5)]);
        let of = |typed: &str| named(&all, &changed, &names(&["Old price list", "Plan"]), "Work", typed);
        let there = |name: &str| Hit::Named(name.into());
        assert_eq!(of("pric"), [there("Work/Pricing"), there("Old price list"), there("Prices/Oslo"), Hit::New("Work/pric".into())]);
        assert_eq!(of("PLAN"), [there("Plan")]);
        assert_eq!(of("/Top"), [Hit::New("Top".into())]);
        assert_eq!(of("/^p.*g$/"), [there("Work/Pricing")]);
        assert!(of("/(/").is_empty());
        // Nothing typed: the one before, then the newest, and not the one that is open.
        assert_eq!(of(""), [there("Old price list"), there("Prices/Oslo"), there("Work/Pricing")]);
    }

    #[test]
    fn what_is_looked_for_stands_out() {
        let of = |typed: &str, text: &str| heavier(text, Looking::of(typed).as_ref());
        assert_eq!(of("price", "Old Price & list"), "Old <b>Price</b> &amp; list");
        assert_eq!(of("list old", "Old & list"), "<b>Old</b> &amp; <b>list</b>");
        assert_eq!(of("", "a < b"), "a &lt; b");
    }
}
