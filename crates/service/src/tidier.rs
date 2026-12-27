//! Taking the ums out, on this machine and with nothing else installed. The model is fetched once,
//! and it has to be the very file that was tried. Until it is here, what was heard is what is
//! written. No word that is said goes anywhere for this.

use crate::real::{reaching, short};
use crate::Log;
use erle_core::pipe::Cleaner;
use erle_tidy::{Tidy, FILES};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Once, OnceLock};
use std::time::Duration;

const FROM: &str = "https://github.com/anomalyco/hex/releases/download/model-cleanup-tagger-3/HexCleanupTagger-3-onnx.zip";
const SUM: &str = "e8e468e3e36b45a0c62f6aab136a49ecb0de451e43690f02bffe5303140c42ce";
const SIZE: u64 = 26_975_342;

pub struct Tidier {
    folder: PathBuf,
    log: Log,
    tidy: Arc<OnceLock<Tidy>>,
    begun: Once,
}

impl Tidier {
    /// `cache` is where this person's caches are.
    pub fn new(cache: &Path, log: Log) -> Tidier {
        Tidier { folder: cache.join("erle/tidy-3.1"), log, tidy: Arc::default(), begun: Once::new() }
    }

    /// Get the model ready, on a thread of its own. A second time does nothing.
    pub fn begin(&self) {
        self.begun.call_once(|| {
            let (folder, log, tidy) = (self.folder.clone(), self.log.clone(), self.tidy.clone());
            std::thread::spawn(move || {
                for wait in [1, 5, 30].into_iter().chain(std::iter::repeat(60)) {
                    match ready(&folder, fetch) {
                        Ok(one) => {
                            let _ = tidy.set(one);
                            return log("  clean    ready".into());
                        }
                        Err(why) => log(format!("  clean    not here yet: {why}")),
                    }
                    std::thread::sleep(Duration::from_secs(60 * wait));
                }
            });
        });
    }
}

impl Cleaner for Tidier {
    fn clean(&self, heard: &str) -> Option<String> {
        self.begin();
        match self.tidy.get()?.tidy(heard) {
            Ok(text) => Some(text),
            Err(why) => {
                (self.log)(format!("  clean    failed: {why}"));
                None
            }
        }
    }
}

fn ready(folder: &Path, fetch: impl Fn() -> Result<Vec<u8>, String>) -> Result<Tidy, String> {
    if !FILES.iter().all(|f| folder.join(f).is_file()) {
        unpack(&fetch()?, SUM, folder)?;
    }
    Tidy::open(folder)
}

fn fetch() -> Result<Vec<u8>, String> {
    let agent: ureq::Agent = reaching(Duration::from_secs(600)).build().into();
    agent.get(FROM).call().map_err(short)?.body_mut().with_config().limit(SIZE + 1).read_to_vec().map_err(short)
}

/// Into a folder beside it first, so that what stands in `folder` is always all of it.
fn unpack(zip: &[u8], sum: &str, folder: &Path) -> Result<(), String> {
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
        let Some(name) = FILES.iter().find(|f| Path::new(file.name()).file_name().is_some_and(|n| n == **f)) else { continue };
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
        unpack(&zip, &sum, &folder).unwrap();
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
        assert!(unpack(&zip, SUM, &cache.path().join("tidy")).is_err());
        assert!(!cache.path().join("tidy").exists());
    }

    #[test]
    fn a_folder_with_half_of_it_is_fetched_again() {
        let cache = tempfile::tempdir().unwrap();
        std::fs::write(cache.path().join(FILES[1]), "{}").unwrap();
        let why = ready(cache.path(), || Err("asked".into())).err();
        assert_eq!(why.as_deref(), Some("asked"));
    }

    #[test]
    #[ignore = "fetches 27 MB"]
    fn it_is_fetched_and_takes_the_ums_out() {
        let cache = tempfile::tempdir().unwrap();
        let folder = cache.path().join("erle/tidy");
        assert_eq!(ready(&folder, fetch).unwrap().tidy("Um, so we, we went.").unwrap(), "So we went.");
        assert!(ready(&folder, || Err("asked twice".into())).is_ok());
    }
}
