//! A computer that follows another hears with it. The recogniser and the cleaner are set up on
//! the server, once, as its editor is. If the server is out of reach, or does not hear, this
//! computer tries its own, if it has them.

use crate::follow::{self, Http};
use crate::people::key;
use crate::vault::{Trouble, Vault};
use crate::{asked, json, note_done, refuse, say_into, sent_as, short, App, Turn, ONE_AT_A_TIME};
use axum::http::StatusCode;
use axum::response::Response;
use erle_core::pipe::{Cleaner, Recogniser};
use erle_core::spine::Spine;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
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
    /// Which document it was said into, and nothing else of what was asked.
    query: String,
    after: Option<u32>,
    raw: Arc<Vec<u8>>,
    /// Where it is on the disk until its words are in the document. A number, in the order they
    /// were said, and a name that no other ever has.
    file: PathBuf,
}

/// Those this service has, the oldest first. Each is on the disk as well.
static WAITING: Mutex<Vec<Waiting>> = Mutex::new(Vec::new());

/// Whether somebody is trying to have them heard.
static RUNS: Mutex<bool> = Mutex::new(false);

/// The places on the disk that are this service's, and the lock that keeps every other one out.
static MINE: Mutex<Vec<(PathBuf, File)>> = Mutex::new(Vec::new());

/// No more than this is held for one person: more than an hour of speech.
const MOST: usize = if cfg!(test) { 60_000 } else { 150_000_000 };

/// Where what was held for a place came to stand: in which document, after what, and as what.
type Landed = (PathBuf, String, Option<u32>, u32);
static LANDED: Mutex<Vec<Landed>> = Mutex::new(Vec::new());

/// How many of those are remembered on the disk, for each folder.
const REMEMBERED: usize = 200;

fn locked<T>(what: &'static Mutex<T>) -> MutexGuard<'static, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where the recordings said into this folder wait: each folder has a place of its own, so what
/// was said into one cannot come to stand in another. None if the folder is not there now.
fn place(held: Option<&Path>, folder: &Path) -> Option<PathBuf> {
    let folder = std::fs::canonicalize(folder).ok()?;
    Some(held?.join(&short(&format!("{folder:?}"))[..32]))
}

fn id(file: &Path) -> &str {
    file.file_name().and_then(|name| name.to_str()).unwrap_or_default()
}

/// The recordings in a place, in the order they were said.
fn numbered(place: &Path) -> std::io::Result<Vec<(u64, PathBuf)>> {
    let mut all: Vec<(u64, PathBuf)> = std::fs::read_dir(place)?.flatten().filter_map(|f| Some((id(&f.path()).split_once('-')?.0.parse().ok()?, f.path()))).collect();
    all.sort();
    Ok(all)
}

/// Make the place this service's, and take up what waits there. Not if another service has it.
fn open(app: &Arc<App>) -> std::io::Result<PathBuf> {
    let place = app.folder.as_ref().and_then(|folder| place(app.held.as_deref(), folder)).ok_or(std::io::ErrorKind::NotFound)?;
    let mut mine = locked(&MINE);
    if mine.iter().any(|(known, _)| *known == place) {
        return Ok(place);
    }
    let (mut make, mut with) = (std::fs::DirBuilder::new(), File::options());
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        make.mode(0o700);
        with.mode(0o600);
    }
    make.recursive(true).create(&place)?;
    // Read as well: Windows locks no file that is open for adding alone.
    let lock = with.create(true).read(true).append(true).open(place.join("lock"))?;
    lock.try_lock()?;
    take_up(app, &place)?;
    mine.push((place.clone(), lock));
    Ok(place)
}

fn take_up(app: &Arc<App>, place: &Path) -> std::io::Result<()> {
    let files = numbered(place)?;
    // One that was being written when the service was stopped. Nobody was told it was saved.
    for half in std::fs::read_dir(place)?.flatten().filter(|f| f.file_name().to_string_lossy().starts_with(".tmp")) {
        let _ = std::fs::remove_file(half.path());
    }
    let root = app.folder.clone().unwrap_or_default();
    let stood: Vec<(String, Option<u32>, u32)> = std::fs::read(place.join("landed")).ok().and_then(|raw| serde_json::from_slice(&raw).ok()).unwrap_or_default();
    locked(&LANDED).extend(stood.into_iter().map(|(name, after, new)| (root.clone(), name, after, new)));
    for (_, file) in files {
        let Some(one) = read(app, &file) else {
            (app.log)(format!("  waiting  {} could not be read", file.display()));
            continue;
        };
        // It may have been stopped before it wrote down that it had been given this.
        if let Some(once) = sent_as(&one.query) {
            let _ = note_done(&root, &once);
        }
        if !stands_already(&one) || !delete(&one) {
            locked(&WAITING).push(one);
        }
    }
    Ok(())
}

/// A line that says where it goes, and then the recording as it came.
fn read(app: &Arc<App>, file: &Path) -> Option<Waiting> {
    let mut raw = std::fs::read(file).ok()?;
    let end = raw.iter().position(|b| *b == b'\n')?;
    let (query, after) = serde_json::from_slice(&raw[..end]).ok()?;
    raw.drain(..=end);
    Some(Waiting { app: app.clone(), query, after, raw: Arc::new(raw), file: file.to_path_buf() })
}

/// It is on the disk, whole, when this answers that it is.
fn hold(app: &Arc<App>, query: &str, after: Option<u32>, raw: Vec<u8>) -> std::io::Result<()> {
    let place = open(app)?;
    let mut waiting = locked(&WAITING);
    if waiting.iter().filter(|w| w.app.folder == app.folder).map(|w| w.raw.len()).sum::<usize>() + raw.len() > MOST {
        return Err(std::io::Error::other("too much waits already"));
    }
    let mut said: Vec<String> = query.split('&').find(|part| part.starts_with("name=")).map(String::from).into_iter().collect();
    said.extend(sent_as(query).map(|once| format!("once={once}")));
    let query = said.join("&");
    let number = numbered(&place)?.last().map_or(1, |(last, _)| last + 1);
    let file = place.join(format!("{number:08}-{}", key()));
    // Readable by this person alone from the start.
    let mut new = tempfile::NamedTempFile::new_in(&place)?;
    writeln!(new, "{}", serde_json::json!([query, after]))?;
    new.write_all(&raw)?;
    new.as_file().sync_all()?;
    new.persist_noclobber(&file)?;
    #[cfg(unix)]
    let _ = File::open(&place).and_then(|place| place.sync_all());
    waiting.push(Waiting { app: app.clone(), query, after, raw: Arc::new(raw), file });
    Ok(())
}

fn delete(one: &Waiting) -> bool {
    match std::fs::remove_file(&one.file) {
        Err(why) if why.kind() != std::io::ErrorKind::NotFound => {
            (one.app.log)(format!("  waiting  {} could not be deleted: {why}", one.file.display()));
            false
        }
        _ => true,
    }
}

/// Something to know after a restart, in the same place: whole or not there at all.
fn put(place: &Path, name: &str, what: &serde_json::Value) -> std::io::Result<()> {
    let mut new = tempfile::NamedTempFile::new_in(place)?;
    new.write_all(what.to_string().as_bytes())?;
    new.persist(place.join(name)).map(|_| ()).map_err(|e| e.error)
}

/// The recording that lands now: its name, its words as a mark, how many parts read so before,
/// and whether it has landed. One lands at a time in each place.
type About = (String, String, usize, bool);

/// Its words are about to be written, which is written down first: if more parts read so when
/// this starts again, they were.
pub fn about_to(file: &Path, words: &str, doc: &Spine) -> std::io::Result<()> {
    let mark = short(words.trim());
    let there = reading(doc, &mark).count();
    put(file.parent().unwrap_or(file), "about", &serde_json::json!([id(file), mark, there, false]))
}

fn reading<'a>(doc: &'a Spine, mark: &'a str) -> impl Iterator<Item = u32> + 'a {
    doc.blocks().iter().filter(move |b| short(b.text.trim()) == mark).map(|b| b.id)
}

/// Its words are in the document, as part `new`.
pub fn written(root: &Path, name: &str, file: &Path, after: Option<u32>, new: u32) {
    let mut landed = locked(&LANDED);
    landed.retain(|(r, n, a, _)| (r.as_path(), n.as_str(), *a) != (root, name, after));
    landed.push((root.to_path_buf(), name.to_string(), after, new));
    let here: Vec<_> = landed.iter().filter(|(r, ..)| r == root).map(|(_, name, after, new)| (name, after, new)).collect();
    let place = file.parent().unwrap_or(root);
    // If it cannot be, what lands after a restart may stand in another order. Nothing is lost.
    let _ = put(place, "landed", &serde_json::json!(here[here.len().saturating_sub(REMEMBERED)..]));
    let _ = put(place, "about", &serde_json::json!([id(file), "", 0, true]));
}

/// Whether its words are in the document, though the recording is still here: the service was
/// stopped between the two, or could not write all that goes with them.
fn stands_already(one: &Waiting) -> bool {
    let (Some(root), Some(name)) = (&one.app.folder, asked(&one.query, "name")) else { return false };
    let about = one.file.parent().and_then(|place| std::fs::read(place.join("about")).ok()).and_then(|raw| serde_json::from_slice::<About>(&raw).ok());
    let Some((_, mark, before, landed)) = about.filter(|(of, ..)| of == id(&one.file)) else { return false };
    if landed {
        return true;
    }
    let _one = locked(&ONE_AT_A_TIME);
    let Ok(doc) = (Vault { root: root.clone() }).open(&name) else { return false };
    if reading(&doc, &mark).count() <= before {
        return false;
    }
    if let Some(new) = reading(&doc, &mark).max() {
        written(root, &name, &one.file, stand(root, &name, one.after, &doc, Some(new)), new);
    }
    true
}

/// The part to stand after, past what was held for the same place and stands there already. If
/// the part it was said after is gone, the last one. `new` is not counted as there.
pub fn stand(root: &Path, name: &str, said: Option<u32>, doc: &Spine, new: Option<u32>) -> Option<u32> {
    let parts: Vec<u32> = doc.blocks().iter().map(|b| b.id).filter(|id| Some(*id) != new).collect();
    let landed = locked(&LANDED);
    let mut after = said;
    // What is new has a higher number than what it stands after, so this ends.
    while let Some((.., new)) = landed.iter().find(|(r, n, a, new)| (r.as_path(), n.as_str(), *a) == (root, name, after) && after < Some(*new) && parts.contains(new)) {
        after = Some(*new);
    }
    after.filter(|id| parts.contains(id)).or_else(|| said.and(parts.last().copied()))
}

/// Go on with what waited when the service last ended.
pub fn go_on(app: Arc<App>) {
    let all = all_open(&app);
    let mine: Vec<PathBuf> = locked(&MINE).iter().map(|(place, _)| place.clone()).collect();
    let places = app.held.iter().filter_map(|held| std::fs::read_dir(held).ok()).flatten().flatten().map(|place| place.path());
    let left: usize = places.filter(|place| !mine.contains(place)).filter_map(|place| Some(numbered(&place).ok()?.len())).sum();
    if left > 0 {
        (app.log)(format!("  waiting  {left} recordings are for a folder that is not open here"));
    }
    if !all {
        std::thread::spawn(move || while !all_open(&app) {
            std::thread::sleep(Duration::from_secs(30));
        });
    }
}

/// Whether everything that waits for somebody here is this service's to try. Another that is
/// just ending may have it still, or a disk may not be there yet.
fn all_open(app: &Arc<App>) -> bool {
    let waits = |folder: &Path| place(app.held.as_deref(), folder).is_some_and(|place| place.is_dir());
    let mut all = app.folder.as_ref().is_none_or(|folder| place(app.held.as_deref(), folder).is_some());
    let owner = Some(app.clone()).filter(|app| app.folder.as_deref().is_some_and(waits));
    let guests = app.people.as_ref().map(|people| people.whose(app, waits)).unwrap_or_default();
    for one in owner.into_iter().chain(guests) {
        all &= open(&one).is_ok();
    }
    run();
    all
}

fn run() {
    // The walk below tries them itself.
    if !cfg!(test) && !std::mem::replace(&mut *locked(&RUNS), true) {
        std::thread::spawn(until_heard);
    }
}

/// A recording said into a document. With `later=1` it is held if nothing can hear it now, and
/// said into the document once something can. If it cannot be put on the disk it is refused:
/// in memory alone it could be lost after somebody was told that it was saved.
pub fn say(app: &Arc<App>, query: &str, raw: Vec<u8>) -> Response {
    let name = asked(query, "name").unwrap_or_default();
    let after = match asked(query, "after").map(|a| a.parse::<u32>()) {
        Some(Err(_)) => return refuse(StatusCode::BAD_REQUEST, "after"),
        Some(Ok(id)) => Some(id),
        // The end is where the document ends as this is said, not when it is heard.
        None => app.folder.as_ref().and_then(|root| Vault { root: root.clone() }.open(&name).ok()?.blocks().last().map(|b| b.id)),
    };
    // Sent again by an app that lost the answer.
    let once = sent_as(query);
    if once.is_some() && locked(&WAITING).iter().any(|w| w.app.folder == app.folder && sent_as(&w.query) == once) {
        return json(StatusCode::OK, serde_json::json!({"later": true}));
    }
    match say_into(app, query, after, &raw, None) {
        Ok(done) => crate::answer(app, "say", &name, done),
        Err(why) if why.status() == StatusCode::SERVICE_UNAVAILABLE && app.folder.is_some() && asked(query, "later").as_deref() == Some("1") => {
            if let Err(not) = hold(app, query, after, raw) {
                (app.log)(format!("  waiting  a recording could not be saved: {not}"));
                return why;
            }
            run();
            json(StatusCode::OK, serde_json::json!({"later": true}))
        }
        Err(why) => why,
    }
}

/// The document it was said into, made again.
fn anew(app: &App, query: &str) -> Result<(), Trouble> {
    let (root, name) = (app.folder.clone().ok_or(Trouble::NotThere)?, asked(query, "name").unwrap_or_default());
    // The parts of the new one are numbered from the start again.
    locked(&LANDED).retain(|(r, n, ..)| (r, n) != (&root, &name));
    Vault { root }.create(&name, None, &(app.now)()).map(|_| ())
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
    for one in locked(&WAITING).iter() {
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

fn tried(one: Waiting) -> Went {
    let Waiting { app, query, after, raw, file } = &one;
    // A disk that is not there now is waited for, and no folder is made in its place.
    if !app.folder.as_ref().is_some_and(|root| root.is_dir()) {
        return Went::Not;
    }
    // If it is sent again meanwhile, that waits until this is over.
    let once = sent_as(query);
    let _turn = once.as_deref().map(Turn::wait);
    let wait = !stands_already(&one) && match say_into(app, query, *after, raw, Some(file)) {
        Err(why) => why.status() == StatusCode::SERVICE_UNAVAILABLE,
        Ok(Err(Trouble::Folder(_))) => true,
        // Deleted since, or called something else. What was said is not lost with it.
        Ok(Err(Trouble::NotThere)) => match anew(app, query) {
            Ok(()) => return Went::Again,
            Err(why) => matches!(why, Trouble::Folder(_)),
        },
        Ok(_) => false,
    };
    // One that cannot be deleted stays the next, so that what is known of it is not written over.
    if wait || !delete(&one) {
        return Went::Not;
    }
    if let (Some(root), Some(once)) = (&app.folder, &once) {
        let _ = note_done(root, once);
    }
    locked(&WAITING).retain(|w| w.file != *file);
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
                let mut runs = locked(&RUNS);
                if !locked(&WAITING).is_empty() {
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
                house: "none".into(), folder: Some(folder), held: Some(disk.path().join("held")), near: None, now: Arc::new(|| "2026-12-27 10:00".into()), log: Arc::new(|_| {}), people: None,
            })
        };
        let (kari, ola) = (person("Kari", false), person("Ola", true));
        let wait = |app: &Arc<App>, n: u8| {
            let mut raw = vec![0; 3000];
            raw[2999] = n;
            hold(app, "name=Plan", Some(1), raw).unwrap();
        };
        wait(&kari, 1);
        wait(&ola, 2);
        wait(&ola, 3);
        assert!(matches!(oldest(), Some(Went::Down)) && matches!(oldest(), Some(Went::Down)));
        assert!(matches!(oldest(), Some(Went::Not)));
        let read = |name: &str| std::fs::read_to_string(disk.path().join(name).join("Plan.md")).unwrap();
        assert!(read("Ola").contains("number 2") && read("Ola").contains("number 3") && !read("Kari").contains("number"));
        // Kari's is still there after a restart, and counts towards what may wait for her.
        stop();
        again(&kari);
        assert_eq!(locked(&WAITING).len(), 1);
        assert!(hold(&kari, "name=Plan", None, vec![0; MOST - 3000]).is_ok());
        assert!(hold(&kari, "name=Plan", None, vec![0; 1]).is_err());
        assert!(hold(&ola, "name=Plan", None, vec![0; 3000]).is_ok());
        stop();
    }

    /// All that is only in memory is gone, as when the service ends.
    fn stop() {
        locked(&WAITING).clear();
        locked(&LANDED).clear();
        locked(&MINE).clear();
    }

    /// It starts again. A program that another test starts has the lock for a moment as well, so
    /// this is tried more than once, as `go_on` does.
    fn again(app: &Arc<App>) {
        for _ in 0..200 {
            if open(app).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the place is still another's");
    }

    fn on_disk(place: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        numbered(place).unwrap_or_default().into_iter().map(|(_, file)| (file.clone(), std::fs::read(&file).unwrap())).collect()
    }

    /// Whatever is said, cut and typed while something to hear with comes and goes, the promises
    /// of spec/Held.tla hold.
    #[test]
    fn whatever_is_said_while_nothing_can_hear_the_code_keeps_what_the_spec_promises() {
        let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        for start in 0..60 {
            let mut seed = start;
            let disk = tempfile::tempdir().unwrap();
            let held = tempfile::tempdir().unwrap();
            let vault = Vault { root: disk.path().to_path_buf() };
            std::fs::write(disk.path().join("Plan.md"), ["", "First.\n", "First.\n\nLast.\n"][roll(&mut seed, 3)]).unwrap();
            let can = Arc::new(Can(AtomicBool::new(false)));
            let log: Log = Arc::new(|_| {});
            let app = Arc::new(App {
                key: "k".into(), max_upload: 100_000, log_text: false, names: disk.path().join("Style sheet.md"), apk: "none".into(), here: String::new(),
                decoder: Arc::new(Whole), ears: can.clone(), cleaner: Arc::new(Same), typist: None, keys: Arc::new(NoKeys), assistant: None, editor: None,
                house: "none".into(), folder: Some(vault.root.clone()), held: Some(held.path().to_path_buf()), near: None, now: Arc::new(|| "2026-12-27 10:00".into()), log, people: None,
            });
            let place_held = place(Some(held.path()), disk.path()).unwrap();
            let doc = || vault.open("Plan").unwrap_or_default();
            // Which part each was said after and in which turn, and the parts that were cut.
            let mut place: Vec<(Option<u32>, u32)> = Vec::new();
            let (mut caret, mut turn, mut typed) = (None, 0, 0);
            let mut gone: HashSet<String> = HashSet::new();
            let mut deleted = false;
            for step in 0..40 {
                let now = doc();
                let ids: Vec<u32> = now.blocks().iter().map(|b| b.id).collect();
                match roll(&mut seed, 14) {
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
                    // It is stopped, between two things it does or after the words are written
                    // and before anything is known of it, and starts again.
                    10 | 11 => {
                        let (before, landed) = (on_disk(&place_held), std::fs::read(place_held.join("landed")));
                        if roll(&mut seed, 2) == 0 && matches!(oldest(), Some(Went::Down)) {
                            before.iter().for_each(|(file, raw)| std::fs::write(file, raw).unwrap());
                            match landed {
                                Ok(landed) => std::fs::write(place_held.join("landed"), landed).unwrap(),
                                Err(_) => drop(std::fs::remove_file(place_held.join("landed"))),
                            }
                            let (file, raw) = &before[0];
                            let said = short(&format!("Said number {}.", raw[raw.len() - 1]));
                            put(&place_held, "about", &serde_json::json!([id(file), said, 0, false])).unwrap();
                        }
                        stop();
                        again(&app);
                        deleted = deleted && !disk.path().join("Plan.md").exists();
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
                assert_eq!(on_disk(&place_held).iter().map(|(_, raw)| usize::from(raw[raw.len() - 1])).collect::<Vec<_>>(), waits, "NothingKept, {at}");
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
