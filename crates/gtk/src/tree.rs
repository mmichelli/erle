//! The list on the left: folders, the documents in them, and the headings of the open one.

use crate::{system, Ui};
use adw::prelude::*;
use erle_vault::Vault;
use std::rc::Rc;

/// One row of the list.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// A folder, by its whole name, and whether what is in it is shown.
    Folder(String, bool),
    Document(String),
    /// A heading of the open document: which one.
    Heading(usize),
}

/// The folder a document or a folder is in. Empty for the top.
pub fn within(name: &str) -> &str {
    name.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// The last part of a name, which is what the list and the title bar show.
pub fn leaf(name: &str) -> &str {
    name.rsplit_once('/').map_or(name, |(_, leaf)| leaf)
}

/// The folders a document is in, the outermost first.
fn around(name: &str) -> impl Iterator<Item = &str> {
    name.match_indices('/').map(|(at, _)| &name[..at])
}

/// The rows for these documents: in each folder its folders, then its documents, by name.
/// `shown` says which folders are open.
pub fn rows(documents: &[String], shown: &dyn Fn(&str) -> bool) -> Vec<Item> {
    fn fill(all: &[String], at: &str, shown: &dyn Fn(&str) -> bool, rows: &mut Vec<Item>) {
        let mut folders: Vec<&str> = all.iter().flat_map(|d| around(d)).filter(|f| within(f) == at).collect();
        folders.sort_by_key(|f| (f.to_lowercase(), *f));
        folders.dedup();
        for folder in folders {
            let open = shown(folder);
            rows.push(Item::Folder(folder.into(), open));
            if open {
                fill(all, folder, shown, rows);
            }
        }
        let mut here: Vec<&String> = all.iter().filter(|d| within(d) == at).collect();
        here.sort_by_key(|d| d.to_lowercase());
        rows.extend(here.into_iter().cloned().map(Item::Document));
    }
    let mut out = Vec::new();
    fill(documents, "", shown, &mut out);
    out
}

/// The headings to show under a document: which, how many steps in, and its words. A title that
/// only says the document's name again is left out.
fn shown_headings<'a>(all: &'a [(usize, u8, String)], name: &str) -> Vec<(usize, u8, &'a str)> {
    let shown: Vec<(usize, u8, &str)> = all.iter().enumerate().filter(|(n, (_, _, text))| *n > 0 || text.to_lowercase() != name.to_lowercase()).map(|(n, (_, level, text))| (n, *level, text.as_str())).collect();
    let top = shown.iter().map(|h| h.1).min().unwrap_or(1);
    shown.into_iter().map(|(n, level, text)| (n, level - top, text)).collect()
}

/// The document a link means: the one of that whole name, or else of that last name, and of
/// several the one nearest to the document the link is in.
pub fn meant<'a>(documents: &'a [String], link: &str, from: &str) -> Option<&'a String> {
    let link = link.strip_suffix(".md").unwrap_or(link).to_lowercase();
    let whole = documents.iter().find(|d| d.to_lowercase() == link);
    whole.or_else(|| {
        let same = |d: &&String| leaf(d).to_lowercase() == link;
        documents.iter().filter(same).find(|d| within(d) == within(from)).or_else(|| documents.iter().filter(same).min_by_key(|d| d.matches('/').count()))
    })
}

/// A name as it was typed, in the folder it was typed for. A slash first is the top.
pub fn placed(typed: &str, folder: &str) -> String {
    match typed.trim().strip_prefix('/') {
        Some(top) => top.to_string(),
        None if folder.is_empty() => typed.trim().to_string(),
        None => format!("{folder}/{}", typed.trim()),
    }
}

/// Whether names stand one step in, to make room for the folders' signs.
fn any_folder(items: &[Item]) -> bool {
    items.iter().any(|i| matches!(i, Item::Folder(..)))
}

/// One row: its name, as far in as it is deep.
fn row(item: &Item, folders: bool) -> gtk::ListBoxRow {
    let (Item::Folder(name, _) | Item::Document(name)) = item else { return gtk::ListBoxRow::new() };
    let line = gtk::Box::new(gtk::Orientation::Horizontal, system::JOINED);
    line.set_margin_start(system::IN * name.matches('/').count() as i32);
    if let Item::Folder(_, open) = item {
        line.append(&gtk::Image::builder().icon_name(if *open { "pan-down-symbolic" } else { "pan-end-symbolic" }).pixel_size(system::SIGN).build());
    } else if folders {
        line.set_margin_start(line.margin_start() + system::IN);
    }
    line.append(&gtk::Label::builder().label(leaf(name)).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build());
    let row = gtk::ListBoxRow::builder().child(&line).selectable(matches!(item, Item::Document(_))).build();
    if matches!(item, Item::Folder(..)) {
        row.add_css_class("folder");
    }
    row
}

impl Ui {
    /// The list, as the folder has it now. What is open stays open, and is not read again.
    pub fn list(&self) {
        let Some((documents, notes)) = self.vault.borrow().as_ref().map(|v| (v.documents(), v.adjustments())) else { return };
        self.notes.replace(notes);
        self.documents.replace(documents);
        self.lay_out();
    }

    /// The same, if the folder has other documents in it than the list shows.
    pub fn list_again(&self) {
        let now = self.vault.borrow().as_ref().map(Vault::documents);
        if now.is_some_and(|now| now != *self.documents.borrow()) {
            self.list();
        }
    }

    fn lay_out(&self) {
        let items = rows(&self.documents.borrow(), &|folder| self.unfolded.borrow().contains(folder));
        let folders = any_folder(&items);
        // Taking rows away tells the list that nothing is selected, which opens nothing.
        self.items.borrow_mut().clear();
        self.list.remove_all();
        for item in &items {
            self.list.append(&row(item, folders));
        }
        self.items.replace(items);
        self.head_rows();
        self.mark();
    }

    /// Select the open document's row, if it is shown.
    fn mark(&self) {
        let open = self.open.borrow().clone();
        let at = open.and_then(|name| self.items.borrow().iter().position(|i| *i == Item::Document(name.clone())));
        match at.and_then(|at| self.list.row_at_index(at as i32)) {
            Some(row) => self.list.select_row(Some(&row)),
            None => self.list.unselect_all(),
        }
    }

    /// The headings of the open document, right under it.
    pub fn head_rows(&self) {
        let mut items = self.items.borrow_mut();
        while let Some(at) = items.iter().rposition(|i| matches!(i, Item::Heading(_))) {
            items.remove(at);
            if let Some(row) = self.list.row_at_index(at as i32) {
                self.list.remove(&row);
            }
        }
        let open = self.open.borrow();
        let Some(name) = open.as_ref() else { return };
        let Some(at) = items.iter().position(|i| matches!(i, Item::Document(d) if d == name)) else { return };
        let folders = any_folder(&items);
        let deep = name.matches('/').count() as i32 + 1 + i32::from(folders);
        for (row, (n, step, text)) in shown_headings(&self.outlined.borrow(), leaf(name)).into_iter().enumerate() {
            let at = at + 1 + row;
            let label = gtk::Label::builder().label(text).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
            label.set_margin_start(system::IN * deep + system::INSIDE * i32::from(step));
            let row = gtk::ListBoxRow::builder().child(&label).selectable(false).build();
            row.add_css_class("heading");
            self.list.insert(&row, at as i32);
            items.insert(at, Item::Heading(n));
        }
    }

    /// Open a document, and the folders it is in.
    pub fn pick(self: &Rc<Self>, name: &str) {
        let new = {
            let mut unfolded = self.unfolded.borrow_mut();
            let before = unfolded.len();
            unfolded.extend(around(name).map(String::from));
            unfolded.len() != before
        };
        if self.open.borrow().as_deref() != Some(name) {
            self.editing.borrow_mut().clear();
            self.show(name, None);
        }
        if new {
            self.lay_out();
        } else {
            self.mark();
        }
        if self.open.borrow().as_deref() != Some(name) {
            self.list_again(); // it could not be opened: gone, perhaps
        }
    }

    /// The document a folder of notes opens with: the first one at the top, or else the first.
    pub fn pick_first(self: &Rc<Self>) -> bool {
        let top = self.documents.borrow().iter().find(|d| within(d).is_empty()).cloned();
        let first = top.or_else(|| self.in_order().into_iter().next());
        if let Some(name) = &first {
            self.pick(name);
        }
        first.is_some()
    }

    /// Open or close a folder. A new document goes where the writer last looked.
    fn fold(&self, folder: &str, at: i32) {
        let close = self.unfolded.borrow_mut().remove(folder);
        if !close {
            self.unfolded.borrow_mut().insert(folder.into());
        }
        self.stand(if close { within(folder) } else { folder });
        self.lay_out();
        if let Some(row) = self.list.row_at_index(at) {
            row.grab_focus();
        }
    }

    /// The folder a new document goes in, which the field for its name says.
    pub fn stand(&self, folder: &str) {
        self.here.replace(folder.into());
        self.ask_name("document");
    }

    /// Say what the field for a name makes, and where.
    pub fn ask_name(&self, kind: &str) {
        let here = self.here.borrow();
        let place = if here.is_empty() { String::new() } else { format!(" in {}", leaf(&here)) };
        self.new.set_placeholder_text(Some(&format!("New {kind}{place}")));
    }

    fn item(&self, at: i32) -> Option<Item> {
        self.items.borrow().get(usize::try_from(at).ok()?).cloned()
    }

    /// A row was clicked, or Enter pressed on it.
    pub fn pressed(self: &Rc<Self>, at: i32) {
        match self.item(at) {
            Some(Item::Folder(folder, _)) => self.fold(&folder, at),
            // A click on a document is a wish to write in it. Walking the list with the arrows is not.
            Some(Item::Document(_)) => {
                if !self.ordering.get() {
                    self.sheet.view.grab_focus();
                }
            }
            Some(Item::Heading(n)) => {
                if self.ordering.get() {
                    self.run(crate::Act::Order);
                }
                let place = self.outlined.borrow().get(n).map(|h| h.0);
                if let Some(place) = place {
                    self.sheet.go(place);
                    self.sheet.view.grab_focus();
                }
            }
            None => {}
        }
    }

    /// A row was selected: a document is opened.
    pub fn selected_row(self: &Rc<Self>, at: i32) {
        let Some(Item::Document(name)) = self.item(at) else { return };
        let open = self.open.borrow().as_ref() == Some(&name);
        if !open {
            self.pick(&name);
        }
    }

    /// The next document, or the one before, in the order of the list with every folder open.
    pub fn document(self: &Rc<Self>, by: i32) {
        let all = self.in_order();
        let open = self.open.borrow().clone();
        let at = open.and_then(|name| all.iter().position(|d| *d == name)).map_or(0, |at| at as i32 + by);
        if let Some(name) = usize::try_from(at).ok().and_then(|at| all.get(at)) {
            self.pick(name);
        }
    }

    fn in_order(&self) -> Vec<String> {
        rows(&self.documents.borrow(), &|_| true).into_iter().filter_map(|i| if let Item::Document(name) = i { Some(name) } else { None }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(all: &[&str]) -> Vec<String> {
        all.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn folders_come_first_and_what_is_in_them_when_they_are_open() {
        let all = names(&["apples", "Plan", "Work/Board paper", "Work/2026/May", "ideas/Boat"]);
        let folder = |name: &str, open| Item::Folder(name.into(), open);
        let document = |name: &str| Item::Document(name.into());
        assert_eq!(rows(&all, &|_| false), [folder("ideas", false), folder("Work", false), document("apples"), document("Plan")]);
        assert_eq!(rows(&all, &|f| f == "Work"), [folder("ideas", false), folder("Work", true), folder("Work/2026", false), document("Work/Board paper"), document("apples"), document("Plan")]);
        assert_eq!(rows(&all, &|_| true).len(), 8);
        // A folder whose name begins as another's is another folder.
        assert_eq!(rows(&names(&["Work/a", "Work 2/b"]), &|_| false).len(), 2);
    }

    #[test]
    fn a_title_that_repeats_the_name_is_not_shown_twice() {
        let all = [(0, 1, "plan".to_string()), (9, 2, "Why".into()), (20, 3, "Plan".into())];
        assert_eq!(shown_headings(&all, "Plan"), [(1, 0, "Why"), (2, 1, "Plan")]);
        assert_eq!(shown_headings(&all, "Other")[1], (1, 1, "Why"));
        assert!(shown_headings(&all[..1], "Plan").is_empty());
    }

    #[test]
    fn a_link_means_the_whole_name_then_the_nearest_of_that_last_name() {
        let all = names(&["Plan", "Work/Plan", "Work/Deep/List", "Home/Garden/List"]);
        let to = |link: &str, from: &str| meant(&all, link, from).map(String::as_str);
        assert_eq!(to("plan", "Work/Other"), Some("Plan"));
        assert_eq!(to("work/plan.md", ""), Some("Work/Plan"));
        assert_eq!(to("List", "Home/Garden/Beds"), Some("Home/Garden/List"));
        assert_eq!(to("Nothing", "Plan"), None);
    }

    #[test]
    fn a_new_name_goes_in_the_folder_looked_at_unless_it_says_the_top() {
        assert_eq!(placed("Boat", ""), "Boat");
        assert_eq!(placed(" Boat ", "Work/2026"), "Work/2026/Boat");
        assert_eq!(placed("/Boat", "Work"), "Boat");
        assert_eq!(placed("Ideas/Boat", ""), "Ideas/Boat");
    }
}
