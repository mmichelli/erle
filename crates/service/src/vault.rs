//! The folder: an Obsidian vault, where every document is a plain note.
//!
//! The note is what the writer sees and may change anywhere. Beside it, under `.erle/`, is what
//! Erle needs to carry on: whose words each block is, and the journal. A note changed outside
//! Erle is taken as it is, and what differs becomes "by hand".
//!
//! A file is written whole or not at all: to a new file beside it, then moved into its place.

use erle_core::spine::{apply, Block, Kind, Op, Refused, Spine};
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct Vault {
    pub root: PathBuf,
}

#[derive(Debug, PartialEq)]
pub enum Trouble {
    /// A name that is not a note's name: empty, hidden, or with a path in it.
    Name,
    /// No note of that name, or one already there when a new one was asked for.
    NotThere,
    Taken,
    /// The change was refused, and why.
    Refused(Refused),
    /// The folder could not be read or written.
    Folder(String),
}

/// Notes that are Erle's own furniture, not documents.
const NOT_DOCUMENTS: [&str; 1] = ["Style sheet"];

fn folder(e: std::io::Error) -> Trouble {
    Trouble::Folder(e.to_string())
}

/// A note's name is its file name without `.md`: one name, in this folder, not hidden.
fn sound(name: &str) -> Result<&str, Trouble> {
    let name = name.trim();
    let bad = name.is_empty() || name.len() > 120 || name.starts_with('.') || name.contains(['/', '\\', '\0', ':']) || name == "..";
    if bad { Err(Trouble::Name) } else { Ok(name) }
}

fn write_whole(path: &Path, text: &str) -> Result<(), Trouble> {
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).map_err(folder)?;
    let mut new = tempfile::NamedTempFile::new_in(dir).map_err(folder)?;
    new.write_all(text.as_bytes()).map_err(folder)?;
    new.persist(path).map_err(|e| folder(e.error))?;
    Ok(())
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

impl Vault {
    fn note(&self, name: &str) -> PathBuf {
        self.root.join(format!("{name}.md"))
    }

    fn beside(&self, name: &str) -> PathBuf {
        self.root.join(".erle").join(format!("{name}.json"))
    }

    /// The documents: the notes directly in the folder.
    pub fn documents(&self) -> Vec<String> {
        notes(&self.root).into_iter().filter(|n| !NOT_DOCUMENTS.contains(&n.as_str())).collect()
    }

    /// The kinds of document: the notes in `Templates/Writing`.
    pub fn templates(&self) -> Vec<String> {
        notes(&self.root.join("Templates").join("Writing"))
    }

    /// What Erle kept for a note, and how many journal lines of it are already written down.
    fn kept(&self, name: &str) -> Spine {
        std::fs::read_to_string(self.beside(name)).ok().and_then(|k| Spine::kept(&k)).unwrap_or_default()
    }

    /// A document as it stands now: what Erle kept, with whatever was changed in the note since.
    pub fn open(&self, name: &str) -> Result<Spine, Trouble> {
        let name = sound(name)?;
        let markdown = std::fs::read_to_string(self.note(name)).map_err(|_| Trouble::NotThere)?;
        apply(&self.kept(name), &Op::Absorb { markdown }).map_err(Trouble::Refused)
    }

    /// Write the note, what is kept beside it, and the journal lines not yet written down.
    fn save(&self, name: &str, written: usize, now: &Spine, when: &str) -> Result<(), Trouble> {
        write_whole(&self.note(name), &now.markdown())?;
        write_whole(&self.beside(name), &now.keep())?;
        let lines = now.journal();
        // An undo takes a line away and puts one in its place, so there is always the last one.
        let from = written.min(lines.len().saturating_sub(1));
        let mut journal = std::fs::OpenOptions::new().create(true).append(true).open(self.root.join(".erle").join("journal.txt")).map_err(folder)?;
        for line in &lines[from..] {
            writeln!(journal, "{when}  {name}: {line}").map_err(folder)?;
        }
        Ok(())
    }

    /// A new document. With a template, it starts with the template's headings and nothing else.
    pub fn create(&self, name: &str, template: Option<&str>, when: &str) -> Result<Spine, Trouble> {
        let name = sound(name)?;
        if self.note(name).exists() {
            return Err(Trouble::Taken);
        }
        let mut spine = Spine::default();
        if let Some(template) = template {
            let template = sound(template)?;
            let from = std::fs::read_to_string(self.root.join("Templates").join("Writing").join(format!("{template}.md"))).map_err(|_| Trouble::NotThere)?;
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
        std::fs::create_dir_all(&dir).map_err(folder)?;
        let mut note = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(format!("{day}.md"))).map_err(folder)?;
        writeln!(note, "{time} {heard}\n").map_err(folder)
    }

    /// One change to a document, written down if it was allowed.
    pub fn change(&self, name: &str, op: &Op, when: &str) -> Result<Spine, Trouble> {
        let name = sound(name)?;
        let written = self.kept(name).journal().len();
        let now = apply(&self.open(name)?, op).map_err(Trouble::Refused)?;
        self.save(name, written, &now, when)?;
        Ok(now)
    }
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
        _ => return None,
    })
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
