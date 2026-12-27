//! A computer that follows another hears with it. The recogniser and the cleaner are set up on
//! the server, once, as its editor is. If the server is out of reach, or does not hear, this
//! computer tries its own, if it has them.

use crate::follow::{self, Http};
use crate::vault::{Trouble, Vault};
use crate::{asked, json, refuse, say_into, App};
use axum::http::StatusCode;
use axum::response::Response;
use erle_core::pipe::{Cleaner, Recogniser};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

pub fn ears(app: &App) -> Arc<dyn Recogniser> {
    follow::server().map_or_else(|| app.ears.clone(), |server| Arc::new(Theirs { server, own: app.ears.clone() }))
}

pub fn cleaner(app: &App) -> Arc<dyn Cleaner> {
    follow::server().map_or_else(|| app.cleaner.clone(), |server| Arc::new(Theirs { server, own: app.cleaner.clone() }))
}

struct Theirs<T: ?Sized> {
    server: Http,
    own: Arc<T>,
}

impl Recogniser for Theirs<dyn Recogniser> {
    fn hear(&self, wav: &Path) -> Option<String> {
        let theirs = std::fs::read(wav).ok().and_then(|raw| self.server.send("/follow/hear", &raw, Duration::from_secs(40)).ok());
        said(theirs, "heard").or_else(|| self.own.hear(wav))
    }
}

impl Cleaner for Theirs<dyn Cleaner> {
    fn clean(&self, heard: &str) -> Option<String> {
        let theirs = self.server.send("/follow/clean", serde_json::json!({"text": heard}).to_string().as_bytes(), Duration::from_secs(65)).ok();
        said(theirs, "text").or_else(|| self.own.clean(heard))
    }
}

fn said(answer: Option<(u16, serde_json::Value)>, key: &str) -> Option<String> {
    answer.filter(|(code, _)| *code == 200)?.1.get(key)?.as_str().map(String::from)
}

/// A recording that nothing could hear yet, and the part its words go after: none is first. What
/// this promises is in spec/Held.tla.
#[derive(Clone)]
struct Waiting {
    app: Arc<App>,
    query: String,
    after: Option<u32>,
    raw: Arc<Vec<u8>>,
}

/// They are held in memory and never on the disk, so they are gone if the service ends first.
static WAITING: Mutex<Vec<Waiting>> = Mutex::new(Vec::new());

/// Whether somebody is trying to have them heard.
static RUNS: Mutex<bool> = Mutex::new(false);

/// No more than this is held for one person: more than an hour of speech.
const MOST: usize = 150_000_000;

/// Where what was held for a place came to stand: in which document, after what, and as what.
type Landed = (PathBuf, String, Option<u32>, u32);
static LANDED: Mutex<Vec<Landed>> = Mutex::new(Vec::new());

/// The place to stand, past what was held for the same place and stands there already.
pub fn past(root: &Path, name: &str, mut after: Option<u32>, stands: impl Fn(u32) -> bool) -> Option<u32> {
    let landed = LANDED.lock().unwrap_or_else(PoisonError::into_inner);
    // What is new has a higher number than what it stands after, so this ends.
    while let Some((.., new)) = landed.iter().find(|(r, n, a, new)| (r.as_path(), n.as_str(), *a) == (root, name, after) && after < Some(*new) && stands(*new)) {
        after = Some(*new);
    }
    after
}

pub fn landed(root: &Path, name: &str, after: Option<u32>, new: u32) {
    let mut landed = LANDED.lock().unwrap_or_else(PoisonError::into_inner);
    landed.retain(|(r, n, a, _)| (r.as_path(), n.as_str(), *a) != (root, name, after));
    landed.push((root.to_path_buf(), name.to_string(), after, new));
}

/// A recording said into a document. With `later=1` it is held if nothing can hear it now, and
/// said into the document once something can.
pub fn say(app: &Arc<App>, query: &str, raw: Vec<u8>) -> Response {
    let name = asked(query, "name").unwrap_or_default();
    let after = match asked(query, "after").map(|a| a.parse::<u32>()) {
        Some(Err(_)) => return refuse(StatusCode::BAD_REQUEST, "after"),
        Some(Ok(id)) => Some(id),
        // The end is where the document ends as this is said, not when it is heard.
        None => app.folder.as_ref().and_then(|root| Vault { root: root.clone() }.open(&name).ok()?.blocks().last().map(|b| b.id)),
    };
    match say_into(app, query, after, &raw, false) {
        Ok(done) => crate::answer(app, "say", &name, done),
        Err(why) if why.status() == StatusCode::SERVICE_UNAVAILABLE && app.folder.is_some() && asked(query, "later").as_deref() == Some("1") => {
            let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
            if waiting.iter().filter(|w| w.app.folder == app.folder).map(|w| w.raw.len()).sum::<usize>() + raw.len() > MOST {
                return why;
            }
            waiting.push(Waiting { app: app.clone(), query: query.to_string(), after, raw: Arc::new(raw) });
            drop(waiting);
            // The walk below tries them itself.
            if !cfg!(test) && !std::mem::replace(&mut *RUNS.lock().unwrap_or_else(PoisonError::into_inner), true) {
                std::thread::spawn(until_heard);
            }
            json(StatusCode::OK, serde_json::json!({"later": true}))
        }
        Err(why) => why,
    }
}

/// The document it was said into, made again.
fn anew(app: &App, query: &str) -> Result<(), Trouble> {
    let root = app.folder.clone().ok_or(Trouble::NotThere)?;
    Vault { root }.create(&asked(query, "name").unwrap_or_default(), None, &(app.now)()).map(|_| ())
}

enum Went {
    /// Nothing can hear it yet, or the folder cannot be written in.
    Not,
    /// Its document had to be made first.
    Again,
    Down,
}

/// The oldest one of each person is tried, until one of them can be heard: what is wrong with
/// one person's folder is not to keep another waiting.
fn oldest() -> Option<Went> {
    let mut firsts: Vec<Waiting> = Vec::new();
    for one in WAITING.lock().unwrap_or_else(PoisonError::into_inner).iter() {
        if !firsts.iter().any(|w| w.app.folder == one.app.folder) {
            firsts.push(one.clone());
        }
    }
    let mut went = None;
    for one in firsts {
        went = Some(tried(one));
        if !matches!(went, Some(Went::Not)) {
            break;
        }
    }
    went
}

fn tried(Waiting { app, query, after, raw }: Waiting) -> Went {
    let wait = match say_into(&app, &query, after, &raw, true) {
        Err(why) => why.status() == StatusCode::SERVICE_UNAVAILABLE,
        Ok(Err(Trouble::Folder(_))) => true,
        // Deleted since, or called something else. What was said is not lost with it.
        Ok(Err(Trouble::NotThere)) => match anew(&app, &query) {
            Ok(()) => return Went::Again,
            Err(why) => matches!(why, Trouble::Folder(_)),
        },
        Ok(_) => false,
    };
    if wait {
        return Went::Not;
    }
    WAITING.lock().unwrap_or_else(PoisonError::into_inner).retain(|w| !Arc::ptr_eq(&w.raw, &raw));
    Went::Down
}

/// The oldest first, until none is left.
fn until_heard() {
    const SOON: Duration = Duration::from_secs(2);
    let mut pause = SOON;
    loop {
        std::thread::sleep(pause);
        pause = match oldest() {
            Some(Went::Not) => (pause * 2).clamp(SOON, SOON * 15),
            Some(Went::Again | Went::Down) => Duration::ZERO,
            None => {
                // Whoever holds the next one starts this again, unless it did so just now.
                let mut runs = RUNS.lock().unwrap_or_else(PoisonError::into_inner);
                if !WAITING.lock().unwrap_or_else(PoisonError::into_inner).is_empty() {
                    continue;
                }
                *runs = false;
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Decoder, Log};
    use erle_core::spine::{Kind, Op};
    use std::collections::HashSet;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct Can(AtomicBool);
    impl Recogniser for Can {
        fn hear(&self, wav: &Path) -> Option<String> {
            let raw = std::fs::read(wav).unwrap();
            self.0.load(Ordering::SeqCst).then(|| format!("Said number {}.", raw[raw.len() - 1]))
        }
    }
    struct Same;
    impl Cleaner for Same {
        fn clean(&self, heard: &str) -> Option<String> {
            Some(heard.into())
        }
    }
    struct Whole;
    impl Decoder for Whole {
        fn decode(&self, raw: &[u8]) -> Result<tempfile::NamedTempFile, String> {
            let file = tempfile::NamedTempFile::new().unwrap();
            std::fs::write(file.path(), raw).unwrap();
            Ok(file)
        }
    }
    struct NoKeys;
    impl erle_core::pipe::Keys for NoKeys {
        fn put(&self, _: &str) -> erle_core::typing::Landed {
            unreachable!("nothing is typed")
        }
    }

    fn roll(seed: &mut u64, sides: usize) -> usize {
        *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (*seed >> 33) as usize % sides
    }

    /// What waits is one list for the program, so these take turns.
    static ALONE: Mutex<()> = Mutex::new(());

    #[test]
    fn what_is_wrong_with_one_persons_recording_keeps_no_other_waiting() {
        let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        let disk = tempfile::tempdir().unwrap();
        let person = |name: &str, hears: bool| {
            let folder = disk.path().join(name);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("Plan.md"), "First.\n").unwrap();
            Arc::new(App {
                key: "k".into(), max_upload: 100_000, log_text: false, names: folder.join("Style sheet.md"), apk: "none".into(), here: String::new(),
                decoder: Arc::new(Whole), ears: Arc::new(Can(AtomicBool::new(hears))), cleaner: Arc::new(Same), typist: None, keys: Arc::new(NoKeys), assistant: None, editor: None,
                house: "none".into(), folder: Some(folder), near: None, now: Arc::new(|| "2026-12-27 10:00".into()), log: Arc::new(|_| {}), people: None,
            })
        };
        let (kari, ola) = (person("Kari", false), person("Ola", true));
        let wait = |app: &Arc<App>, n: u8| {
            let mut raw = vec![0; 3000];
            raw[2999] = n;
            WAITING.lock().unwrap().push(Waiting { app: app.clone(), query: "name=Plan".into(), after: Some(1), raw: Arc::new(raw) });
        };
        wait(&kari, 1);
        wait(&ola, 2);
        wait(&ola, 3);
        assert!(matches!(oldest(), Some(Went::Down)) && matches!(oldest(), Some(Went::Down)));
        assert!(matches!(oldest(), Some(Went::Not)));
        let read = |name: &str| std::fs::read_to_string(disk.path().join(name).join("Plan.md")).unwrap();
        assert!(read("Ola").contains("number 2") && read("Ola").contains("number 3") && !read("Kari").contains("number"));
        WAITING.lock().unwrap().clear();
    }

    /// Whatever is said, cut and typed while something to hear with comes and goes, the promises
    /// of spec/Held.tla hold.
    #[test]
    fn whatever_is_said_while_nothing_can_hear_the_code_keeps_what_the_spec_promises() {
        let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        for start in 0..60 {
            let mut seed = start;
            let disk = tempfile::tempdir().unwrap();
            let vault = Vault { root: disk.path().to_path_buf() };
            std::fs::write(disk.path().join("Plan.md"), ["", "First.\n", "First.\n\nLast.\n"][roll(&mut seed, 3)]).unwrap();
            let can = Arc::new(Can(AtomicBool::new(false)));
            let log: Log = Arc::new(|_| {});
            let app = Arc::new(App {
                key: "k".into(), max_upload: 100_000, log_text: false, names: disk.path().join("Style sheet.md"), apk: "none".into(), here: String::new(),
                decoder: Arc::new(Whole), ears: can.clone(), cleaner: Arc::new(Same), typist: None, keys: Arc::new(NoKeys), assistant: None, editor: None,
                house: "none".into(), folder: Some(vault.root.clone()), near: None, now: Arc::new(|| "2026-12-27 10:00".into()), log, people: None,
            });
            let doc = || vault.open("Plan").unwrap_or_default();
            // Which part each was said after and in which turn, and the parts that were cut.
            let mut place: Vec<(Option<u32>, u32)> = Vec::new();
            let (mut caret, mut turn, mut typed) = (None, 0, 0);
            let mut gone: HashSet<String> = HashSet::new();
            let mut deleted = false;
            for step in 0..40 {
                let now = doc();
                let ids: Vec<u32> = now.blocks().iter().map(|b| b.id).collect();
                match roll(&mut seed, 12) {
                    0..=3 if place.len() < 12 => {
                        let mut raw = vec![0; 3000];
                        *raw.last_mut().unwrap() = place.len() as u8 + 1;
                        place.push((caret.or(ids.last().copied()), turn));
                        let at = caret.map_or(String::new(), |id: u32| format!("&after={id}"));
                        let answer = say(&app, &format!("name=Plan&later=1{at}"), raw);
                        if answer.status() == StatusCode::NOT_FOUND {
                            place.pop(); // the app is told, and nothing is held
                        } else {
                            assert_eq!(answer.status(), StatusCode::OK);
                            let new = doc().blocks().iter().map(|b| b.id).max();
                            if caret.is_some() && doc().blocks().len() > ids.len() {
                                caret = new;
                            }
                        }
                    }
                    4 => {
                        caret = (!ids.is_empty() && roll(&mut seed, 4) > 0).then(|| ids[roll(&mut seed, ids.len())]);
                        turn += 1;
                    }
                    5 if !ids.is_empty() => {
                        let cut = &now.blocks()[roll(&mut seed, ids.len())];
                        vault.change("Plan", &Op::Cut { id: cut.id }, "now").unwrap();
                        gone.insert(cut.text.clone());
                        if caret == Some(cut.id) {
                            caret = None;
                        }
                    }
                    6 if !deleted => {
                        typed += 1;
                        let after = (!ids.is_empty()).then(|| ids[roll(&mut seed, ids.len())]);
                        vault.change("Plan", &Op::Add { after, level: 0, text: format!("Typed {typed}."), kind: Kind::Hand }, "now").unwrap();
                    }
                    7 | 8 => can.0.store(roll(&mut seed, 2) == 0, Ordering::SeqCst),
                    9 if roll(&mut seed, 12) == 0 && !deleted => {
                        gone.extend(now.blocks().iter().map(|b| b.text.clone()));
                        std::fs::remove_file(disk.path().join("Plan.md")).unwrap();
                        (deleted, caret) = (true, None);
                    }
                    _ => {
                        oldest();
                        deleted = deleted && !disk.path().join("Plan.md").exists();
                    }
                }
                if step == 39 {
                    // Something can hear for long enough.
                    can.0.store(true, Ordering::SeqCst);
                    while oldest().is_some() {}
                }
                let now = doc();
                let stands = |n: usize| now.blocks().iter().position(|b| b.text == format!("Said number {n}."));
                let waits: Vec<usize> = WAITING.lock().unwrap().iter().map(|w| usize::from(w.raw[w.raw.len() - 1])).collect();
                let at = format!("seed {start}, step {step}: {waits:?} wait, {:?}\n{}", place, now.markdown());
                assert!(step < 39 || waits.is_empty(), "InTheEnd, {at}");
                for (n, (after, turn)) in (1..).zip(&place) {
                    let there = now.blocks().iter().filter(|b| b.text == format!("Said number {n}.")).count();
                    let count = there + waits.iter().filter(|w| **w == n).count() + usize::from(gone.contains(&format!("Said number {n}.")));
                    assert_eq!(count, 1, "SaidOnce, {n}, {at}");
                    let Some(x) = stands(n) else { continue };
                    if let Some(p) = now.blocks().iter().position(|b| Some(b.id) == *after).filter(|_| gone.is_empty()) {
                        assert!(p < x, "InPlace, {n}, {at}");
                    }
                    for (m, (_, other)) in (1..).zip(&place).skip(n) {
                        if let Some(y) = stands(m).filter(|_| other == turn && gone.is_empty()) {
                            assert!(x < y, "InOrder, {n} and {m}, {at}");
                        }
                    }
                }
            }
        }
    }
}
