//! The folder: an Obsidian vault, where every document is a plain note.
//!
//! The note is what the writer sees and may change anywhere. Beside it, under `.erle/`, is what
//! Erle needs to carry on: whose words each block is, and the journal. A note changed outside
//! Erle is taken as it is, and what differs becomes "by hand".
//!
//! A file is written whole or not at all: to a new file beside it, then moved into its place.

use erle_core::find::Looking;
use erle_core::merge::merge;
use erle_core::spine::{apply, Block, Kind, Op, Refused, Spine};
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct Vault {
    pub root: PathBuf,
}

/// What is kept for notes that are no longer there, and how each read.
pub struct Left(Vec<(PathBuf, String)>);

#[derive(Debug, PartialEq)]
pub enum Trouble {
    /// A name that is not a note's name: empty, hidden, or one that leaves the folder.
    Name,
    /// No note of that name, or one already there when a new one was asked for.
    NotThere,
    Taken,
    /// The part is not as the one asking saw it, and cannot be found by what it read.
    Changed,
    /// The change was refused, and why.
    Refused(Refused),
    /// The folder could not be read or written.
    Folder(String),
}

impl Trouble {
    /// What the service calls it. `erle_core::words` has the sentence.
    pub fn code(&self) -> &'static str {
        match self {
            Trouble::Name => "name",
            Trouble::NotThere => "not there",
            Trouble::Taken => "taken",
            Trouble::Changed => "changed",
            Trouble::Refused(refused) => refused.why(),
            Trouble::Folder(_) => "folder",
        }
    }
}

/// Notes that are Erle's own furniture, not documents, and folders full of them.
const NOT_DOCUMENTS: [&str; 2] = ["Style sheet", "Erle/Editor"];
const NOT_FOLDERS: [&str; 2] = ["Templates", "Walks"];

/// How many folders deep a document can be.
const DEEP: usize = 8;

fn folder(e: std::io::Error) -> Trouble {
    Trouble::Folder(e.to_string())
}

/// One name: not empty, not hidden, and with no path in it.
fn sound(name: &str) -> Result<&str, Trouble> {
    let name = name.trim();
    let bad = name.is_empty() || name.len() > 120 || name.starts_with('.') || name.contains(['/', '\\', '\0', ':']) || name == "..";
    if bad { Err(Trouble::Name) } else { Ok(name) }
}

/// A document's name is where it is in the folder, without `.md`: `Board paper`, or
/// `Work/Board paper` for one in a folder. Every part of it is sound.
fn placed(name: &str) -> Result<&str, Trouble> {
    let name = name.trim();
    let parts: Vec<&str> = name.split('/').collect();
    if parts.len() > DEEP + 1 || parts.iter().any(|part| sound(part) != Ok(*part)) {
        return Err(Trouble::Name);
    }
    // In any case: on some computers `templates` and `Templates` are one folder.
    let furniture = (parts.len() > 1 && NOT_FOLDERS.iter().any(|f| f.eq_ignore_ascii_case(parts[0]))) || NOT_DOCUMENTS.iter().any(|n| n.eq_ignore_ascii_case(name));
    if furniture { Err(Trouble::Name) } else { Ok(name) }
}

/// Whether `path`, or a folder on the way to it from `root`, is a link. A link can point out of
/// the folder, so nothing is read or written through one.
fn linked(root: &Path, path: &Path) -> bool {
    path.ancestors().take_while(|a| *a != root).any(|a| a.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()))
}

fn read(root: &Path, path: &Path) -> Option<String> {
    if linked(root, path) || !path.is_file() {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

fn write_whole(root: &Path, path: &Path, text: &str) -> Result<(), Trouble> {
    if linked(root, path) {
        return Err(Trouble::Name);
    }
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).map_err(folder)?;
    let mut new = tempfile::NamedTempFile::new_in(dir).map_err(folder)?;
    new.write_all(text.as_bytes()).map_err(folder)?;
    new.persist(path).map_err(|e| folder(e.error))?;
    Ok(())
}

/// Open a file to add lines to its end.
fn adding(root: &Path, path: &Path) -> Result<std::fs::File, Trouble> {
    if linked(root, path) {
        return Err(Trouble::Name);
    }
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).map_err(folder)?;
    std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(folder)
}

/// The names of the notes directly in `dir`, in order.
fn notes(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".md")).map(String::from))
        .filter(|n| !n.starts_with('.'))
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names
}

/// What was kept beside notes that are no longer there. `root` is where the notes of `dir` are.
fn left_behind(dir: &Path, root: &Path, deep: usize, all: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let (Ok(sort), Some(name)) = (entry.file_type(), entry.file_name().to_str().map(String::from)) else { continue };
        if sort.is_dir() && deep > 0 {
            left_behind(&entry.path(), &root.join(&name), deep - 1, all);
        } else if let (true, Some(note)) = (sort.is_file(), name.strip_suffix(".json")) {
            if root.join(format!("{note}.md")).symlink_metadata().is_err() {
                all.push(entry.path());
            }
        }
    }
}

/// The notes under `dir` that a document can be, named from the top of the folder. `at` is how
/// `dir` is called there: empty, or ending in a slash.
fn under(dir: &Path, at: &str, deep: usize, all: &mut Vec<String>) {
    all.extend(notes(dir).into_iter().map(|n| format!("{at}{n}")).filter(|n| placed(n) == Ok(n)));
    if deep == 0 {
        return;
    }
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        // A link is not a folder here, so the walk stays inside and comes to an end.
        if let (true, Some(name)) = (entry.file_type().is_ok_and(|t| t.is_dir()), entry.file_name().to_str()) {
            if sound(name) == Ok(name) {
                under(&entry.path(), &format!("{at}{name}/"), deep - 1, all);
            }
        }
    }
}

impl Vault {
    fn note(&self, name: &str) -> PathBuf {
        self.root.join(format!("{name}.md"))
    }

    fn beside(&self, name: &str) -> PathBuf {
        self.root.join(".erle").join(format!("{name}.json"))
    }

    /// The documents: the notes in the folder and in the folders in it.
    pub fn documents(&self) -> Vec<String> {
        let mut all = Vec::new();
        under(&self.root, "", DEEP, &mut all);
        all.retain(|n| !NOT_DOCUMENTS.contains(&n.as_str()));
        all.sort_by_key(|n| n.to_lowercase());
        all
    }

    /// The kinds of document: the notes in `Templates/Writing`.
    pub fn templates(&self) -> Vec<String> {
        notes(&self.root.join("Templates").join("Writing"))
    }

    /// What Erle kept for a note, and how many journal lines of it are already written down.
    fn kept(&self, name: &str) -> Spine {
        self.held(name, || self.left()).unwrap_or_default()
    }

    /// The same, or none if Erle never kept anything about it. A note that was renamed or moved
    /// in another program is known by its words: what was kept under the old name follows it.
    /// `left` is only asked for when that has to be looked into.
    fn held<L: std::borrow::Borrow<Left>>(&self, name: &str, left: impl FnOnce() -> L) -> Option<Spine> {
        let kept = |path: &Path| read(&self.root, path).and_then(|k| Spine::kept(&k));
        let beside = self.beside(name);
        if beside.symlink_metadata().is_ok() {
            return kept(&beside);
        }
        let stands = read(&self.root, &self.note(name)).filter(|text| !text.trim().is_empty())?;
        let left = left();
        // Read once more: another note may have taken it since `left` was looked for.
        let (old, spine) = left
            .borrow()
            .0
            .iter()
            .filter(|(_, read)| *read == stands)
            .find_map(|(old, _)| Some((old, kept(old).filter(|spine| spine.markdown() == stands)?)))?;
        if !linked(&self.root, &beside) && beside.parent().is_some_and(|dir| std::fs::create_dir_all(dir).is_ok()) {
            // If it cannot be moved it is found again the next time.
            let _ = std::fs::rename(old, &beside);
        }
        Some(spine)
    }

    /// What was kept for notes that were renamed or are gone. Finding it is a walk through all
    /// that is kept, so whoever asks about many notes in one go asks for this once.
    pub fn left(&self) -> Left {
        let mut left = Vec::new();
        left_behind(&self.root.join(".erle"), &self.root, DEEP, &mut left);
        Left(left.into_iter().filter_map(|old| read(&self.root, &old).and_then(|k| Spine::kept(&k)).map(|spine| (old, spine.markdown()))).collect())
    }

    /// Whose the parts of a document are when it reads `text`, for another computer that has it
    /// too. None for a note that is not a document. Where nothing is known all is by hand.
    pub fn marks(&self, name: &str, text: &str) -> Option<Spine> {
        self.marks_with(name, text, || self.left())
    }

    /// The same, for whoever asks about many.
    pub fn marks_with<L: std::borrow::Borrow<Left>>(&self, name: &str, text: &str, left: impl FnOnce() -> L) -> Option<Spine> {
        apply(&self.held(placed(name).ok()?, left).unwrap_or_default(), &Op::Absorb { markdown: text.into() }).ok()
    }

    /// A document as it stands now: what Erle kept, with whatever was changed in the note since.
    pub fn open(&self, name: &str) -> Result<Spine, Trouble> {
        let name = placed(name)?;
        let markdown = read(&self.root, &self.note(name)).ok_or(Trouble::NotThere)?;
        apply(&self.kept(name), &Op::Absorb { markdown }).map_err(Trouble::Refused)
    }

    /// Write the note and what is kept beside it.
    fn put_down(&self, name: &str, now: &Spine) -> Result<(), Trouble> {
        write_whole(&self.root, &self.note(name), &now.markdown())?;
        write_whole(&self.root, &self.beside(name), &now.keep())
    }

    /// Write the note, what is kept beside it, and the journal lines not yet written down.
    fn save(&self, name: &str, written: usize, now: &Spine, when: &str) -> Result<(), Trouble> {
        self.put_down(name, now)?;
        let lines = now.journal();
        // An undo takes a line away and puts one in its place, so there is always the last one.
        let from = written.min(lines.len().saturating_sub(1));
        let mut journal = adding(&self.root, &self.root.join(".erle").join("journal.txt"))?;
        for line in &lines[from..] {
            writeln!(journal, "{when}  {name}: {line}").map_err(folder)?;
        }
        Ok(())
    }

    /// A new document. With a template, it starts with the template's headings and nothing else.
    pub fn create(&self, name: &str, template: Option<&str>, when: &str) -> Result<Spine, Trouble> {
        let name = placed(name)?;
        if self.note(name).symlink_metadata().is_ok() {
            return Err(Trouble::Taken);
        }
        let mut spine = Spine::default();
        if let Some(template) = template {
            let template = sound(template)?;
            let from = read(&self.root, &self.root.join("Templates").join("Writing").join(format!("{template}.md"))).ok_or(Trouble::NotThere)?;
            let read = apply(&Spine::default(), &Op::Absorb { markdown: from }).map_err(Trouble::Refused)?;
            for heading in read.blocks().iter().filter(|b| b.level > 0) {
                let after = spine.blocks().last().map(|b| b.id);
                spine = apply(&spine, &Op::Add { after, level: heading.level, text: heading.text.clone(), kind: Kind::Hand }).map_err(Trouble::Refused)?;
            }
        }
        self.save(name, 0, &spine, when)?;
        Ok(spine)
    }

    /// What was heard, kept as it was heard, in the day's note under `Walks`. What a document
    /// leaves out is still here.
    pub fn heard(&self, when: &str, heard: &str) -> Result<(), Trouble> {
        let (day, time) = when.split_once(' ').unwrap_or((when, ""));
        let dir = self.root.join("Walks");
        let mut note = adding(&self.root, &dir.join(format!("{day}.md")))?;
        writeln!(note, "{time} {heard}\n").map_err(folder)
    }

    /// When each document last changed, in milliseconds since 1970: one small answer tells a
    /// phone or a window which documents to read again.
    pub fn stamps(&self) -> std::collections::BTreeMap<String, u64> {
        self.documents().into_iter().filter_map(|name| self.stamp(&name).map(|at| (name, at))).collect()
    }

    /// The documents, the one that changed last first.
    pub fn newest(&self) -> Vec<String> {
        let mut all: Vec<(String, u64)> = self.stamps().into_iter().collect();
        all.sort_by_key(|(_, at)| std::cmp::Reverse(*at));
        all.into_iter().map(|(name, _)| name).collect()
    }

    /// The documents with what is looked for in them, no more than `most`, each with the line it
    /// is in: those that answer best first, and of those the newest.
    pub fn find(&self, looking: &Looking, most: usize) -> Vec<(String, String)> {
        /// How many are read before it is seen whether that is enough.
        const AT_ONCE: usize = 1024;
        let look = |name: &String| looking.line(&read(&self.root, &self.note(name))?).map(|(how, line)| (how, name.clone(), line));
        let hands = std::thread::available_parallelism().map_or(4, |n| n.get());
        let mut found = Vec::new();
        for some in self.newest().chunks(AT_ONCE) {
            std::thread::scope(|work| {
                let parts: Vec<_> = some.chunks(some.len().div_ceil(hands)).map(|part| work.spawn(move || part.iter().filter_map(look).collect::<Vec<_>>())).collect();
                found.extend(parts.into_iter().flat_map(|part| part.join().unwrap_or_default()));
            });
            if found.iter().filter(|(how, ..)| *how == 0).count() >= most {
                break;
            }
        }
        found.sort_by_key(|(how, ..)| *how);
        found.into_iter().take(most).map(|(_, name, line)| (name, line)).collect()
    }

    /// The same, of one document.
    pub fn stamp(&self, name: &str) -> Option<u64> {
        let changed = std::fs::metadata(self.note(placed(name).ok()?)).and_then(|m| m.modified()).ok()?;
        Some(u64::try_from(changed.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis()).unwrap_or(u64::MAX))
    }

    /// One change to a part by someone who saw it reading `was`: a phone, a window. The
    /// document may have changed since. Nothing that changed is written over. The part is
    /// found by what it read. If it reads so no longer, a rewrite is added beside it (and the
    /// answer says so), and any other change is refused as `Changed`.
    pub fn change_as_seen(&self, name: &str, op: &Op, was: &str, when: &str) -> Result<(Spine, bool), Trouble> {
        let doc = self.open(name)?;
        let aimed = match op {
            Op::Rework { id, .. } | Op::Cut { id } | Op::Move { id, .. } | Op::Promote { id, .. } => *id,
            Op::Add { .. } | Op::Undo | Op::Redo | Op::Absorb { .. } | Op::Answer { .. } => return self.change(name, op, when).map(|doc| (doc, false)),
        };
        let same = |b: &&Block| b.text == was;
        let found = doc.blocks().iter().filter(|b| b.id == aimed).find(same).or_else(|| doc.blocks().iter().find(same)).map(|b| b.id);
        let (op, beside) = match (found, op) {
            (Some(id), Op::Rework { text, kind, .. }) => (Op::Rework { id, text: text.clone(), kind: *kind }, false),
            (Some(id), Op::Cut { .. }) => (Op::Cut { id }, false),
            (Some(id), Op::Move { after, .. }) => (Op::Move { id, after: *after }, false),
            (Some(id), Op::Promote { level, .. }) => (Op::Promote { id, level: *level }, false),
            (None, Op::Rework { text, kind, .. }) => {
                let after = doc.blocks().iter().find(|b| b.id == aimed).or(doc.blocks().last()).map(|b| b.id);
                (Op::Add { after, level: 0, text: text.clone(), kind: *kind }, true)
            }
            _ => return Err(Trouble::Changed),
        };
        self.change(name, &op, when).map(|doc| (doc, beside))
    }

    /// Every note in the folder and when it last changed: the documents, and the notes that
    /// are not documents too (the style sheet, templates, what was heard on walks). For a
    /// computer that keeps its whole folder the same as this one.
    pub fn every(&self) -> std::collections::BTreeMap<String, u64> {
        fn walk(dir: &Path, at: &str, deep: usize, all: &mut Vec<String>) {
            all.extend(notes(dir).into_iter().filter(|n| sound(n) == Ok(n)).map(|n| format!("{at}{n}")));
            if deep == 0 {
                return;
            }
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if let (true, Some(name)) = (entry.file_type().is_ok_and(|t| t.is_dir()), entry.file_name().to_str()) {
                    if sound(name) == Ok(name) {
                        walk(&entry.path(), &format!("{at}{name}/"), deep - 1, all);
                    }
                }
            }
        }
        let mut all = Vec::new();
        walk(&self.root, "", DEEP, &mut all);
        let stamp = |name: &String| {
            let changed = std::fs::metadata(self.root.join(format!("{name}.md"))).and_then(|m| m.modified()).ok()?;
            Some(u64::try_from(changed.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis()).unwrap_or(u64::MAX))
        };
        all.into_iter().filter_map(|name| stamp(&name).map(|at| (name, at))).collect()
    }

    /// Where any note is, a document or not: every part of its name sound, and not too deep.
    fn anywhere(&self, name: &str) -> Result<PathBuf, Trouble> {
        let parts: Vec<&str> = name.split('/').collect();
        if parts.len() > DEEP + 1 || parts.iter().any(|part| sound(part) != Ok(*part)) {
            return Err(Trouble::Name);
        }
        Ok(self.note(name))
    }

    /// A document as it stands in the folder, letter for letter. None if there is none.
    pub fn text(&self, name: &str) -> Result<Option<String>, Trouble> {
        Ok(read(&self.root, &self.note(placed(name)?)))
    }

    /// Any note as it stands in the folder, letter for letter. None if there is none.
    pub fn whole(&self, name: &str) -> Result<Option<String>, Trouble> {
        Ok(read(&self.root, &self.anywhere(name)?))
    }

    /// Put any note in the folder as it reads on another computer, if it still reads `was` here
    /// ("" for one that is not here). If it reads otherwise, nothing is written and what stands
    /// is given back. Erle takes a document in when it is next opened, as it does a change made
    /// in any other program. `theirs` is whose the parts are, where that computer knows.
    pub fn put(&self, name: &str, was: &str, now: &str, theirs: Option<&Spine>) -> Result<Option<String>, Trouble> {
        let path = self.anywhere(name)?;
        match read(&self.root, &path) {
            Some(stands) if stands != was => Ok(Some(stands)),
            None if path.symlink_metadata().is_ok() => Err(Trouble::Folder("the note could not be read".into())),
            // The same words, and only more known about them: a note that is gone stays gone.
            None if was == now && !now.is_empty() => Ok(None),
            _ => {
                let known = theirs.filter(|_| placed(name).is_ok()).map(|theirs| self.kept(name).received(now, theirs));
                if was != now || now.is_empty() {
                    write_whole(&self.root, &path, now)?;
                }
                known.map_or(Ok(()), |known| write_whole(&self.root, &self.beside(name), &known.keep())).map(|()| None)
            }
        }
    }

    /// Take a note away, if it still reads `was`; if not, what stands is given back. It is not
    /// deleted but moved to `.trash`, where Obsidian moves what is thrown away in it.
    pub fn put_away(&self, name: &str, was: &str) -> Result<Option<String>, Trouble> {
        let path = self.anywhere(name)?;
        match read(&self.root, &path) {
            Some(stands) if stands != was => return Ok(Some(stands)),
            None if path.symlink_metadata().is_ok() => return Err(Trouble::Folder("the note could not be read".into())),
            None => return Ok(None),
            Some(_) => {}
        }
        let trash = self.root.join(".trash");
        let to = std::iter::once(format!("{name}.md")).chain((2..).map(|n| format!("{name} {n}.md"))).map(|n| trash.join(n)).find(|to| to.symlink_metadata().is_err()).ok_or(Trouble::Name)?;
        if linked(&self.root, &to) {
            return Err(Trouble::Name);
        }
        std::fs::create_dir_all(to.parent().unwrap_or(&trash)).map_err(folder)?;
        std::fs::rename(&path, &to).map_err(folder)?;
        // A folder that was renamed elsewhere does not stay behind empty. One that is not empty
        // is not removed by this.
        for dir in path.ancestors().skip(1).take_while(|dir| *dir != self.root) {
            if std::fs::remove_dir(dir).is_err() {
                break;
            }
        }
        Ok(None)
    }

    /// Take a document away, as `put_away` does, and write in the journal that it went.
    pub fn take_away(&self, name: &str, was: &str, when: &str) -> Result<(), Trouble> {
        let name = placed(name)?;
        match self.put_away(name, was)? {
            None => self.noted(when, &format!("{name}: taken away, to .trash")),
            Some(_) => Err(Trouble::Changed),
        }
    }

    /// One change to a document, written down if it was allowed.
    pub fn change(&self, name: &str, op: &Op, when: &str) -> Result<Spine, Trouble> {
        let name = placed(name)?;
        let written = self.kept(name).journal().len();
        let now = apply(&self.open(name)?, op).map_err(Trouble::Refused)?;
        self.save(name, written, &now, when)?;
        Ok(now)
    }

    /// Write down what the writer typed in the note. `was` is the note as it read when the typing
    /// began. If it reads so no longer, somebody else has written in it since: nothing is
    /// written, and what stands there now is given back to be brought together with what was typed.
    pub fn write(&self, name: &str, was: &str, now: &str, when: &str) -> Result<Written, Trouble> {
        self.write_as(Kind::Hand, name, was, now, when)
    }

    fn write_as(&self, kind: Kind, name: &str, was: &str, now: &str, when: &str) -> Result<Written, Trouble> {
        let name = placed(name)?;
        let path = self.note(name);
        match read(&self.root, &path) {
            Some(stands) if stands != was => return Ok(Written::Changed(stands)),
            None if path.symlink_metadata().is_ok() => return Err(Trouble::Folder("the note could not be read".into())),
            _ => {} // as it was, or gone: what was typed is not lost with it
        }
        let kept = self.kept(name);
        let before = apply(&kept, &Op::Absorb { markdown: was.into() }).map_err(Trouble::Refused)?;
        let typed = before.written(now, kind);
        // The journal says it once for a run of typing, not each time it is written down.
        if typed.journal().len() > kept.journal().len() {
            self.save(name, kept.journal().len(), &typed, when)?;
        } else {
            self.put_down(name, &typed)?;
        }
        Ok(Written::Down(typed))
    }

    /// The same, from somebody who was away while the note changed, as a phone is: what they
    /// wrote and what stands there now are brought together, and that is written. `kind` is whose
    /// words they are: typed there, or the editor's and accepted there.
    pub fn write_together(&self, kind: Kind, name: &str, was: &str, now: &str, when: &str) -> Result<Spine, Trouble> {
        let (mut was, mut now) = (was.to_string(), now.to_string());
        for again in 0..5 {
            match self.write_as(kind, name, &was, &now, when)? {
                Written::Down(doc) => return Ok(doc),
                // Some programs empty a note and then write it. Emptied is looked at twice.
                Written::Changed(stands) if stands.is_empty() && again == 0 => std::thread::sleep(std::time::Duration::from_millis(50)),
                Written::Changed(stands) => {
                    now = merge(&was, &now, &stands);
                    was = stands;
                }
            }
        }
        Err(Trouble::Folder("the note does not stand still".into()))
    }
}

/// What came of writing down what was typed.
#[derive(Debug, PartialEq)]
pub enum Written {
    Down(Spine),
    /// Not written: the note was changed elsewhere, and reads like this now.
    Changed(String),
}

/// The notes an assistant may read and write to adjust how Erle behaves. Nothing else.
///
/// `Style sheet`, `Erle/Editor`, and `Templates/Writing/<name>`.
fn adjustable(note: &str) -> Result<String, Trouble> {
    let note = note.trim().trim_end_matches(".md");
    match note {
        "Style sheet" | "Erle/Editor" => Ok(note.to_string()),
        _ => match note.strip_prefix("Templates/Writing/") {
            Some(name) => Ok(format!("Templates/Writing/{}", sound(name)?)),
            None => Err(Trouble::Name),
        },
    }
}

impl Vault {
    /// The notes that adjust Erle, those that exist and those that could.
    pub fn adjustments(&self) -> Vec<String> {
        let mut all = vec!["Style sheet".to_string(), "Erle/Editor".to_string()];
        all.extend(self.templates().into_iter().map(|t| format!("Templates/Writing/{t}")));
        all
    }

    pub fn adjustment(&self, note: &str) -> Result<String, Trouble> {
        let note = adjustable(note)?;
        read(&self.root, &self.root.join(format!("{note}.md"))).ok_or(Trouble::NotThere)
    }

    fn before(&self, note: &str) -> PathBuf {
        self.root.join(".erle").join("before").join(format!("{}.md", note.replace('/', " - ")))
    }

    fn noted(&self, when: &str, line: &str) -> Result<(), Trouble> {
        let mut journal = adding(&self.root, &self.root.join(".erle").join("journal.txt"))?;
        writeln!(journal, "{when}  {line}").map_err(folder)
    }

    /// An assistant writes one of the notes that adjust Erle. What stood there is kept, so the
    /// change can be taken back, and the journal says an assistant did it.
    pub fn adjust(&self, note: &str, text: &str, when: &str) -> Result<(), Trouble> {
        self.adjust_by(note, text, when, "by an assistant")
    }

    /// The writer, or an assistant, writes one of the notes that adjust Erle. The journal says who.
    pub fn adjust_by(&self, note: &str, text: &str, when: &str, who: &str) -> Result<(), Trouble> {
        let note = adjustable(note)?;
        if text.trim().is_empty() || text.len() > 20_000 {
            return Err(Trouble::Refused(Refused::Empty));
        }
        let path = self.root.join(format!("{note}.md"));
        match read(&self.root, &path) {
            Some(was) => write_whole(&self.root, &self.before(&note), &was)?,
            None => drop(std::fs::remove_file(self.before(&note))), // there was nothing: taking back removes it
        }
        write_whole(&self.root, &path, text)?;
        self.noted(when, &format!("{note}: written {who}, {} lines", text.lines().count()))
    }

    /// Put back what stood in a note before an assistant last wrote it.
    pub fn take_back(&self, note: &str, when: &str) -> Result<(), Trouble> {
        let note = adjustable(note)?;
        let path = self.root.join(format!("{note}.md"));
        if linked(&self.root, &path) || !path.is_file() {
            return Err(Trouble::NotThere);
        }
        match read(&self.root, &self.before(&note)) {
            Some(was) => {
                write_whole(&self.root, &path, &was)?;
                std::fs::remove_file(self.before(&note)).map_err(folder)?;
            }
            None => std::fs::remove_file(&path).map_err(folder)?,
        }
        self.noted(when, &format!("{note}: the last change taken back"))
    }
}

/// The time for a journal line, in UTC: "2026-12-26 10:55".
pub fn clock() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = (secs / 86400, secs % 86400);
    // Days since 1970 to a date: Howard Hinnant's civil_from_days.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", rest / 3600, rest % 3600 / 60)
}

/// A change, as the phone sends it: `{"add": {"after": 3, "level": 0, "text": "…", "kind": "said"}}`.
pub fn op(v: &serde_json::Value) -> Option<Op> {
    let (what, with) = v.as_object()?.iter().next()?;
    let id = |key: &str| with.get(key).and_then(|n| n.as_u64()).and_then(|n| u32::try_from(n).ok());
    let after = || match with.get("after") {
        None | Some(serde_json::Value::Null) => Some(None),
        Some(n) => n.as_u64().and_then(|n| u32::try_from(n).ok()).map(Some),
    };
    let level = || with.get("level").map_or(Some(0), |l| l.as_u64().and_then(|l| u8::try_from(l).ok()));
    let text = || with.get("text").and_then(|t| t.as_str()).map(String::from);
    let kind = || with.get("kind").and_then(|k| k.as_str()).and_then(Kind::named);
    Some(match what.as_str() {
        "add" => Op::Add { after: after()?, level: level()?, text: text()?, kind: kind()? },
        "rework" => Op::Rework { id: id("id")?, text: text()?, kind: kind()? },
        "move" => Op::Move { id: id("id")?, after: after()? },
        "promote" => Op::Promote { id: id("id")?, level: level()? },
        "cut" => Op::Cut { id: id("id")? },
        "undo" => Op::Undo,
        "redo" => Op::Redo,
        _ => return None,
    })
}

/// A change, as it is asked of the service: what `op` reads back.
pub fn asked(op: &Op) -> serde_json::Value {
    use serde_json::json;
    match op {
        Op::Add { after, level, text, kind } => json!({"add": {"after": after, "level": level, "text": text, "kind": kind.name()}}),
        Op::Rework { id, text, kind } => json!({"rework": {"id": id, "text": text, "kind": kind.name()}}),
        Op::Move { id, after } => json!({"move": {"id": id, "after": after}}),
        Op::Promote { id, level } => json!({"promote": {"id": id, "level": level}}),
        Op::Cut { id } => json!({"cut": {"id": id}}),
        Op::Redo => json!({"redo": {}}),
        // The note changing outside is seen by whoever reads it; it is not asked for.
        // And an answer is taken where it was asked for.
        Op::Undo | Op::Absorb { .. } | Op::Answer { .. } => json!({"undo": {}}),
    }
}

/// A document, as the phone is told it.
pub fn told(name: &str, spine: &Spine) -> serde_json::Value {
    let block = |b: &Block| serde_json::json!({"id": b.id, "kind": b.kind.name(), "level": b.level, "text": b.text});
    let whose: serde_json::Map<String, serde_json::Value> = spine.whose().iter().map(|(k, n)| (k.name().to_string(), (*n).into())).collect();
    let journal = spine.journal();
    serde_json::json!({
        "name": name,
        "blocks": spine.blocks().iter().map(block).collect::<Vec<_>>(),
        "whose": whose,
        "journal": journal[journal.len().saturating_sub(20)..],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a real note has in it.
    const REAL: &str = "---\ntags: [x]\n---\n\n# Pricing\nUnder the heading.\n\n- a\n- b\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```sh\necho one\n\necho two\n```\n\nLast line, no break";

    #[test]
    fn a_change_to_a_part_that_changed_meanwhile_writes_over_nothing() {
        let disk = tempfile::tempdir().unwrap();
        let vault = Vault { root: disk.path().to_path_buf() };
        std::fs::write(disk.path().join("Doc.md"), "First part here.\n\nSecond part here.\n").unwrap();
        let seen = vault.open("Doc").unwrap();
        let second = seen.blocks()[1].id;
        let hand = |text: &str| Op::Rework { id: second, text: text.into(), kind: Kind::Hand };

        // A paragraph lands above it elsewhere: the part is found by what it read.
        std::fs::write(disk.path().join("Doc.md"), "New from the phone.\n\nFirst part here.\n\nSecond part here.\n").unwrap();
        let (doc, beside) = vault.change_as_seen("Doc", &hand("Second part, rewritten."), "Second part here.", "then").unwrap();
        assert!(!beside);
        assert_eq!(doc.markdown(), "New from the phone.\n\nFirst part here.\n\nSecond part, rewritten.\n");

        // The part itself was changed elsewhere: the rewrite goes beside it, and both stand.
        std::fs::write(disk.path().join("Doc.md"), "New from the phone.\n\nFirst part here.\n\nSecond part, changed in Obsidian.\n").unwrap();
        let (doc, beside) = vault.change_as_seen("Doc", &hand("Mine."), "Second part, rewritten.", "then").unwrap();
        assert!(beside);
        let texts: Vec<&str> = doc.blocks().iter().map(|b| b.text.as_str()).collect();
        assert!(texts.contains(&"Second part, changed in Obsidian.") && texts.contains(&"Mine."), "{texts:?}");

        // Cutting what is no longer what was seen is refused, and nothing changes.
        let before = std::fs::read_to_string(disk.path().join("Doc.md")).unwrap();
        assert!(matches!(vault.change_as_seen("Doc", &Op::Cut { id: second }, "Second part, rewritten.", "then"), Err(Trouble::Changed)));
        assert_eq!(std::fs::read_to_string(disk.path().join("Doc.md")).unwrap(), before);
    }

    #[test]
    fn a_change_asked_of_the_service_is_read_back_as_the_same_change() {
        for change in [
            Op::Add { after: Some(3), level: 2, text: "A heading".into(), kind: Kind::Hand },
            Op::Add { after: None, level: 0, text: "said".into(), kind: Kind::Said },
            Op::Rework { id: 1, text: "other words".into(), kind: Kind::Edited },
            Op::Move { id: 2, after: None },
            Op::Move { id: 2, after: Some(0) },
            Op::Promote { id: 4, level: 1 },
            Op::Cut { id: 5 },
            Op::Undo,
            Op::Redo,
        ] {
            assert_eq!(op(&asked(&change)), Some(change));
        }
    }

    #[test]
    fn a_note_written_by_hand_keeps_every_byte_through_a_change_and_its_undo() {
        let disk = tempfile::tempdir().unwrap();
        let vault = Vault { root: disk.path().to_path_buf() };
        let note = disk.path().join("Real.md");
        std::fs::write(&note, REAL).unwrap();
        assert_eq!(vault.open("Real").unwrap().markdown(), REAL);
        assert_eq!(std::fs::read_to_string(&note).unwrap(), REAL, "opening writes nothing");

        vault.change("Real", &Op::Add { after: None, level: 0, text: "New first line".into(), kind: Kind::Hand }, "then").unwrap();
        assert_eq!(std::fs::read_to_string(&note).unwrap(), REAL.replacen("---\n\n", "---\n\nNew first line\n\n", 1));
        vault.change("Real", &Op::Undo, "then").unwrap();
        assert_eq!(std::fs::read_to_string(&note).unwrap(), REAL, "and undo puts back every byte");

        // Something said into it, then an edit in Obsidian elsewhere in the note, then undo:
        // refused, and nothing is written.
        let last = vault.open("Real").unwrap().blocks().last().unwrap().id;
        vault.change("Real", &Op::Add { after: Some(last), level: 0, text: "said at the end".into(), kind: Kind::Said }, "then").unwrap();
        let edited = std::fs::read_to_string(&note).unwrap().replace("- a\n- b", "- a\n- b\n- c");
        std::fs::write(&note, &edited).unwrap();
        assert!(vault.change("Real", &Op::Undo, "then").is_err());
        assert_eq!(std::fs::read_to_string(&note).unwrap(), edited);
        let doc = vault.open("Real").unwrap();
        assert_eq!(doc.blocks().last().unwrap().kind, Kind::Said, "what was not touched by hand is still whose it was");
    }

    #[test]
    fn what_is_typed_is_written_down_and_never_over_what_somebody_else_wrote() {
        let disk = tempfile::tempdir().unwrap();
        let vault = Vault { root: disk.path().to_path_buf() };
        let note = disk.path().join("Real.md");
        std::fs::write(&note, REAL).unwrap();
        vault.change("Real", &Op::Add { after: Some(vault.open("Real").unwrap().blocks().last().unwrap().id), level: 0, text: "said".into(), kind: Kind::Said }, "then").unwrap();
        let was = std::fs::read_to_string(&note).unwrap();

        // Typed in three goes.
        let mut before = was.clone();
        for word in ["Under", "Right under", "Right here under"] {
            let now = was.replace("Under the heading", &format!("{word} the heading"));
            assert!(matches!(vault.write("Real", &before, &now, "then").unwrap(), Written::Down(_)));
            assert_eq!(std::fs::read_to_string(&note).unwrap(), now);
            before = now;
        }
        assert_eq!(vault.open("Real").unwrap().blocks().last().unwrap().kind, Kind::Said);
        let journal = std::fs::read_to_string(disk.path().join(".erle/journal.txt")).unwrap();
        assert_eq!(journal.matches("Real: by hand\n").count(), 1, "{journal}");

        // Changed elsewhere since: not written over.
        let theirs = format!("{before}\nfrom Obsidian\n");
        std::fs::write(&note, &theirs).unwrap();
        assert_eq!(vault.write("Real", &before, "mine", "then").unwrap(), Written::Changed(theirs.clone()));
        assert_eq!(std::fs::read_to_string(&note).unwrap(), theirs);

        // Deleted elsewhere while something was being typed: what was typed is written.
        std::fs::remove_file(&note).unwrap();
        vault.write("Real", &theirs, "mine", "then").unwrap();
        assert_eq!(std::fs::read_to_string(&note).unwrap(), "mine");
        // A note that cannot be read is not written over.
        std::fs::write(&note, [0xff, 0xfe]).unwrap();
        assert!(vault.write("Real", "mine", "more", "then").is_err());
        assert_eq!(std::fs::read(&note).unwrap(), [0xff, 0xfe]);
    }

    #[test]
    fn a_document_can_be_in_a_folder_and_nothing_else_can() {
        let disk = tempfile::tempdir().unwrap();
        let vault = Vault { root: disk.path().to_path_buf() };
        let put = |name: &str| {
            let path = disk.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "Words.\n").unwrap();
        };
        for name in ["Plan.md", "Work/Board paper.md", "Work/2026/May.md", "Work/list.txt", "Erle/Ideas.md", "Erle/Editor.md", "Style sheet.md", "Templates/Writing/Memo.md", "Walks/2026-12-26.md", ".obsidian/x.md", "Work/.trash/Old.md"] {
            put(name);
        }
        assert_eq!(vault.documents(), ["Erle/Ideas", "Plan", "Work/2026/May", "Work/Board paper"]);
        for name in vault.documents() {
            assert_eq!(vault.open(&name).unwrap().markdown(), "Words.\n");
        }
        // Written where it is, with what Erle keeps in the same place beside it.
        assert!(matches!(vault.write("Work/Board paper", "Words.\n", "Words. More.\n", "then"), Ok(Written::Down(_))));
        assert!(disk.path().join(".erle/Work/Board paper.json").is_file());
        vault.create("New folder/Boat", None, "then").unwrap();
        assert!(vault.documents().contains(&"New folder/Boat".to_string()));

        for name in ["", "/", "a/", "/a", "a//b", "../a", "a/../b", "a/./b", "a/.b", ".erle/journal", "a/b\\c", "a / b", "Templates/Writing/Memo", "templates/x", "Walks/2026-12-26", "Erle/Editor", "erle/editor"] {
            assert_eq!(vault.open(name).unwrap_err(), Trouble::Name, "{name}");
            assert_eq!(vault.create(name, None, "then").unwrap_err(), Trouble::Name, "{name}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn nothing_is_read_or_written_through_a_link() {
        let outside = tempfile::tempdir().unwrap();
        let disk = tempfile::tempdir().unwrap();
        let vault = Vault { root: disk.path().to_path_buf() };
        std::fs::write(outside.path().join("secret.md"), "a secret").unwrap();
        std::os::unix::fs::symlink(outside.path().join("secret.md"), disk.path().join("Link.md")).unwrap();
        std::os::unix::fs::symlink(outside.path().join("secret.md"), disk.path().join("Style sheet.md")).unwrap();
        std::os::unix::fs::symlink(outside.path(), disk.path().join("Templates")).unwrap();
        std::os::unix::fs::symlink(outside.path(), disk.path().join("Out")).unwrap();

        assert!(vault.documents().is_empty(), "neither a linked note nor one in a linked folder");
        assert!(matches!(vault.open("Out/secret"), Err(Trouble::NotThere)));
        assert!(vault.create("Out/New", None, "then").is_err());
        assert!(matches!(vault.open("Link"), Err(Trouble::NotThere)));
        assert!(vault.change("Link", &Op::Add { after: None, level: 0, text: "x".into(), kind: Kind::Hand }, "then").is_err());
        assert!(matches!(vault.create("Link", None, "then"), Err(Trouble::Taken)));
        assert!(vault.create("New", Some("secret"), "then").is_err(), "a template folder that is a link is not read");
        assert!(vault.adjustment("Style sheet").is_err());
        assert!(vault.adjust("Style sheet", "x = y", "then").is_err());
        assert!(vault.adjust("Templates/Writing/New kind", "# A", "then").is_err());
        assert!(vault.take_back("Style sheet", "then").is_err());
        assert_eq!(std::fs::read_to_string(outside.path().join("secret.md")).unwrap(), "a secret");
        assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 1, "and nothing new is out there");
        assert!(disk.path().join("Link.md").symlink_metadata().unwrap().file_type().is_symlink(), "the link is left as it was");
    }

    #[test]
    fn words_are_found_inside_documents_newest_first_with_their_line() {
        let disk = tempfile::tempdir().unwrap();
        let vault = Vault { root: disk.path().to_path_buf() };
        std::fs::create_dir_all(disk.path().join("Work")).unwrap();
        std::fs::create_dir_all(disk.path().join("Walks")).unwrap();
        for (n, (name, text)) in [("Old", "# Ærlige Priser\n"), ("Work/Board", "One.\n\nThere is quite a lot to say before anybody gets to the prices in April.\n"), ("Other", "Nothing.\n"), ("Walks/2026-12-26", "prices\n")].into_iter().enumerate() {
            let path = disk.path().join(format!("{name}.md"));
            std::fs::write(&path, text).unwrap();
            let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1000 + n as u64);
            std::fs::File::options().append(true).open(path).unwrap().set_modified(at).unwrap();
        }
        assert_eq!(vault.newest(), ["Other", "Work/Board", "Old"]);
        let find = |typed: &str, most| vault.find(&Looking::of(typed).unwrap(), most);
        assert_eq!(find("PRI", 9), [("Work/Board".into(), "…before anybody gets to the prices in April.".into()), ("Old".to_string(), "Ærlige Priser".to_string())]);
        assert_eq!(find("april prices", 9).len(), 1);
        assert_eq!((find("pri", 1).len(), find("zebra", 9).len()), (1, 0));
    }
}
