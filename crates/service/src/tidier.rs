//! The two small models, on this machine and with nothing else installed: one takes the ums out of
//! what was said, and one puts right what was typed. Each is fetched once, and it has to be the very
//! file that was tried. Until the first is here, what was heard is what is written; until the second
//! is, the dictionary answers alone. No word goes anywhere for this.

use crate::real::{reaching, short};
use crate::Log;
use erle_core::check::{Found, Kind, Typist};
use erle_core::pipe::Cleaner;
use erle_tidy::typing::{self, Fix, Slip, Typing};
use erle_tidy::Tidy;
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Once, OnceLock};
use std::time::Duration;

/// Where a model is fetched from, and what it is.
struct Kept {
    name: &'static str,
    from: &'static str,
    sum: &'static str,
    size: u64,
    files: &'static [&'static str],
}

const CLEANER: Kept = Kept {
    name: "cleaner-1",
    from: "https://github.com/mmichelli/erle/releases/download/cleaner-1/erle-cleaner-1.zip",
    sum: "5e34d2e1b9fe397614a3f8d2c6aa5274981b967048914f3e8797bc123110d5cc",
    size: 27_027_078,
    files: &erle_tidy::FILES,
};
const TYPING: Kept = Kept {
    name: "typing-1",
    from: "https://github.com/mmichelli/erle/releases/download/typing-1/erle-typing-1.zip",
    sum: "2546d317b3d76721e7aaf31be3c00c1db774c6dfaef9a995c4497d0ff6e7eb02",
    size: 18_234_318,
    files: &typing::FILES,
};

/// A model that is here, or on its way.
pub struct Model<T> {
    kept: &'static Kept,
    open: fn(&Path) -> Result<T, String>,
    folder: PathBuf,
    log: Log,
    here: Arc<OnceLock<T>>,
    begun: Once,
}

pub type Tidier = Model<Tidy>;

impl Tidier {
    /// `cache` is where this person's caches are.
    pub fn new(cache: &Path, log: Log) -> Tidier {
        Model::of(&CLEANER, Tidy::open, cache, log)
    }
}

impl Model<Typing> {
    pub fn typing(cache: &Path, log: Log) -> Model<Typing> {
        Model::of(&TYPING, Typing::open, cache, log)
    }
}

impl<T: Send + Sync + 'static> Model<T> {
    fn of(kept: &'static Kept, open: fn(&Path) -> Result<T, String>, cache: &Path, log: Log) -> Model<T> {
        Model { folder: cache.join("erle").join(kept.name), kept, open, log, here: Arc::default(), begun: Once::new() }
    }

    /// Get the model ready, on a thread of its own. A second time does nothing.
    pub fn begin(&self) {
        self.begun.call_once(|| {
            let (kept, open, folder, log, here) = (self.kept, self.open, self.folder.clone(), self.log.clone(), self.here.clone());
            std::thread::spawn(move || {
                for wait in [1, 5, 30].into_iter().chain(std::iter::repeat(60)) {
                    match kept.ready(&folder, || kept.fetch(), open) {
                        Ok(one) => {
                            let _ = here.set(one);
                            return log(format!("  {} ready", kept.name));
                        }
                        Err(why) => log(format!("  {} not here yet: {why}", kept.name)),
                    }
                    std::thread::sleep(Duration::from_secs(60 * wait));
                }
            });
        });
    }

    /// What it answers, if it is here. If not, it is sent for.
    fn asked<R>(&self, what: impl Fn(&T) -> Result<R, String>) -> Option<R> {
        self.begin();
        what(self.here.get()?).map_err(|why| (self.log)(format!("  {} failed: {why}", self.kept.name))).ok()
    }
}

impl Cleaner for Tidier {
    fn clean(&self, heard: &str) -> Option<String> {
        self.asked(|tidy| tidy.tidy(heard))
    }
}

impl Typist for Model<Typing> {
    fn typed(&self, text: &str) -> Option<Vec<Found>> {
        Some(self.asked(|typing| typing.fixes(text))?.into_iter().map(found).collect())
    }
}

fn found(fix: Fix) -> Found {
    let (kind, why) = match fix.slip {
        Slip::Spelling => (Kind::Spelling, "Spelling"),
        Slip::Alike => (Kind::Grammar, "Sounds the same"),
        Slip::Other => (Kind::Grammar, "Another word"),
        Slip::Space => (Kind::Marks, "Two words"),
        Slip::Mark => (Kind::Marks, "Apostrophe"),
        Slip::Comma => (Kind::Marks, "Comma"),
    };
    Found { start: fix.start, end: fix.end, kind, why: why.into(), offers: vec![fix.to], sure: true }
}

impl Kept {
    fn ready<T>(&self, folder: &Path, fetch: impl Fn() -> Result<Vec<u8>, String>, open: impl Fn(&Path) -> Result<T, String>) -> Result<T, String> {
        if !self.files.iter().all(|f| folder.join(f).is_file()) {
            unpack(&fetch()?, self.sum, self.files, folder)?;
        }
        open(folder)
    }

    fn fetch(&self) -> Result<Vec<u8>, String> {
        let agent: ureq::Agent = reaching(Duration::from_secs(600)).build().into();
        agent.get(self.from).call().map_err(short)?.body_mut().with_config().limit(self.size + 1).read_to_vec().map_err(short)
    }
}

/// Into a folder beside it first, so that what stands in `folder` is always all of it.
fn unpack(zip: &[u8], sum: &str, files: &[&str], folder: &Path) -> Result<(), String> {
    let is: String = Sha256::digest(zip).iter().map(|b| format!("{b:02x}")).collect();
    if is != sum {
        return Err("what came is not the file that was asked for".into());
    }
    let beside = folder.parent().ok_or("no folder to keep it in")?;
    std::fs::create_dir_all(beside).map_err(short)?;
    let new = tempfile::tempdir_in(beside).map_err(short)?;
    let mut zip = zip::ZipArchive::new(Cursor::new(zip)).map_err(short)?;
    for at in 0..zip.len() {
        let mut file = zip.by_index(at).map_err(short)?;
        // Only the files that are known, by their own name: a path inside is never followed.
        let Some(name) = files.iter().find(|f| Path::new(file.name()).file_name().is_some_and(|n| n == **f)) else { continue };
        let mut body = Vec::new();
        file.read_to_end(&mut body).map_err(short)?;
        std::fs::write(new.path().join(name), body).map_err(short)?;
    }
    if folder.exists() {
        std::fs::remove_dir_all(folder).map_err(short)?;
    }
    std::fs::rename(new.path(), folder).map_err(short)
}

#[cfg(test)]
mod tests {
    use super::*;
    use erle_tidy::FILES;
    use std::io::Write;

    fn zipped(files: &[(&str, &str)]) -> (Vec<u8>, String) {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, body) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        let zip = zip.finish().unwrap().into_inner();
        let sum = Sha256::digest(&zip).iter().map(|b| format!("{b:02x}")).collect();
        (zip, sum)
    }

    #[test]
    fn only_the_files_it_knows_are_kept_and_no_path_is_followed() {
        let cache = tempfile::tempdir().unwrap();
        let folder = cache.path().join("erle/tidy");
        let (zip, sum) = zipped(&[("a/runtime.json", "one"), ("../../tokenizer.json", "two"), ("../bad.sh", "three")]);
        unpack(&zip, &sum, &FILES, &folder).unwrap();
        assert_eq!(std::fs::read_to_string(folder.join("runtime.json")).unwrap(), "one");
        assert_eq!(std::fs::read_to_string(folder.join("tokenizer.json")).unwrap(), "two");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
        assert_eq!(std::fs::read_dir(cache.path().join("erle")).unwrap().count(), 1, "nothing is left beside it");
        assert_eq!(std::fs::read_dir(cache.path()).unwrap().count(), 1);
    }

    #[test]
    fn another_file_is_not_unpacked() {
        let cache = tempfile::tempdir().unwrap();
        let (zip, _) = zipped(&[("runtime.json", "one")]);
        assert!(unpack(&zip, CLEANER.sum, &FILES, &cache.path().join("tidy")).is_err());
        assert!(!cache.path().join("tidy").exists());
    }

    #[test]
    fn a_folder_with_half_of_it_is_fetched_again() {
        let cache = tempfile::tempdir().unwrap();
        std::fs::write(cache.path().join(FILES[1]), "{}").unwrap();
        let why = CLEANER.ready(cache.path(), || Err("asked".into()), Tidy::open).err();
        assert_eq!(why.as_deref(), Some("asked"));
    }

    #[test]
    #[ignore = "fetches the model"]
    fn it_is_fetched_and_takes_the_ums_out() {
        let cache = tempfile::tempdir().unwrap();
        let folder = cache.path().join("erle/tidy");
        assert_eq!(CLEANER.ready(&folder, || CLEANER.fetch(), Tidy::open).unwrap().tidy("Um, so we, we went.").unwrap(), "So we went.");
        assert!(CLEANER.ready(&folder, || Err("asked twice".into()), Tidy::open).is_ok());
    }

    /// Words spelt as they sound, and the wrong word spelt right: what a dictionary cannot do.
    #[test]
    #[ignore = "fetches the model"]
    fn it_is_fetched_and_knows_which_word_was_meant() {
        let cache = tempfile::tempdir().unwrap();
        let typist = Model::typing(cache.path(), Arc::new(|_| ()));
        typist.here.set(TYPING.ready(&typist.folder, || TYPING.fetch(), Typing::open).unwrap()).ok().unwrap();
        for (text, meant) in [
            ("Please send the reciet.", "receipt"),
            ("Can you rember it?", "remember"),
            ("He is a sicologist.", "psychologist"),
            ("I got a letter form my bank.", "from"),
            ("She was quit happy with it.", "quite"),
            ("I will except the offer.", "accept"),
            ("I did so that OM can take controlled.", "control"),
            ("We need to decided soon.", "decide"),
            ("Yes, and fix comma typnissues", "type issues"),
            ("That was agood idea.", "a good"),
            ("One two, three, four, this works.", "One,"),
            ("If it rains we stay home.", "rains,"),
            ("No I don't think so.", "No,"),
        ] {
            let (found, said) = erle_core::check::check_typing(text, &Default::default(), Some(&typist));
            assert!(said && found.iter().any(|f| f.offers == [meant]), "{text} {found:?}");
        }
        for right in ["See you tomorrow.", "Hi Anna", "Buy milk and bread.", "It was a long cold winter.", "Hei kan du ringe meg når du er hjemme", "Ja jeg kommer i morgen"] {
            let (found, _) = erle_core::check::check_typing(right, &Default::default(), Some(&typist));
            assert!(found.is_empty(), "{right} {found:?}");
        }
    }
}
