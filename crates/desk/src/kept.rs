//! What the desk has on this device: what was typed and said until the service has it, and the
//! window's settings. It is written before anybody is told that it is kept, for this person alone
//! to read, and never among the notes. What has landed is deleted.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Where things are for the person who runs this.
pub struct Places {
    /// The settings: the service's own file, which says where it is and the key, and the window's.
    pub settings: PathBuf,
    /// What waits for the service.
    pub kept: PathBuf,
    /// What the writer taught the editor and is no setting: what was left alone, and the changes
    /// in each note. Apart from what waits, for it stays.
    pub taught: PathBuf,
}

impl Places {
    /// `~/.config/erle` and `~/.local/share/erle/desk`, or what Windows gives programs for theirs:
    /// where the laptop app and the service have theirs.
    pub fn here() -> Places {
        let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let windows = |name: &str| set(name).filter(|_| cfg!(windows));
        let home = || set("HOME").unwrap_or_default();
        let settings = set("XDG_CONFIG_HOME").or_else(|| windows("APPDATA")).unwrap_or_else(|| home().join(".config"));
        let kept = set("XDG_DATA_HOME").or_else(|| windows("LOCALAPPDATA")).unwrap_or_else(|| home().join(".local/share"));
        Places { settings: settings.join("erle"), kept: kept.join("erle").join("desk"), taught: kept.join("erle").join("taught") }
    }
}

/// A folder for this person alone.
fn folder(dir: &Path) -> std::io::Result<()> {
    let mut make = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        make.mode(0o700);
    }
    make.recursive(true).create(dir)
}

/// A new file that this person alone can read.
fn private(file: &Path) -> std::io::Result<std::fs::File> {
    let mut with = std::fs::OpenOptions::new();
    with.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        with.mode(0o600);
    }
    let _ = std::fs::remove_file(file);
    with.open(file)
}

/// A file written whole or not at all, and on the disk when this is over.
fn put(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let (dir, name) = (file.parent().unwrap_or(Path::new(".")), file.file_name().unwrap_or_default().to_string_lossy());
    folder(dir)?;
    let part = dir.join(format!(".{name}.part"));
    let mut new = private(&part)?;
    new.write_all(bytes)?;
    new.sync_all()?;
    std::fs::rename(&part, file)?;
    settled(dir);
    Ok(())
}

/// The folder itself is on the disk: a name in it that was new, or is gone.
fn settled(dir: &Path) {
    #[cfg(unix)]
    let _ = std::fs::File::open(dir).and_then(|dir| dir.sync_all());
    #[cfg(not(unix))]
    let _ = dir;
}

/// What is left of something that was being written when the desk was killed.
fn sweep(dir: &Path) {
    for file in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if file.file_name().to_string_lossy().starts_with('.') {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

/// One note as the desk has it, as `spec/Window.tla` has it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    /// How the note read at the service when the desk last knew.
    pub base: String,
    /// How it reads with everything the window handed over.
    pub now: String,
    /// What is on its way to the service, until that is answered for.
    pub sent: Option<String>,
    /// The name that went with it, so that sent twice it is done once.
    pub id: Option<String>,
    /// When the note last changed at the service, as it says.
    pub stamp: Option<u64>,
    file: Option<PathBuf>,
}

impl Sheet {
    /// As the window saw the note, when the desk knows nothing of it.
    pub fn seen(was: &str) -> Sheet {
        Sheet { base: was.into(), now: was.into(), ..Sheet::default() }
    }

    /// Whether the service has yet to be told something.
    pub fn waits(&self) -> bool {
        self.sent.is_some() || self.now != self.base
    }
}

/// The notes the desk has, by name. One that waits is on the disk too.
pub struct Sheets {
    dir: PathBuf,
    all: BTreeMap<String, Sheet>,
    /// What the window handed over, by the names it gave: handed twice, it is taken once.
    taken: Vec<String>,
    files: u64,
}

/// As many names of what was handed over as are remembered.
const TAKEN: usize = 500;

impl Sheets {
    /// What waited when the desk last ended.
    pub fn open(kept: &Path) -> Sheets {
        let dir = kept.join("sheets");
        sweep(&dir);
        let mut all = BTreeMap::new();
        for file in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let Some(told) = std::fs::read(file.path()).ok().and_then(|raw| serde_json::from_slice::<Value>(&raw).ok()) else { continue };
            let text = |key: &str| told[key].as_str().map(String::from);
            let (Some(name), Some(base), Some(now)) = (text("name"), text("base"), text("now")) else { continue };
            all.insert(name, Sheet { base, now, sent: text("sent"), id: text("id"), stamp: told["stamp"].as_u64(), file: Some(file.path()) });
        }
        let taken = std::fs::read_to_string(kept.join("taken")).unwrap_or_default().lines().map(String::from).collect();
        Sheets { dir, all, taken, files: 0 }
    }

    pub fn get(&self, name: &str) -> Option<&Sheet> {
        self.all.get(name)
    }

    /// The notes with something the service has yet to be told.
    pub fn waiting(&self) -> Vec<String> {
        self.all.iter().filter(|(_, sheet)| sheet.waits()).map(|(name, _)| name.clone()).collect()
    }

    /// The note reads so at the desk from here on. While it waits it is on the disk, and it is
    /// there before this is over; when nothing waits, nothing of it is.
    pub fn keep(&mut self, name: &str, mut sheet: Sheet) -> std::io::Result<()> {
        let file = sheet.file.take().or_else(|| self.all.get(name).and_then(|known| known.file.clone()));
        if sheet.waits() {
            let file = file.unwrap_or_else(|| {
                self.files += 1;
                self.dir.join(format!("{:x}-{}.json", nanos(), self.files))
            });
            let told = json!({"name": name, "base": sheet.base, "now": sheet.now, "sent": sheet.sent, "id": sheet.id, "stamp": sheet.stamp});
            put(&file, told.to_string().as_bytes())?;
            sheet.file = Some(file);
        } else if let Some(file) = file {
            std::fs::remove_file(&file).or_else(|why| if why.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(why) })?;
            settled(&self.dir);
        }
        self.all.insert(name.into(), sheet);
        Ok(())
    }

    /// The desk knows nothing of the note any more.
    pub fn forget(&mut self, name: &str) {
        if let Some(file) = self.all.remove(name).and_then(|sheet| sheet.file) {
            let _ = std::fs::remove_file(file);
            settled(&self.dir);
        }
    }

    pub fn took(&self, once: &str) -> bool {
        self.taken.iter().any(|taken| taken == once)
    }

    /// Remembered when the desk starts again too. It is a name, and no word of a note.
    pub fn take(&mut self, once: &str) {
        self.taken.push(once.into());
        let kept = self.dir.with_file_name("taken");
        if self.taken.len() > TAKEN * 2 {
            self.taken.drain(..TAKEN);
            let _ = put(&kept, (self.taken.join("\n") + "\n").as_bytes());
        } else if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&kept) {
            let _ = writeln!(file, "{once}");
        }
    }
}

fn nanos() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()
}

/// A name nothing else has: for what is sent, so that sent twice it is done once. As the service
/// takes them: letters, digits and dashes.
pub fn name(of: &str, n: u64) -> String {
    format!("{of}-{:x}-{n}", nanos())
}

/// Something that was said, until the service has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    /// The note it was said into.
    pub name: String,
    /// The paragraph the caret was in when speaking began, as it read.
    pub near: String,
    /// Which part of the note that is, when the service could say.
    pub after: Option<u32>,
    pub once: String,
    /// The recording.
    pub file: PathBuf,
}

/// The recordings the desk has, the oldest first. Each is on the disk.
pub struct Voices {
    dir: PathBuf,
    all: Vec<Voice>,
    number: u64,
}

impl Voices {
    pub fn open(kept: &Path) -> Voices {
        let dir = kept.join("said");
        sweep(&dir);
        let mut all: Vec<(u64, Voice)> = Vec::new();
        for file in std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|file| file.path()).filter(|file| file.extension().is_some_and(|e| e == "json")) {
            let voice = std::fs::read(&file).ok().and_then(|raw| serde_json::from_slice::<Value>(&raw).ok()).and_then(|told| {
                let number = file.file_stem()?.to_str()?.split_once('-')?.0.parse().ok()?;
                let text = |key: &str| told[key].as_str().map(String::from);
                let after = told["after"].as_u64().and_then(|id| u32::try_from(id).ok());
                let voice = Voice { name: text("name")?, near: text("near")?, after, once: text("once")?, file: file.with_extension("wav") };
                voice.file.is_file().then_some((number, voice))
            });
            match voice {
                Some(voice) => all.push(voice),
                // Where it was said was written down, and the desk was killed before it had the recording.
                None => drop(std::fs::remove_file(&file)),
            }
        }
        all.sort_by_key(|(number, _)| *number);
        Voices { dir, number: all.last().map_or(0, |(number, _)| *number), all: all.into_iter().map(|(_, voice)| voice).collect() }
    }

    pub fn first(&self) -> Option<Voice> {
        self.all.first().cloned()
    }

    pub fn none(&self) -> bool {
        self.all.is_empty()
    }

    /// An empty file for the microphone to be recorded into, which this person alone can read.
    pub fn part(&self) -> std::io::Result<PathBuf> {
        folder(&self.dir)?;
        let part = self.dir.join(format!(".{:x}.part", nanos()));
        private(&part)?;
        Ok(part)
    }

    /// What was recorded is the desk's to keep from here on: where it was said first, then the
    /// recording under its name.
    pub fn keep(&mut self, part: &Path, name: &str, near: &str, after: Option<u32>, once: &str) -> std::io::Result<()> {
        self.number += 1;
        let file = self.dir.join(format!("{:08}-{once}.wav", self.number));
        put(&file.with_extension("json"), json!({"name": name, "near": near, "after": after, "once": once}).to_string().as_bytes())?;
        std::fs::File::open(part)?.sync_all()?;
        std::fs::rename(part, &file)?;
        settled(&self.dir);
        self.all.push(Voice { name: name.into(), near: near.into(), after, once: once.into(), file });
        Ok(())
    }

    /// The service has it, or it was nothing: the desk need not keep it.
    pub fn over(&mut self, once: &str) {
        for voice in self.all.iter().filter(|voice| voice.once == once) {
            let _ = std::fs::remove_file(&voice.file);
            let _ = std::fs::remove_file(voice.file.with_extension("json"));
        }
        self.all.retain(|voice| voice.once != once);
        settled(&self.dir);
    }
}

/// A setting of the window's: text size and the like. None if it has none.
pub fn kept(settings: &Path, key: &str) -> Value {
    window(settings).get(key).cloned().unwrap_or(Value::Null)
}

fn window(settings: &Path) -> serde_json::Map<String, Value> {
    std::fs::read(settings.join("window")).ok().and_then(|raw| serde_json::from_slice(&raw).ok()).unwrap_or_default()
}

/// The longest thing a setting is: the name of a font, a colour.
const SETTING: usize = 40;

/// Keep a setting. Not if it could be a note's words: a number, yes or no, or a few letters on
/// one line, and nothing else.
pub fn keep(settings: &Path, key: &str, value: &Value) -> bool {
    let small = match value {
        Value::Bool(_) | Value::Number(_) => true,
        Value::String(text) => text.chars().count() <= SETTING && !text.chars().any(char::is_control),
        _ => false,
    };
    let named = !key.is_empty() && key.len() <= SETTING && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !small || !named {
        return false;
    }
    let mut all = window(settings);
    all.insert(key.into(), value.clone());
    put(&settings.join("window"), Value::Object(all).to_string().as_bytes()).is_ok()
}

/// A list the writer made, one entry a line, in the order it was made: their own words, or what
/// they chose to leave alone.
pub struct List {
    pub file: PathBuf,
    /// The most letters an entry has.
    pub letters: usize,
    /// Whether an entry is one word, with no space in it.
    pub word: bool,
    /// As many as are kept: the newest.
    pub most: usize,
}

impl List {
    /// The writer's own words: beside the names and spellings, where this person can read them.
    pub fn words(places: &Places) -> List {
        List { file: places.settings.join("words.txt"), letters: 40, word: true, most: 10_000 }
    }

    /// What was chosen to be left alone. These are words of a note, and so not in the settings.
    pub fn left(places: &Places) -> List {
        List { file: places.taught.join("left"), letters: 400, word: false, most: 2000 }
    }

    pub fn all(&self) -> Vec<String> {
        std::fs::read_to_string(&self.file).unwrap_or_default().lines().filter(|line| !line.is_empty()).map(String::from).collect()
    }

    fn fits(&self, entry: &str) -> bool {
        let letters = entry.chars().count();
        (1..=self.letters).contains(&letters) && !entry.chars().any(|c| c.is_control() || (self.word && c.is_whitespace())) && entry.trim() == entry
    }

    fn write(&self, all: &[String]) -> Option<()> {
        if all.is_empty() {
            return match std::fs::remove_file(&self.file) {
                Err(why) if why.kind() != std::io::ErrorKind::NotFound => None,
                _ => Some(()),
            };
        }
        put(&self.file, (all.join("\n") + "\n").as_bytes()).ok()
    }

    /// One more, unless it is there. The list as it is then, or nothing if it is no entry or
    /// could not be written.
    pub fn add(&self, entry: &str) -> Option<Vec<String>> {
        let mut all = self.all();
        if !self.fits(entry) {
            return None;
        }
        if !all.iter().any(|one| one == entry) {
            all.push(entry.into());
            let over = all.len().saturating_sub(self.most);
            all.drain(..over);
            self.write(&all)?;
        }
        Some(all)
    }

    /// One less, if it is there.
    pub fn drop(&self, entry: &str) -> Option<Vec<String>> {
        let mut all = self.all();
        if all.iter().any(|one| one == entry) {
            all.retain(|one| one != entry);
            self.write(&all)?;
        }
        Some(all)
    }
}

/// As many changes as are kept for one note: the newest.
const CHANGES: usize = 200;

/// Where something of one note is, its changes or its language: a file named after the note without
/// saying its name.
fn note_file(taught: &Path, what: &str, name: &str) -> PathBuf {
    // FNV-1a: the same name is the same file on every start.
    let hash = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    taught.join(what).join(format!("{hash:016x}.json"))
}

/// One change, if it is one: where, what stood there, what stands there, and whether it was the
/// writer did it. Nothing else is kept of it.
fn change(told: &Value) -> Option<Value> {
    let one = told.as_object().filter(|one| one.len() == 4)?;
    Some(json!({"start": one.get("start")?.as_u64()?, "was": one.get("was")?.as_str()?, "now": one.get("now")?.as_str()?, "own": one.get("own")?.as_bool()?}))
}

/// What was changed in a note, as it was last handed over. None, if nothing was.
pub fn changes(taught: &Path, name: &str) -> Value {
    let told: Option<Value> = std::fs::read(note_file(taught, "changes", name)).ok().and_then(|raw| serde_json::from_slice(&raw).ok());
    told.filter(|told| told["name"] == name).map_or_else(|| json!([]), |told| told["changes"].clone())
}

/// The changes in a note are these from here on. Not if one of them is no change.
pub fn changed(taught: &Path, name: &str, all: &Value) -> bool {
    let Some(all) = all.as_array().and_then(|all| all.iter().map(change).collect::<Option<Vec<_>>>()) else { return false };
    if all.is_empty() {
        take_away(taught, "changes", name);
        return true;
    }
    let newest = &all[all.len().saturating_sub(CHANGES)..];
    put(&note_file(taught, "changes", name), json!({"name": name, "changes": newest}).to_string().as_bytes()).is_ok()
}

/// The language the writer said a note is in, "en" or "nb". None, if the editor finds out.
pub fn language(taught: &Path, name: &str) -> Value {
    let told: Option<Value> = std::fs::read(note_file(taught, "languages", name)).ok().and_then(|raw| serde_json::from_slice(&raw).ok());
    told.filter(|told| told["name"] == name).map_or(Value::Null, |told| told["language"].clone())
}

/// The note is in this language from here on. "" is "find out", and then nothing is kept.
pub fn keep_language(taught: &Path, name: &str, language: &Value) -> bool {
    match language.as_str() {
        Some("") => {
            take_away(taught, "languages", name);
            true
        }
        Some("en" | "nb") => put(&note_file(taught, "languages", name), json!({"name": name, "language": language}).to_string().as_bytes()).is_ok(),
        _ => false,
    }
}

fn take_away(taught: &Path, what: &str, name: &str) {
    let file = note_file(taught, what, name);
    if std::fs::remove_file(&file).is_ok() {
        settled(file.parent().unwrap_or(taught));
    }
}

/// The note is gone, and its changes and its language with it.
pub fn forget(taught: &Path, name: &str) {
    for what in ["changes", "languages"] {
        take_away(taught, what, name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_that_waits_is_on_the_disk_and_one_that_does_not_is_not() {
        let disk = tempfile::tempdir().unwrap();
        let mut sheets = Sheets::open(disk.path());
        let typed = Sheet { now: "One.\n\nTwo.\n".into(), ..Sheet::seen("One.\n") };
        sheets.keep("Work/Plan", typed.clone()).unwrap();
        sheets.take("typed-0001");
        let sent = Sheet { sent: Some(typed.now.clone()), id: Some("desk-1".into()), stamp: Some(7), ..typed.clone() };
        sheets.keep("Work/Plan", sent.clone()).unwrap();
        assert_eq!(std::fs::read_dir(disk.path().join("sheets")).unwrap().count(), 1, "one note, one file");

        // Killed, and started again.
        let mut again = Sheets::open(disk.path());
        let kept = again.get("Work/Plan").unwrap().clone();
        assert_eq!((&kept.base, &kept.now, &kept.sent, &kept.id, kept.stamp), (&sent.base, &sent.now, &sent.sent, &sent.id, Some(7)));
        assert_eq!(again.waiting(), ["Work/Plan"]);
        assert!(again.took("typed-0001") && !again.took("typed-0002"));

        // The service has it: nothing of the note is on this device any more.
        again.keep("Work/Plan", Sheet { stamp: Some(8), ..Sheet::seen(&kept.now) }).unwrap();
        assert_eq!(std::fs::read_dir(disk.path().join("sheets")).unwrap().count(), 0);
        assert!(again.waiting().is_empty() && again.get("Work/Plan").is_some());
        assert!(Sheets::open(disk.path()).get("Work/Plan").is_none());
    }

    #[test]
    fn a_recording_is_kept_in_the_order_it_was_said_until_it_is_over() {
        let disk = tempfile::tempdir().unwrap();
        let mut voices = Voices::open(disk.path());
        for (n, once) in ["said-b", "said-a"].iter().enumerate() {
            let part = voices.part().unwrap();
            std::fs::write(&part, [n as u8; 100]).unwrap();
            voices.keep(&part, "Plan", "Two.", (n == 1).then_some(4), once).unwrap();
        }
        // A recording that was being made when the desk was killed is nobody's.
        voices.part().unwrap();
        let mut again = Voices::open(disk.path());
        assert_eq!(again.all.iter().map(|v| (v.once.as_str(), v.after)).collect::<Vec<_>>(), [("said-b", None), ("said-a", Some(4))]);
        assert_eq!(std::fs::read(&again.first().unwrap().file).unwrap(), [0u8; 100]);
        assert_eq!(std::fs::read_dir(disk.path().join("said")).unwrap().count(), 4);
        again.over("said-b");
        assert_eq!(again.first().map(|v| v.once), Some("said-a".into()));
        again.over("said-a");
        assert!(again.none() && std::fs::read_dir(disk.path().join("said")).unwrap().count() == 0);
    }

    #[test]
    fn a_list_keeps_its_order_and_only_what_is_an_entry() {
        let disk = tempfile::tempdir().unwrap();
        let places = Places { settings: disk.path().join("config"), kept: disk.path().join("desk"), taught: disk.path().join("taught") };
        let (words, left) = (List::words(&places), List::left(&places));
        assert!(words.all().is_empty() && left.all().is_empty());
        assert_eq!(words.add("gooseberry"), Some(vec!["gooseberry".to_string()]));
        assert_eq!(words.add("Blåbær").map(|all| all.len()), Some(2));
        assert_eq!(words.add("gooseberry").map(|all| all.len()), Some(2), "once");
        for no in ["", "two words", " led", "tab\tbed", &"x".repeat(41)] {
            assert_eq!(words.add(no), None, "{no:?}");
        }
        assert_eq!(words.drop("gooseberry"), Some(vec!["Blåbær".to_string()]));
        assert_eq!(std::fs::read_to_string(places.settings.join("words.txt")).unwrap(), "Blåbær\n");
        assert_eq!(words.drop("Blåbær"), Some(vec![]));
        assert!(!places.settings.join("words.txt").exists(), "an empty list is no file");
        // A sentence can be left alone, and is not in the settings.
        assert_eq!(left.add("passive The cup was broken.").map(|all| all.len()), Some(1));
        assert_eq!(left.add("two\nlines"), None);
        assert!(places.taught.join("left").is_file() && std::fs::read_dir(&places.settings).unwrap().count() == 0);
        let few = List { most: 2, ..List::left(&places) };
        few.add("one");
        assert_eq!(few.add("two"), Some(vec!["one".to_string(), "two".to_string()]), "the newest are kept");
    }

    #[test]
    fn the_changes_in_a_note_are_kept_under_its_name_and_not_by_it() {
        let disk = tempfile::tempdir().unwrap();
        let one = json!({"start": 3, "was": "freind", "now": "friend", "own": false});
        assert_eq!(changes(disk.path(), "Work/Plan"), json!([]));
        assert!(changed(disk.path(), "Work/Plan", &json!([one])));
        assert_eq!(changes(disk.path(), "Work/Plan"), json!([one]));
        assert_eq!(changes(disk.path(), "Work/Other"), json!([]));
        let files: Vec<_> = std::fs::read_dir(disk.path().join("changes")).unwrap().flatten().map(|file| file.file_name().to_string_lossy().to_string()).collect();
        assert!(files.len() == 1 && !files[0].contains("Plan"), "{files:?}");
        for no in [json!("none"), json!([{"start": "3", "was": "a", "now": "b", "own": false}]), json!([{"start": 3, "was": "a", "now": "b"}]), json!([{"start": 3, "was": "a", "now": "b", "own": false, "more": 1}])] {
            assert!(!changed(disk.path(), "Work/Plan", &no), "{no}");
        }
        assert_eq!(changes(disk.path(), "Work/Plan"), json!([one]), "what is no list changes nothing");
        let many: Vec<Value> = (0..250).map(|n| json!({"start": n, "was": "a", "now": "b", "own": false})).collect();
        assert!(changed(disk.path(), "Work/Plan", &json!(many)));
        let kept = changes(disk.path(), "Work/Plan");
        assert_eq!((kept.as_array().unwrap().len(), kept[0]["start"].clone()), (200, json!(50)), "the newest 200");
        assert!(changed(disk.path(), "Work/Plan", &json!([])));
        assert_eq!(std::fs::read_dir(disk.path().join("changes")).unwrap().count(), 0, "none is no file");
    }

    #[test]
    fn the_language_of_a_note_is_kept_until_the_note_is_gone_and_is_no_word() {
        let disk = tempfile::tempdir().unwrap();
        let (name, other) = ("Work/Blåbær og rømme, en lang historie om sommeren", "Plan");
        assert_eq!(language(disk.path(), name), Value::Null);
        assert!(keep_language(disk.path(), name, &json!("nb")) && keep_language(disk.path(), other, &json!("en")));
        assert_eq!((language(disk.path(), name), language(disk.path(), other)), (json!("nb"), json!("en")));
        for no in [json!("Hei"), json!(2), Value::Null] {
            assert!(!keep_language(disk.path(), name, &no));
        }
        // "Find out" is nothing kept, and so is a note that is gone.
        assert!(keep_language(disk.path(), other, &json!("")));
        forget(disk.path(), name);
        assert_eq!((language(disk.path(), name), language(disk.path(), other)), (Value::Null, Value::Null));
    }

    #[test]
    fn a_setting_is_small_and_a_sentence_is_not_one() {
        let disk = tempfile::tempdir().unwrap();
        assert_eq!(kept(disk.path(), "text-size"), Value::Null);
        assert!(keep(disk.path(), "text-size", &json!(18)) && keep(disk.path(), "dark", &json!(true)) && keep(disk.path(), "font", &json!("Atkinson Hyperlegible Next")));
        assert_eq!((kept(disk.path(), "text-size"), kept(disk.path(), "dark")), (json!(18), json!(true)));
        for (key, value) in [("last", json!("The list goes out on Friday, and it is a long one.")), ("last", json!("two\nlines")), ("last", json!(["a", "list"])), ("last", json!({"a": "note"})), ("Not A Key", json!(1)), ("", json!(1))] {
            assert!(!keep(disk.path(), key, &value), "{key} {value}");
        }
        assert_eq!(kept(disk.path(), "last"), Value::Null);
    }
}
