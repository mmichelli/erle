//! Finding by what a document is about, in other words or another language than was typed.
//!
//! A small model on this machine turns every passage into numbers, once, in the background; what
//! is typed is turned into numbers the same way, and the nearest passages are the answer. The
//! numbers are kept beside other caches and hold no words: the line that is shown is read from
//! the document. Without the model this finds nothing, and finding by words goes on as before.

use crate::vault::Vault;
use crate::Log;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Turns texts into numbers: near each other when they are about the same.
pub trait Meaning: Send + Sync {
    fn of(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String>;
}

/// How alike is alike. Measured with bge-m3 on notes in Norwegian and English: what was about the
/// same came to 0.44 and up, and what had nothing to do with it to 0.41 at most.
const ALIKE: f32 = 0.43;
/// More than this is no longer an answer.
const FEW: usize = 10;
/// A passage: about a paragraph or two.
const PASSAGE: usize = 800;
/// Passages asked about at once.
const BATCH: usize = 8;
/// How long a document is left alone before it is read: it may still be written in.
const QUIET: Duration = Duration::from_secs(5);

/// A note without its properties, the lines between `---` at its top. They are not about anything.
fn body(text: &str) -> &str {
    let mut at = 0;
    for (n, line) in text.split_inclusive('\n').enumerate() {
        at += line.len();
        match (n, line.trim_end()) {
            (0, "---") => {}
            (0, _) => return text,
            (_, "---") => return &text[at..],
            _ => {}
        }
    }
    text
}

/// A document cut where it has blank lines, into pieces of a paragraph or two. A heading starts one.
fn passages(text: &str) -> Vec<&str> {
    let text = body(text);
    let mut all = Vec::new();
    let (mut from, mut at) = (0, 0);
    let mut blank = true;
    for line in text.split_inclusive('\n') {
        let begins = blank && (line.starts_with('#') || at - from >= PASSAGE / 2);
        // A line with no end to it is cut as well.
        if begins || at + line.len() - from > PASSAGE {
            all.push(&text[from..at]);
            from = at;
        }
        at += line.len();
        while at - from > PASSAGE * 2 {
            let end = (from + PASSAGE..).find(|n| text.is_char_boundary(*n)).unwrap_or(at);
            all.push(&text[from..end]);
            from = end;
        }
        blank = line.trim().is_empty();
    }
    all.push(&text[from..]);
    all.retain(|p| p.chars().any(char::is_alphanumeric));
    all
}

/// The line of a passage to show: its first that is not a heading.
fn line(passage: &str) -> String {
    let lines = || passage.lines().map(str::trim).filter(|l| !l.is_empty());
    let line = lines().find(|l| !l.starts_with('#')).or_else(|| lines().next()).unwrap_or_default();
    line.trim_start_matches(['#', '>', '-', '*', ' ']).chars().take(120).collect()
}

/// The numbers in one byte each, as large as they go: only their direction means anything.
fn small(numbers: &[f32]) -> Vec<i8> {
    let most = numbers.iter().fold(f32::MIN_POSITIVE, |m, n| m.max(n.abs()));
    numbers.iter().map(|n| (n / most * 127.0).round() as i8).collect()
}

fn alike(a: &[i8], b: &[i8]) -> f32 {
    let (mut both, mut one, mut other) = (0i32, 0i32, 0i32);
    for (a, b) in a.iter().zip(b) {
        let (a, b) = (i32::from(*a), i32::from(*b));
        both += a * b;
        one += a * a;
        other += b * b;
    }
    both as f32 / ((one as f32).sqrt() * (other as f32).sqrt()).max(1.0)
}

/// One document's passages, one after the other, as they were when it was changed at `at`.
#[derive(Clone, PartialEq, Debug)]
struct Kept {
    at: u64,
    passages: Vec<Vec<i8>>,
}

pub struct Near {
    folder: Vault,
    meaning: Box<dyn Meaning>,
    file: PathBuf,
    kept: RwLock<BTreeMap<String, Kept>>,
    log: Log,
}

impl Near {
    /// `cache` is the folder caches are in. Another model's numbers are of no use, so each has
    /// its own file.
    pub fn new(root: PathBuf, meaning: Box<dyn Meaning>, model: &str, cache: &std::path::Path, log: Log) -> Near {
        let named = Sha256::digest(format!("{model}\n{}", root.display()));
        let name: String = named.iter().take(8).map(|b| format!("{b:02x}")).collect();
        let file = cache.join("erle").join(format!("near-{name}"));
        let kept = std::fs::read(&file).ok().and_then(|raw| load(&raw)).unwrap_or_default();
        Near { folder: Vault { root }, meaning, file, kept: RwLock::new(kept), log }
    }

    /// The documents that are about this, the nearest first, each with the line that says so.
    pub fn find(&self, words: &str) -> Vec<(String, String)> {
        let Some(asked) = self.meaning.of(&[words.to_string()]).ok().and_then(|n| n.first().map(|n| small(n))) else { return Vec::new() };
        let mut all: Vec<(f32, String, usize)> = {
            let kept = self.kept.read().unwrap_or_else(|e| e.into_inner());
            kept.iter().filter_map(|(name, doc)| {
                let (at, best) = doc.passages.iter().map(|p| alike(&asked, p)).enumerate().max_by(|a, b| a.1.total_cmp(&b.1))?;
                (best >= ALIKE).then(|| (best, name.clone(), at))
            }).collect()
        };
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all.into_iter().take(FEW).filter_map(|(_, name, at)| {
            let text = self.folder.text(&name).ok()??;
            let all = passages(&text);
            Some((name, line(all.get(at).or(all.first())?)))
        }).collect()
    }

    /// Read what has changed since it was last read, the newest first. Whether anything had.
    pub fn catch_up(&self) -> Result<bool, String> {
        let now = self.folder.stamps();
        let gone = {
            let mut kept = self.kept.write().unwrap_or_else(|e| e.into_inner());
            let before = kept.len();
            kept.retain(|name, _| now.contains_key(name));
            kept.len() != before
        };
        let mut changed: Vec<(&String, u64)> = {
            let kept = self.kept.read().unwrap_or_else(|e| e.into_inner());
            now.iter().filter(|(name, at)| kept.get(*name).is_none_or(|k| k.at != **at)).map(|(n, at)| (n, *at)).collect()
        };
        changed.sort_by_key(|(_, at)| std::cmp::Reverse(*at));
        let mut saved = Instant::now();
        let mut any = gone;
        for (name, at) in changed {
            if since(at) < QUIET {
                continue;
            }
            let Ok(Some(text)) = self.folder.text(name) else { continue };
            let passages = self.numbers(name, &text)?;
            self.kept.write().unwrap_or_else(|e| e.into_inner()).insert(name.clone(), Kept { at, passages });
            any = true;
            if saved.elapsed() > Duration::from_secs(60) {
                self.save()?;
                saved = Instant::now();
            }
        }
        if any {
            self.save()?;
        }
        Ok(any)
    }

    /// A document's passages as numbers, each read under the document's name.
    fn numbers(&self, name: &str, text: &str) -> Result<Vec<Vec<i8>>, String> {
        let title = name.rsplit('/').next().unwrap_or(name);
        let texts: Vec<String> = passages(text).into_iter().map(|p| format!("{title}\n{p}")).collect();
        let mut all = Vec::with_capacity(texts.len());
        for some in texts.chunks(BATCH) {
            let began = Instant::now();
            let numbers = self.meaning.of(some)?;
            if numbers.len() != some.len() {
                return Err("it answered for other passages than it was asked about".into());
            }
            all.extend(numbers.iter().map(|n| small(n)));
            // As long a rest as the work took: nobody is waiting for this, and somebody may be
            // using the machine.
            std::thread::sleep(began.elapsed().min(Duration::from_secs(5)));
        }
        Ok(all)
    }

    /// Keep up with the folder for as long as somebody may ask.
    fn run(near: std::sync::Weak<Near>) {
        let mut failing = false;
        while let Some(on) = near.upgrade() {
            match on.catch_up() {
                Ok(_) => failing = false,
                Err(why) if !failing => {
                    (on.log)(format!("  near     finding by meaning is off: {why}"));
                    failing = true;
                }
                Err(_) => {}
            }
            drop(on);
            std::thread::sleep(Duration::from_secs(if failing { 60 } else { 10 }));
        }
    }

    /// Readable by the writer alone, and whole or not there at all.
    fn save(&self) -> Result<(), String> {
        let why = |e: std::io::Error| format!("{}: {e}", self.file.display());
        let raw = dump(&self.kept.read().unwrap_or_else(|e| e.into_inner()));
        let dir = self.file.parent().expect("it is in a folder");
        std::fs::create_dir_all(dir).map_err(why)?;
        let mut file = tempfile::NamedTempFile::new_in(dir).map_err(why)?;
        file.write_all(&raw).map_err(why)?;
        file.persist(&self.file).map(|_| ()).map_err(|e| why(e.error))
    }
}

/// One line that says which documents, when they were read and how many passages each has, and
/// then the numbers.
fn dump(kept: &BTreeMap<String, Kept>) -> Vec<u8> {
    let size = kept.values().flat_map(|k| &k.passages).map(Vec::len).next().unwrap_or(0);
    let docs: Vec<_> = kept.iter().map(|(name, k)| json!([name, k.at, k.passages.len()])).collect();
    let mut raw = json!({"size": size, "docs": docs}).to_string().into_bytes();
    raw.push(b'\n');
    raw.extend(kept.values().flat_map(|k| k.passages.iter().flatten()).map(|n| *n as u8));
    raw
}

/// The same, read again. Nothing if it is not whole.
fn load(raw: &[u8]) -> Option<BTreeMap<String, Kept>> {
    let end = raw.iter().position(|b| *b == b'\n')?;
    let head: serde_json::Value = serde_json::from_slice(&raw[..end]).ok()?;
    let size = usize::try_from(head["size"].as_u64()?).ok()?;
    let mut numbers = raw[end + 1..].chunks_exact(size.max(1));
    let mut kept = BTreeMap::new();
    for doc in head["docs"].as_array()? {
        let count = usize::try_from(doc[2].as_u64()?).ok()?;
        let passages: Vec<Vec<i8>> = numbers.by_ref().take(count).map(|p| p.iter().map(|b| *b as i8).collect()).collect();
        if passages.len() != count {
            return None;
        }
        kept.insert(doc[0].as_str()?.to_string(), Kept { at: doc[1].as_u64()?, passages });
    }
    Some(kept)
}

/// Where a person's caches are.
pub fn cache() -> Option<PathBuf> {
    let set = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    set("XDG_CACHE_HOME").or_else(|| Some(set("HOME")?.join(".cache"))).or_else(|| set("LOCALAPPDATA"))
}

/// Start keeping up, on a thread of its own.
pub fn start(near: Near) -> Arc<Near> {
    let near = Arc::new(near);
    let on = Arc::downgrade(&near);
    std::thread::spawn(move || Near::run(on));
    near
}

/// How long ago a document was changed, by this machine's clock.
fn since(at: u64) -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH + Duration::from_millis(at)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    /// Knows two subjects, by a few words for each.
    struct Two(Arc<AtomicUsize>);
    impl Meaning for Two {
        fn of(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
            self.0.fetch_add(texts.len(), SeqCst);
            let has = |t: &str, words: &[&str]| if words.iter().any(|w| t.to_lowercase().contains(w)) { 1.0 } else { 0.0 };
            Ok(texts.iter().map(|t| vec![has(t, &["roof", "tak"]), has(t, &["wine", "vin"]), 0.1]).collect())
        }
    }

    struct Deaf;
    impl Meaning for Deaf {
        fn of(&self, _: &[String]) -> Result<Vec<Vec<f32>>, String> {
            Err("not there".into())
        }
    }

    fn write(root: &std::path::Path, name: &str, text: &str, ago: u64) {
        let path = root.join(format!("{name}.md"));
        std::fs::write(&path, text).unwrap();
        std::fs::File::options().append(true).open(path).unwrap().set_modified(SystemTime::now() - Duration::from_secs(ago)).unwrap();
    }

    #[test]
    fn it_finds_what_is_meant_in_other_words_and_reads_only_what_changed() {
        let (root, cache) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(root.path(), "Hytta", "# Hytta\n\nTaket må tettes.\n", 100);
        write(root.path(), "Cellar", "# Cellar\n\nSix bottles of wine.\n", 90);
        write(root.path(), "Fresh", "The roof again.\n", 0);
        let asked = Arc::new(AtomicUsize::new(0));
        let near = || Near::new(root.path().into(), Box::new(Two(asked.clone())), "two", cache.path(), Arc::new(|_| {}));
        let one = near();
        assert_eq!(one.catch_up(), Ok(true));
        assert_eq!(one.find("roof"), [("Hytta".to_string(), "Taket må tettes.".to_string())], "what is being written now waits");
        assert!(one.find("football").is_empty());
        // Started again it knows what it knew, and reads what is new and forgets what is gone.
        let before = asked.load(SeqCst);
        write(root.path(), "Fresh", "The roof again.\n", 60);
        std::fs::remove_file(root.path().join("Cellar.md")).unwrap();
        let two = near();
        assert_eq!(two.catch_up(), Ok(true));
        assert_eq!(asked.load(SeqCst), before + 1);
        assert_eq!((two.find("tak").len(), two.find("vin").len()), (2, 0));
        assert_eq!(two.catch_up(), Ok(false));
        // The file has no words of the documents in it.
        let raw = std::fs::read(&two.file).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("tettes"));
    }

    #[test]
    fn without_the_model_it_finds_nothing_and_says_why() {
        let (root, cache) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(root.path(), "Hytta", "Taket må tettes.\n", 100);
        let near = Near::new(root.path().into(), Box::new(Deaf), "deaf", cache.path(), Arc::new(|_| {}));
        assert!(near.catch_up().is_err() && near.find("roof").is_empty());
    }

    #[test]
    fn a_document_is_cut_into_passages_and_nothing_is_left_out() {
        let text = format!("# One\n\nFirst.\n\n# Two\n\n{}\n\n{}", "ø".repeat(3000), "word ".repeat(400));
        let all = passages(&text);
        assert_eq!(all[0], "# One\n\nFirst.\n\n");
        let words = |t: &str| t.split_whitespace().collect::<String>();
        assert_eq!(words(&all.concat()), words(&text), "only blank lines are");
        assert!(all.iter().all(|p| p.len() <= PASSAGE * 2 + 1), "{:?}", all.iter().map(|p| p.len()).collect::<Vec<_>>());
        assert_eq!(passages("---\ntags: [river]\n---\n\nWarm.\n"), ["\nWarm.\n"], "but the properties");
        assert_eq!(passages("---\nNever ended.\n").concat(), "---\nNever ended.\n");
        assert!(passages("\n---\n").is_empty() && passages("").is_empty());
        assert_eq!(line("# Two\n\n- Said **so**.\n"), "Said **so**.");
    }

    #[test]
    fn what_is_kept_is_read_back_and_half_of_it_is_nothing() {
        let kept = BTreeMap::from([("Å/b".to_string(), Kept { at: 5, passages: vec![vec![1, -2, 127], vec![-127, 0, 3]] }), ("Empty".to_string(), Kept { at: 6, passages: vec![] })]);
        let raw = dump(&kept);
        assert_eq!(load(&raw), Some(kept));
        assert_eq!((load(&raw[..raw.len() - 1]), load(b"")), (None, None));
        assert_eq!(load(&dump(&BTreeMap::new())), Some(BTreeMap::new()));
        assert!((alike(&small(&[0.1, 0.2]), &small(&[1.0, 2.0])) - 1.0).abs() < 0.01);
    }
}
