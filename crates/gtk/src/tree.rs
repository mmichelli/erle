//! The list on the left: folders, the documents in them, and the headings of the open one.

use crate::{system, Ui};
use adw::prelude::*;
use erle_vault::Vault;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// One row of the list.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// A folder, by its whole name, whether what is in it is shown, and how many documents that is.
    Folder(String, bool, usize),
    Document(String),
    /// A folder has more documents than are shown. They come when this comes near.
    More(String),
    /// A heading of the open document: which one.
    Heading(usize),
}

/// How many documents of a folder are shown at first, and how many more each time.
pub const AT_ONCE: usize = 50;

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

/// How the list stands: which folders are open, how many documents each shows, and the open document.
#[derive(Default)]
pub struct Shown<'a> {
    pub open: Option<&'a HashSet<String>>,
    pub most: Option<&'a HashMap<String, usize>>,
    pub document: Option<&'a str>,
}

/// The rows for these documents: in each folder its folders by name, then its documents, newest
/// first. With no word on which folders are open, all of everything.
pub fn rows(documents: &[String], changed: &BTreeMap<String, u64>, shown: &Shown) -> Vec<Item> {
    #[derive(Default)]
    struct Folder<'a> {
        folders: Vec<&'a str>,
        documents: Vec<&'a String>,
        count: usize,
    }
    let mut all: HashMap<&str, Folder> = HashMap::from([("", Folder::default())]);
    for document in documents {
        for folder in around(document) {
            if !all.contains_key(folder) {
                all.insert(folder, Folder::default());
                all.entry(within(folder)).or_default().folders.push(folder);
            }
            all.entry(folder).or_default().count += 1;
        }
        all.entry(within(document)).or_default().documents.push(document);
    }
    fn fill(all: &mut HashMap<&str, Folder>, changed: &BTreeMap<String, u64>, at: &str, shown: &Shown, rows: &mut Vec<Item>) {
        let Some(Folder { mut folders, documents: mut here, .. }) = all.remove(at) else { return };
        folders.sort_by_key(|f| (f.to_lowercase(), *f));
        for folder in folders {
            let open = shown.open.is_none_or(|open| open.contains(folder));
            rows.push(Item::Folder(folder.into(), open, all.get(folder).map_or(0, |f| f.count)));
            if open {
                fill(all, changed, folder, shown, rows);
            }
        }
        here.sort_by_cached_key(|d| (Reverse(changed.get(*d)), d.to_lowercase()));
        let most = if shown.open.is_none() { here.len() } else { shown.most.and_then(|m| m.get(at)).copied().unwrap_or(AT_ONCE) };
        rows.extend(here.iter().take(most).map(|d| Item::Document((*d).clone())));
        if here.len() > most {
            // The open one is always there.
            rows.extend(here[most..].iter().filter(|d| shown.document == Some(d.as_str())).map(|d| Item::Document((*d).clone())));
            rows.push(Item::More(at.into()));
        }
    }
    let mut out = Vec::new();
    fill(&mut all, changed, "", shown, &mut out);
    out
}

/// A number as it is read: 14,212.
pub fn number(n: usize) -> String {
    let all = n.to_string();
    let first = all.len() % 3;
    all.char_indices().fold(String::new(), |out, (at, c)| if at > 0 && at % 3 == first { out + "," + &c.to_string() } else { out + &c.to_string() })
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

fn words(text: &str) -> gtk::Label {
    gtk::Label::builder().label(text).xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build()
}

/// One row: its name, as far in as it is deep.
fn row(item: &Item, folders: bool) -> gtk::ListBoxRow {
    let built = gtk::ListBoxRow::builder().selectable(!matches!(item, Item::Folder(..) | Item::More(_)));
    match item {
        Item::Folder(name, open, count) => {
            let line = gtk::Box::new(gtk::Orientation::Horizontal, system::JOINED);
            line.set_margin_start(system::IN * name.matches('/').count() as i32);
            line.append(&gtk::Image::builder().icon_name(if *open { "pan-down-symbolic" } else { "pan-end-symbolic" }).pixel_size(system::SIGN).build());
            line.append(&words(leaf(name)));
            let count = gtk::Label::new(Some(&number(*count)));
            count.add_css_class("small");
            line.append(&count);
            built.child(&line).build()
        }
        Item::Document(name) => {
            let label = words(leaf(name));
            label.set_margin_start(system::IN * (name.matches('/').count() as i32 + i32::from(folders)));
            built.child(&label).build()
        }
        Item::More(_) | Item::Heading(_) => built.build(),
    }
}

impl Ui {
    /// The list, as the folder has it now. What is open stays open, and is not read again.
    pub fn list(&self) {
        let Some((documents, changed, notes)) = self.vault.borrow().as_ref().map(|v| (v.documents(), v.stamps(), v.adjustments())) else { return };
        self.notes.replace(notes);
        self.documents.replace(documents);
        self.changed_at.replace(changed);
        self.lay_out();
    }

    /// The same, if the folder has other documents in it than the list shows.
    pub fn list_again(&self) {
        let now = self.vault.borrow().as_ref().map(Vault::documents);
        if now.is_some_and(|now| now != *self.documents.borrow()) {
            self.list();
        }
    }

    fn now(&self) -> Vec<Item> {
        let (documents, changed) = (self.documents.borrow(), self.changed_at.borrow());
        let (open, unfolded, most) = (self.open.borrow(), self.unfolded.borrow(), self.most.borrow());
        rows(&documents, &changed, &Shown { open: Some(&unfolded), most: Some(&most), document: open.as_deref() })
    }

    fn lay_out(&self) {
        let items = self.now();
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

    /// The end of what is shown of a folder is near: show more of it.
    pub fn more(&self) {
        let port = self.scroll.vadjustment();
        let end = port.value() + 2.0 * port.page_size();
        let near = |at: usize| self.list.row_at_index(at as i32).and_then(|r| r.compute_bounds(&self.list)).is_some_and(|b| b.height() > 0.0 && f64::from(b.y()) < end && f64::from(b.y()) > port.value() - port.page_size());
        let next = self.items.borrow().iter().enumerate().find_map(|(at, item)| match item {
            Item::More(folder) if near(at) => Some((at, folder.clone())),
            _ => None,
        });
        let Some((at, folder)) = next else { return };
        *self.most.borrow_mut().entry(folder.clone()).or_insert(AT_ONCE) += AT_ONCE;
        let there: HashSet<String> = self.items.borrow().iter().filter_map(|i| if let Item::Document(d) = i { Some(d.clone()) } else { None }).collect();
        let all = self.now();
        let mut place = at;
        for item in &all {
            if matches!(item, Item::Document(d) if within(d) == folder && !there.contains(d)) {
                self.list.insert(&row(item, true), place as i32);
                self.items.borrow_mut().insert(place, item.clone());
                place += 1;
            }
        }
        if !all.contains(&Item::More(folder)) {
            self.items.borrow_mut().remove(place);
            if let Some(row) = self.list.row_at_index(place as i32) {
                self.list.remove(&row);
            }
        }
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
            let mut been = self.been.borrow_mut();
            been.retain(|b| b != name);
            been.push(name.into());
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
        self.most.borrow_mut().remove(folder);
        if let Some(changed) = self.vault.borrow().as_ref().map(Vault::stamps) {
            self.changed_at.replace(changed);
        }
        self.lay_out();
        if let Some(row) = self.list.row_at_index(at) {
            row.grab_focus();
        }
    }

    /// The folder a new document goes in.
    pub fn stand(&self, folder: &str) {
        self.here.replace(folder.into());
    }

    fn item(&self, at: i32) -> Option<Item> {
        self.items.borrow().get(usize::try_from(at).ok()?).cloned()
    }

    /// A row was clicked, or Enter pressed on it.
    pub fn pressed(self: &Rc<Self>, at: i32) {
        match self.item(at) {
            Some(Item::Folder(folder, ..)) => self.fold(&folder, at),
            // A click on a document is a wish to write in it. Walking the list with the arrows is not.
            Some(Item::Document(_)) => {
                self.sheet.view.grab_focus();
            }
            Some(Item::Heading(n)) => {
                let place = self.outlined.borrow().get(n).map(|h| h.0);
                if let Some(place) = place {
                    self.sheet.go(place);
                    self.sheet.view.grab_focus();
                }
            }
            Some(Item::More(_)) | None => {}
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
        rows(&self.documents.borrow(), &self.changed_at.borrow(), &Shown::default()).into_iter().filter_map(|i| if let Item::Document(name) = i { Some(name) } else { None }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(all: &[&str]) -> Vec<String> {
        all.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn folders_come_first_by_name_and_then_documents_newest_first() {
        let all = names(&["apples", "Plan", "Work/Board paper", "Work/2026/May", "ideas/Boat"]);
        let changed = BTreeMap::from([("Plan".to_string(), 9), ("apples".to_string(), 3)]);
        let folder = |name: &str, open, count| Item::Folder(name.into(), open, count);
        let document = |name: &str| Item::Document(name.into());
        let of = |open: &[&str]| rows(&all, &changed, &Shown { open: Some(&open.iter().map(|o| o.to_string()).collect()), ..Shown::default() });
        assert_eq!(of(&[]), [folder("ideas", false, 1), folder("Work", false, 2), document("Plan"), document("apples")]);
        assert_eq!(of(&["Work"]), [folder("ideas", false, 1), folder("Work", true, 2), folder("Work/2026", false, 1), document("Work/Board paper"), document("Plan"), document("apples")]);
        assert_eq!(rows(&all, &changed, &Shown::default()).len(), 8);
        // A folder whose name begins as another's is another folder.
        assert_eq!(rows(&names(&["Work/a", "Work 2/b"]), &changed, &Shown { open: Some(&HashSet::new()), ..Shown::default() }).len(), 2);
    }

    #[test]
    fn a_long_folder_shows_some_and_the_open_one_and_says_there_are_more() {
        let all: Vec<String> = (0..200).map(|n| format!("n{n:03}")).collect();
        let none = HashSet::new();
        let most = HashMap::from([(String::new(), 100)]);
        let of = |most, document| rows(&all, &BTreeMap::new(), &Shown { open: Some(&none), most, document });
        assert_eq!((of(None, None).len(), of(Some(&most), None).len()), (AT_ONCE + 1, 101));
        assert_eq!(of(None, Some("n150"))[AT_ONCE..], [Item::Document("n150".into()), Item::More(String::new())]);
        assert_eq!(of(None, Some("n003")).len(), AT_ONCE + 1);
    }

    #[test]
    fn a_number_is_shown_as_it_is_read() {
        assert_eq!([7, 318, 2940, 14212, 1234567].map(number), ["7", "318", "2,940", "14,212", "1,234,567"]);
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
