//! Several people on one server. The owner has the key and the folder it was started with.
//! Everybody else is added by name (`erle add Kari`), with a key and a folder of their own. They
//! share what hears, tidies and reads, and nothing they write. What this promises is in
//! `spec/People.tla`.
//!
//! The file that says who they are holds what each key is known by, and no key.

use crate::near::Near;
use crate::{short, App};
use erle_core::pipe::Keys;
use erle_core::typing::Landed;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// Finding by meaning, in this folder.
pub type Finds = Arc<dyn Fn(PathBuf) -> Arc<Near> + Send + Sync>;

pub struct People {
    /// A line for each: what their key is known by, and their name.
    file: PathBuf,
    /// Where their folders are, each under its person's name.
    home: PathBuf,
    finds: Option<Finds>,
    /// Those who have been here since this started, by what their key is known by.
    here: Mutex<HashMap<String, Arc<App>>>,
}

/// What a guest may ask for: what is done with their own words and in their own folder. All else
/// is for the owner, whose computer this is.
pub fn may(path: &str) -> bool {
    matches!(path, "/check" | "/edit" | "/ask" | "/editor" | "/transcribe" | "/docs" | "/docs/find" | "/note" | "/note/change" | "/note/back")
        || path == "/doc"
        || path.starts_with("/doc/")
        || matches!(path, "/follow/list" | "/follow/text" | "/follow/write" | "/follow/away" | "/follow/editor" | "/follow/read" | "/follow/hear" | "/follow/clean")
}

struct NoKeys;
impl Keys for NoKeys {
    fn put(&self, _: &str) -> Landed {
        Landed::Nowhere
    }
}

/// Where a person's settings are, and where what programs keep for them is.
fn places() -> Option<(PathBuf, PathBuf)> {
    let set = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    let windows = |name: &str| set(name).filter(|_| cfg!(windows));
    let settings = set("XDG_CONFIG_HOME").or_else(|| windows("APPDATA")).or_else(|| Some(set("HOME")?.join(".config")))?;
    let kept = set("XDG_DATA_HOME").or_else(|| windows("LOCALAPPDATA")).or_else(|| Some(set("HOME")?.join(".local/share")))?;
    Some((settings.join("erle/people"), kept.join("erle/people")))
}

/// A name that can be a folder's, on any computer.
fn named(name: &str) -> Result<String, String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let fits = name.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '\''));
    if name.is_empty() || name.chars().count() > 40 || !fits {
        return Err("A name is letters and numbers, 40 at most.".into());
    }
    Ok(name)
}

/// A folder's name does not tell capitals apart on every computer, so neither does this.
fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl People {
    pub fn new(file: PathBuf, home: PathBuf, finds: Option<Finds>) -> People {
        People { file, home, finds, here: Mutex::new(HashMap::new()) }
    }

    /// Those of this computer.
    pub fn of_this_computer(finds: Option<Finds>) -> Option<People> {
        places().map(|(file, home)| People::new(file, home, finds))
    }

    fn read(&self) -> Result<Vec<(String, String)>, String> {
        match std::fs::read_to_string(&self.file) {
            Ok(text) => Ok(text.lines().filter_map(|l| l.split_once(' ')).filter(|(_, name)| named(name).as_deref() == Ok(*name)).map(|(mark, name)| (mark.to_string(), name.to_string())).collect()),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(why) => Err(format!("{}: {why}", self.file.display())),
        }
    }

    /// Readable by the owner alone, and whole or not there at all.
    fn write(&self, all: &[(String, String)]) -> Result<(), String> {
        let why = |e: std::io::Error| format!("{}: {e}", self.file.display());
        let dir = self.file.parent().expect("it is in a folder");
        std::fs::create_dir_all(dir).map_err(why)?;
        let mut file = tempfile::NamedTempFile::new_in(dir).map_err(why)?;
        for (mark, name) in all {
            writeln!(file, "{mark} {name}").map_err(why)?;
        }
        file.persist(&self.file).map(|_| ()).map_err(|e| why(e.error))
    }

    pub fn names(&self) -> Result<Vec<String>, String> {
        Ok(self.read()?.into_iter().map(|(_, name)| name).collect())
    }

    /// Their name as it is written down, and where their notes are. Notes from before are theirs.
    pub fn add(&self, name: &str, key: &str) -> Result<(String, PathBuf), String> {
        let name = named(name)?;
        let mut all = self.read()?;
        if let Some((_, there)) = all.iter().find(|(_, n)| same(n, &name)) {
            return Err(format!("{there} is there already."));
        }
        let folder = self.home.join(&name);
        std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        all.push((short(key), name.clone()));
        self.write(&all)?;
        Ok((name, folder))
    }

    /// Their key opens nothing from now on. Their notes stay.
    pub fn remove(&self, name: &str) -> Result<(String, PathBuf), String> {
        let mut all = self.read()?;
        let at = all.iter().position(|(_, n)| same(n, name.trim())).ok_or_else(|| format!("{} is not there.", name.trim()))?;
        let (_, name) = all.remove(at);
        self.write(&all)?;
        let folder = self.home.join(&name);
        Ok((name, folder))
    }

    /// Whose key this is, as the service they get: the owner's, with everything that is the
    /// owner's own taken out of it. Looked up each time, so who is removed is out at once.
    pub fn who(&self, owner: &App, key: &str) -> Option<Arc<App>> {
        let mark = short(key);
        let all = self.read().unwrap_or_else(|why| {
            (owner.log)(format!("  people   {why}"));
            Vec::new()
        });
        let mut here = self.here.lock().unwrap_or_else(PoisonError::into_inner);
        here.retain(|known, _| all.iter().any(|(mark, _)| mark == known));
        let (_, name) = all.iter().find(|(known, _)| *known == mark)?;
        if let Some(app) = here.get(&mark) {
            return Some(app.clone());
        }
        // Their notes would be the owner's too.
        if owner.folder.as_deref().is_some_and(|own| within(&self.home, own) || within(own, &self.home)) {
            (owner.log)(format!("  people   nobody is let in: {} is in the owner's folder, or around it", self.home.display()));
            return None;
        }
        let folder = self.home.join(name);
        let app = Arc::new(App {
            key: key.to_string(),
            log_text: false,
            names: folder.join("Style sheet.md"),
            house: folder.join("Erle/Editor.md"),
            near: self.finds.as_ref().map(|finds| finds(folder.clone())),
            folder: Some(folder),
            keys: Arc::new(NoKeys),
            assistant: None,
            people: None,
            ..owner.clone()
        });
        here.insert(mark, app.clone());
        Some(app)
    }
}

fn within(inner: &Path, outer: &Path) -> bool {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    real(inner).starts_with(real(outer))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn people(dir: &tempfile::TempDir) -> People {
        People::new(dir.path().join("settings/people"), dir.path().join("kept"), None)
    }

    #[test]
    fn who_is_added_is_there_once_and_the_file_has_no_key() {
        let dir = tempfile::tempdir().unwrap();
        let all = people(&dir);
        assert_eq!(all.names(), Ok(vec![]));
        assert_eq!(all.add(" Kari  Nes ", "a-key-of-hers"), Ok(("Kari Nes".into(), dir.path().join("kept/Kari Nes"))));
        assert!(all.add("kari nes", "another").is_err());
        assert!(all.add("Bjørn", "his-key").is_ok());
        assert_eq!(all.names(), Ok(vec!["Kari Nes".into(), "Bjørn".into()]));
        let file = std::fs::read_to_string(dir.path().join("settings/people")).unwrap();
        assert!(!file.contains("a-key-of-hers") && !file.contains("his-key"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(dir.path().join("settings/people")).unwrap().permissions().mode() & 0o077, 0);
        }
    }

    #[test]
    fn a_name_cannot_be_a_way_out_of_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["", "  ", "..", ".", "../mario", "a/b", "a\\b", ".hidden", "a\nb c/", "C:", &"a".repeat(41)] {
            assert!(people(&dir).add(name, "k").is_err(), "{name:?}");
        }
        // Nor one written in the file by hand.
        std::fs::create_dir_all(dir.path().join("settings")).unwrap();
        std::fs::write(dir.path().join("settings/people"), format!("{} ../../out\n{} Kari\n", short("k"), short("l"))).unwrap();
        assert_eq!(people(&dir).names(), Ok(vec!["Kari".into()]));
    }

    #[test]
    fn who_is_removed_keeps_their_notes() {
        let dir = tempfile::tempdir().unwrap();
        let all = people(&dir);
        let (_, folder) = all.add("Kari", "k").unwrap();
        std::fs::write(folder.join("Plan.md"), "Hers.\n").unwrap();
        assert_eq!(all.remove("kari"), Ok(("Kari".into(), folder.clone())));
        assert!(all.remove("Kari").is_err());
        assert_eq!(all.add("Kari", "new").unwrap().1, folder);
        assert_eq!(std::fs::read_to_string(folder.join("Plan.md")).unwrap(), "Hers.\n");
    }
}
