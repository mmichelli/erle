//! Puts in a new Erle by itself, on Linux where the programs are in `~/.local/bin`, and on Windows:
//! docs/updates.md. What it promises is in `spec/Update.tla`, and whether something is a new
//! version, and the very file, is decided in `update.rs`.
//!
//! Everything it knows is on the disk, in a folder of its own: the signed list as it came, which is
//! checked again each time it is read, the download as far as it got, and how often each was tried.

use crate::real::{reaching, short};
use crate::update::{self, New};
use crate::Log;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const FROM: &str = "https://github.com/mmichelli/erle/releases/latest/download/";
const HOUR: u64 = 60 * 60;
const DAY: u64 = 24 * HOUR;
/// `MaxTries` in the specification.
const TRIES: u32 = 3;
/// No Erle is as large as this.
const MOST: u64 = 500_000_000;
/// How long the writer has to have been still.
const STILL: Duration = Duration::from_secs(60);
/// How long a new one may take to show that it works. It gives itself up a little sooner.
const PATIENCE: Duration = Duration::from_secs(90);

/// What a trial ends with when no answer came in time. The computer may only be busy.
const LATE: i32 = 75;

/// The version stands in the program with its name before it.
static ERLE: &str = concat!("erle ", env!("CARGO_PKG_VERSION"));

pub fn version() -> &'static str {
    ERLE.trim_start_matches("erle ")
}

fn locked<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

fn clock() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// How many questions are being answered now, and when the writer last wrote or said something.
static ASKED: AtomicUsize = AtomicUsize::new(0);
static TOUCHED: Mutex<Option<Instant>> = Mutex::new(None);

/// One question, for as long as it takes to answer it.
pub(crate) struct Asked(bool);

impl Asked {
    pub fn now(path: &str) -> Asked {
        ASKED.fetch_add(1, Ordering::SeqCst);
        // The app and other computers ask for these by themselves.
        let writer = !matches!(path, "/docs" | "/doc" | "/note" | "/editor" | "/update") && !path.starts_with("/follow");
        Asked::touch(writer);
        Asked(writer)
    }

    fn touch(writer: bool) {
        if writer {
            *locked(&TOUCHED) = Some(Instant::now());
        }
    }
}

impl Drop for Asked {
    fn drop(&mut self) {
        Asked::touch(self.0);
        ASKED.fetch_sub(1, Ordering::SeqCst);
    }
}

fn answering() -> bool {
    ASKED.load(Ordering::SeqCst) > 0
}

fn quiet() -> bool {
    !answering() && locked(&TOUCHED).is_none_or(|at| at.elapsed() >= STILL)
}

/// Whether the writer has to fetch the new one themselves.
static STUCK: AtomicBool = AtomicBool::new(false);

pub fn stuck() -> bool {
    STUCK.load(Ordering::SeqCst)
}

/// How a new one is put in here.
#[derive(Debug, Clone, PartialEq)]
pub enum Way {
    /// The programs stand in this folder and are changed there, while they run.
    Folder(PathBuf),
    /// The installer does it, when the app has closed.
    Setup,
    /// This app on a Mac. The new one is made ready beside it, and they change places when it closes.
    Bundle(PathBuf),
}

impl Way {
    /// None where somebody else looks after it: a package, a build, a folder that was copied.
    pub fn here(program: &Path, attended: bool) -> Option<Way> {
        let set = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
        if cfg!(target_os = "macos") {
            return Way::bundle(program, &set("HOME")?).filter(|_| attended && cfg!(target_arch = "aarch64"));
        }
        if !cfg!(target_arch = "x86_64") {
            return None;
        }
        if cfg!(windows) {
            return attended.then(|| set("LOCALAPPDATA")).flatten().and_then(|own| Way::setup(program, &own));
        }
        if cfg!(target_os = "linux") && !attended {
            return Way::folder(program, &set("HOME")?);
        }
        None
    }

    fn setup(program: &Path, own: &Path) -> Option<Way> {
        let home = own.join("Programs").join("Erle").canonicalize().ok()?;
        (program.canonicalize().ok()?.parent()?.parent()? == home).then_some(Way::Setup)
    }

    fn folder(program: &Path, home: &Path) -> Option<Way> {
        let home = home.canonicalize().ok()?;
        let bin = home.join(".local/bin").canonicalize().ok()?;
        let ours = program == bin.join("erle") && bin.starts_with(&home) && same_owner(program, &home);
        ours.then_some(Way::Folder(bin))
    }

    /// An app where a person keeps apps. One that was opened where it was downloaded runs from a
    /// place that cannot be written to: that comes to nothing, and then they are asked to get it.
    fn bundle(program: &Path, home: &Path) -> Option<Way> {
        let app = program.ancestors().nth(3).filter(|app| app.extension().is_some_and(|e| e == "app"))?;
        let kept = [Path::new("/Applications"), &home.join("Applications")].contains(&app.parent()?);
        (kept || app.components().any(|part| part.as_os_str() == "AppTranslocation")).then(|| Way::Bundle(app.into()))
    }

    fn file(&self) -> &'static str {
        match self {
            Way::Folder(_) => "erle.deb",
            Way::Setup => "Erle-setup.exe",
            Way::Bundle(_) => "Erle-mac.zip",
        }
    }
}

#[cfg(unix)]
fn same_owner(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let owner = |path: &Path| path.metadata().map(|m| m.uid()).ok();
    owner(a).is_some() && owner(a) == owner(b)
}

#[cfg(not(unix))]
fn same_owner(_: &Path, _: &Path) -> bool {
    true
}

/// What is remembered from one start to the next. Times are seconds, as the clock says.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// When to look at the list again.
    look: u64,
    /// When to try again what did not work.
    again: u64,
    /// Since when it does not work, while there is a new one.
    since: Option<u64>,
    /// What came last was not the file of the list.
    wrong: bool,
    /// How often each version was tried.
    tries: BTreeMap<String, u32>,
}

impl Kept {
    fn count(&mut self, new: &New) {
        *self.tries.entry(new.version.clone()).or_default() += 1;
    }

    fn take_back(&mut self, new: &New) {
        let tries = self.tries.entry(new.version.clone()).or_default();
        *tries = tries.saturating_sub(1);
    }
}

fn remembered(kept: &Path) -> Kept {
    std::fs::read(kept.join("state.json")).ok().and_then(|s| serde_json::from_slice(&s).ok()).unwrap_or_default()
}

/// Not reached yet. A clock that was put back does not hold it up for longer than was meant.
fn waits(until: u64, now: u64) -> bool {
    now < until && until - now <= DAY
}

/// How a download went.
enum Got {
    Whole,
    /// It broke off. What came is kept, and it goes on from there.
    Cut(String),
    /// It is not the file of the list, and is thrown away.
    Wrong(String),
}

/// Why a new one was not put in.
#[derive(Debug)]
enum Not {
    /// It does not work here, and never will.
    Broken(String),
    /// It may work the next time.
    Yet(String),
}

impl From<io::Error> for Not {
    fn from(why: io::Error) -> Not {
        Not::Yet(short(why))
    }
}

pub struct Updates {
    way: Way,
    from: String,
    key: String,
    /// The version that runs.
    here: String,
    /// The folder everything about it is kept in.
    kept: PathBuf,
    now: Arc<dyn Fn() -> u64 + Send + Sync>,
    quiet: fn() -> bool,
    patience: Duration,
    log: Log,
    state: Mutex<Kept>,
    /// The one that is here, whole and checked.
    ready: Mutex<Option<New>>,
}

impl Updates {
    /// None where nothing is to be put in.
    pub fn of_this_computer(program: &Path, attended: bool, setting: impl Fn(&str) -> Option<String>, log: Log) -> Option<Updates> {
        if setting("UPDATES").is_some_and(|v| matches!(v.to_lowercase().as_str(), "off" | "0" | "false" | "no")) {
            return None;
        }
        // Only a build for tests can be told to look elsewhere, or to trust another key.
        let told = |name: &str| setting(name).filter(|_| cfg!(debug_assertions));
        let key = told("UPDATES_KEY").or_else(|| update::key().map(String::from))?;
        let from = told("UPDATES_FROM").unwrap_or_else(|| FROM.into());
        Some(Updates::new(Way::here(program, attended)?, from, key, crate::people::update()?, log))
    }

    fn new(way: Way, from: String, key: String, kept: PathBuf, log: Log) -> Updates {
        let state = remembered(&kept);
        Updates { way, from, key, here: version().into(), kept, now: Arc::new(clock), quiet, patience: PATIENCE, log, state: Mutex::new(state), ready: Mutex::default() }
    }

    /// Look after it for as long as this runs, on a thread of its own.
    pub fn begin(self: Arc<Self>) {
        std::thread::spawn(move || {
            // Two services of one person do not do it twice.
            let _one = loop {
                match self.alone() {
                    Some(one) => break one,
                    None => std::thread::sleep(STILL),
                }
            };
            *locked(&self.state) = remembered(&self.kept);
            self.settle();
            loop {
                let done = self.round();
                STUCK.store(self.is_stuck(), Ordering::SeqCst);
                if done {
                    // The new one takes over now, and holds on until then.
                    std::thread::sleep(Duration::from_secs(HOUR));
                }
                std::thread::sleep(STILL);
            }
        });
    }

    fn alone(&self) -> Option<File> {
        std::fs::create_dir_all(&self.kept).ok()?;
        let one = File::create(self.kept.join("lock")).ok()?;
        one.try_lock().ok()?;
        Some(one)
    }

    /// What there is to do now. Whether a new one was put in.
    fn round(&self) -> bool {
        let now = (self.now)();
        if !waits(self.state().look, now) {
            let looked = self.look();
            if let Err(why) = &looked {
                (self.log)(format!("  update   could not look: {why}"));
            }
            self.keep(|kept| kept.look = now + if looked.is_ok() { DAY } else { HOUR });
        }
        let known = self.known();
        if known.is_none() {
            self.keep(|kept| *kept = Kept { look: kept.look, ..Kept::default() });
        }
        let Some(new) = known.filter(|new| self.tried(new) < TRIES) else {
            self.clear(None);
            *locked(&self.ready) = None;
            return false;
        };
        self.clear(Some(&new));
        if waits(self.state().again, now) {
            return false;
        }
        if locked(&self.ready).as_ref() != Some(&new) {
            *locked(&self.ready) = None;
            match self.get(&new) {
                Got::Whole => {
                    self.keep(|kept| kept.wrong = false);
                    if !self.is_beside(&new) {
                        return false;
                    }
                    *locked(&self.ready) = Some(new.clone());
                }
                Got::Cut(why) => {
                    self.failed(&new, &why);
                    return false;
                }
                Got::Wrong(why) => {
                    let _ = std::fs::remove_file(self.download(&new));
                    self.keep(|kept| {
                        kept.count(&new);
                        kept.wrong = true;
                        // The release may have changed since the list was read.
                        kept.look = now + HOUR;
                    });
                    self.failed(&new, &why);
                    return false;
                }
            }
        }
        match &self.way {
            Way::Folder(bin) => self.change(bin, &new),
            // Until the app closes.
            Way::Setup | Way::Bundle(_) => false,
        }
    }

    fn state(&self) -> Kept {
        locked(&self.state).clone()
    }

    /// Change what is remembered, on the disk too.
    fn keep(&self, change: impl FnOnce(&mut Kept)) {
        let mut state = locked(&self.state);
        let was = state.clone();
        change(&mut state);
        if *state == was {
            return;
        }
        let kept = || -> io::Result<()> {
            let mut file = tempfile::NamedTempFile::new_in(&self.kept)?;
            file.write_all(&serde_json::to_vec(&*state)?)?;
            file.persist(self.kept.join("state.json"))?;
            Ok(())
        };
        if let Err(why) = kept() {
            (self.log)(format!("  update   nothing can be remembered: {}", short(why)));
        }
    }

    fn tried(&self, new: &New) -> u32 {
        self.state().tries.get(&new.version).copied().unwrap_or(0)
    }

    fn failed(&self, new: &New, why: &str) {
        (self.log)(format!("  update   {}: {why}", new.version));
        let now = (self.now)();
        self.keep(|kept| {
            kept.again = now + HOUR;
            kept.since.get_or_insert(now);
        });
    }

    /// It does not work here, and is not tried again.
    fn never(&self, new: &New, why: &str) {
        self.keep(|kept| {
            kept.tries.insert(new.version.clone(), TRIES);
        });
        *locked(&self.ready) = None;
        self.failed(new, why);
    }

    /// Three days have not been enough. Not where the file there is not ours: nobody is sent to
    /// fetch that by hand.
    fn is_stuck(&self) -> bool {
        let state = self.state();
        locked(&self.ready).is_none() && !state.wrong && state.since.is_some_and(|since| (self.now)().saturating_sub(since) >= 3 * DAY)
    }

    /// Get the list, and keep it if there is a new version in it.
    fn look(&self) -> Result<(), String> {
        let get = |name: &str, most: u64| -> Result<Vec<u8>, String> {
            let mut answer = match agent(Duration::from_secs(60)).get(format!("{}{name}", self.from)).call() {
                // A release without a list says that there is nothing new.
                Err(ureq::Error::StatusCode(404)) => return Ok(Vec::new()),
                answer => answer.map_err(short)?,
            };
            answer.body_mut().with_config().limit(most).read_to_vec().map_err(short)
        };
        let (list, sig) = (get("latest.json", 100_000)?, get("latest.sig", 1_000)?);
        if update::newer(&list, &sig, self.way.file(), &self.here, &self.key).is_some() {
            std::fs::write(self.kept.join("latest.json"), list).map_err(short)?;
            std::fs::write(self.kept.join("latest.sig"), sig).map_err(short)?;
        }
        Ok(())
    }

    /// The new version of the list that is kept, whose signature is checked here each time.
    fn known(&self) -> Option<New> {
        let read = |name: &str| std::fs::read(self.kept.join(name)).ok();
        update::newer(&read("latest.json")?, &read("latest.sig")?, self.way.file(), &self.here, &self.key).filter(|new| new.size <= MOST)
    }

    /// The version comes first: on Windows the name has to end as it does.
    fn download(&self, new: &New) -> PathBuf {
        self.kept.join(format!("{}-{}", new.version, self.way.file()))
    }

    /// Throw away what was fetched of any other version.
    fn clear(&self, but: Option<&New>) {
        if let (Way::Bundle(app), None) = (&self.way, but) {
            let _ = std::fs::remove_dir_all(beside(app));
        }
        let end = format!("-{}", self.way.file());
        let stays = but.map(|new| self.download(new));
        for one in std::fs::read_dir(&self.kept).into_iter().flatten().flatten() {
            if one.file_name().to_string_lossy().ends_with(&end) && Some(one.path()) != stays {
                let _ = std::fs::remove_file(one.path());
            }
        }
    }

    /// Fetch it, or the rest of it, and see whether it is the file of the list.
    fn get(&self, new: &New) -> Got {
        match self.fetch(new) {
            Ok(Got::Whole) => match new.is(&self.download(new)) {
                Ok(true) => Got::Whole,
                Ok(false) => Got::Wrong("what came is not the file of the list".into()),
                Err(why) => Got::Cut(short(why)),
            },
            Ok(other) => other,
            Err(why) => Got::Cut(why),
        }
    }

    fn fetch(&self, new: &New) -> Result<Got, String> {
        let to = self.download(new);
        let had = to.metadata().map_or(0, |there| there.len());
        // Not opened when it is all there: it may be the installer, and running.
        if had >= new.size {
            return Ok(Got::Whole);
        }
        let mut file = File::options().create(true).append(true).open(to).map_err(short)?;
        let mut ask = agent(Duration::from_secs(HOUR)).get(format!("{}{}", self.from, self.way.file()));
        if had > 0 {
            ask = ask.header("Range", format!("bytes={had}-"));
        }
        let mut answer = ask.config().http_status_as_error(false).build().call().map_err(short)?;
        let says = |name: &str| answer.headers().get(name).and_then(|v| v.to_str().ok()).map(String::from);
        // The rest, all of it, or something else.
        let rest = match answer.status().as_u16() {
            206 if says("content-range") == Some(format!("bytes {had}-{}/{}", new.size - 1, new.size)) => new.size - had,
            206 | 416 => return Ok(Got::Wrong("the file there is another one".into())),
            // To begin again counts as a try: a server that never goes on would be asked for ever.
            200 if had > 0 => return Ok(Got::Wrong("it cannot be gone on with".into())),
            200 if says("content-length").is_some_and(|n| n != new.size.to_string()) => return Ok(Got::Wrong("the file there has another size".into())),
            200 => new.size,
            other => return Err(format!("the answer was {other}")),
        };
        let came = io::copy(&mut answer.body_mut().with_config().limit(u64::MAX).reader().take(rest), &mut file).map_err(short)?;
        file.sync_all().map_err(short)?;
        Ok(if came == rest { Got::Whole } else { Got::Cut("it broke off".into()) })
    }

    /// Put the new programs in the place of the old. What runs goes on until the new one takes
    /// over: `renewed.rs`. Whether it was done.
    fn change(&self, bin: &Path, new: &New) -> bool {
        // Counted first, so that one that ends this program is counted too.
        self.keep(|kept| kept.count(new));
        let beside = |name: &str| bin.join(format!(".{name}-new"));
        // An app that is only a link is looked after by whoever made the link.
        let names: Vec<&str> = ["erle-app", "erle"].into_iter().filter(|name| bin.join(name).symlink_metadata().is_ok_and(|f| f.is_file())).collect();
        let done = || -> Result<bool, Not> {
            unpack(&self.download(new), &names.iter().map(|name| (*name, beside(name))).collect::<Vec<_>>())?;
            works(&beside("erle"), &new.version, self.patience)?;
            if names.contains(&"erle-app") {
                has_all(&beside("erle-app"))?;
            }
            while !(self.quiet)() {
                if !waits(self.state().look, (self.now)()) {
                    return Ok(false);
                }
                std::thread::sleep(Duration::from_secs(1));
            }
            // The service last: it takes over as soon as it stands there.
            swap(&names.iter().map(|name| (beside(name), bin.join(name))).collect::<Vec<_>>())?;
            Ok(true)
        }();
        names.iter().for_each(|name| drop(std::fs::remove_file(beside(name))));
        match done {
            Ok(true) => {
                (self.log)(format!("  update   {} is put in", new.version));
                return true;
            }
            // It was taken back, and that was no try.
            Ok(false) => self.keep(|kept| kept.take_back(new)),
            Err(Not::Broken(why)) => self.never(new, &why),
            Err(Not::Yet(why)) => self.failed(new, &why),
        }
        false
    }

    /// On a Mac the new app is unpacked and tried while the old one is open, so that nothing is
    /// left to do when it closes but to change places. Elsewhere there is nothing to do yet.
    fn is_beside(&self, new: &New) -> bool {
        let Way::Bundle(app) = &self.way else { return true };
        self.keep(|kept| kept.count(new));
        match unpack_app(&self.download(new), &beside(app)).and_then(|fresh| works(&fresh.join(SERVICE), &new.version, self.patience)) {
            Ok(()) => {
                self.keep(|kept| kept.take_back(new));
                return true;
            }
            Err(Not::Broken(why)) => self.never(new, &why),
            Err(Not::Yet(why)) => self.failed(new, &why),
        }
        let _ = std::fs::remove_dir_all(beside(app));
        false
    }

    /// The app has closed, and this is about to end. Not while a phone is being answered: the next
    /// time will do.
    pub fn closed(&self) {
        let Some(new) = locked(&self.ready).clone().filter(|_| !answering()) else { return };
        match &self.way {
            Way::Folder(_) => {}
            Way::Setup => self.start_setup(&new),
            Way::Bundle(app) => {
                self.keep(|kept| kept.count(&new));
                match change_places(&beside(app).join(APP), app) {
                    Ok(()) => drop(std::fs::remove_dir_all(beside(app))),
                    Err(why) => self.failed(&new, &short(why)),
                }
            }
        }
    }

    /// The installer does the rest.
    fn start_setup(&self, new: &New) {
        let setup = self.download(new);
        if !new.is(&setup).unwrap_or(false) {
            return;
        }
        self.settle();
        if self.tried(new) >= TRIES {
            return;
        }
        let now = (self.now)();
        self.keep(|kept| {
            kept.count(new);
            kept.since.get_or_insert(now);
        });
        // It says how it went in a file beside it, for the next Erle to read.
        let begun = Command::new(&setup).args(["/S", "/UPDATE"]).current_dir(&self.kept).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        if let Err(why) = begun {
            self.failed(new, &short(why));
        }
    }

    /// What the installer said the last time, if it did not put it in.
    fn settle(&self) {
        let said = self.kept.join("went");
        let Some(new) = self.known() else {
            let _ = std::fs::remove_file(&said);
            return;
        };
        match std::fs::read_to_string(&said).unwrap_or_default().trim() {
            // The writer had opened Erle again, and that was no try.
            "open" => self.keep(|kept| kept.take_back(&new)),
            "broken" => self.never(&new, "it does not work here"),
            "failed" => self.failed(&new, "it could not be put in"),
            _ => {}
        }
        let _ = std::fs::remove_file(&said);
    }
}

/// How the releases are reached. Nothing is said about who asks.
fn agent(patience: Duration) -> ureq::Agent {
    reaching(patience).https_only(!cfg!(debug_assertions)).timeout_connect(Some(Duration::from_secs(20))).timeout_recv_response(Some(Duration::from_secs(60))).user_agent("Erle").build().into()
}

/// Take these programs out of the package, each to where it is wanted.
fn unpack(deb: &Path, wanted: &[(&str, PathBuf)]) -> Result<(), Not> {
    let broken = |why: &str| Not::Broken(why.to_string());
    let inside = part(File::open(deb)?, "data.tar.zst")?.ok_or_else(|| broken("the package cannot be read"))?;
    let inside = ruzstd::decoding::StreamingDecoder::new(inside).map_err(|_| broken("the package cannot be read"))?;
    let mut found = 0;
    for one in tar::Archive::new(inside).entries()? {
        let one = one.map_err(|_| broken("the package cannot be read"))?;
        let path = one.path().map_err(|_| broken("the package cannot be read"))?.into_owned();
        let Some((_, to)) = wanted.iter().find(|(name, _)| path.strip_prefix(".").unwrap_or(&path) == Path::new("usr/bin").join(name)) else { continue };
        if !one.header().entry_type().is_file() || one.size() > MOST {
            return Err(broken("the package has something else for a program"));
        }
        let _ = std::fs::remove_file(to);
        let mut file = File::options().write(true).create_new(true).open(to)?;
        io::copy(&mut one.take(MOST), &mut file)?;
        runs(&file)?;
        // On the disk before it has the name of the old one.
        file.sync_all()?;
        found += 1;
    }
    if found == wanted.len() { Ok(()) } else { Err(broken("the package has not all the programs")) }
}

#[cfg(unix)]
fn runs(file: &File) -> io::Result<()> {
    file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o755))
}

#[cfg(not(unix))]
fn runs(_: &File) -> io::Result<()> {
    Ok(())
}

/// What the app is called in what is fetched for a Mac, and its service in it.
const APP: &str = "Erle.app";
const SERVICE: &str = "Contents/MacOS/erle-service";

/// Where the new app is until it is put in: on the same disk as the old one, and not seen.
fn beside(app: &Path) -> PathBuf {
    app.with_file_name(".Erle-update")
}

/// The app that is in this download, unpacked in a folder of its own.
fn unpack_app(zip: &Path, to: &Path) -> Result<PathBuf, Not> {
    if to.exists() {
        std::fs::remove_dir_all(to)?;
    }
    std::fs::create_dir(to)?;
    unzip(zip, to)?;
    let fresh = to.join(APP);
    if !fresh.join(SERVICE).is_file() {
        return Err(Not::Broken("there is no app in it".into()));
    }
    opens(&fresh)?;
    Ok(fresh)
}

/// With the Mac's own program, which leaves the signature whole.
#[cfg(target_os = "macos")]
fn unzip(zip: &Path, to: &Path) -> Result<(), Not> {
    let done = Command::new("/usr/bin/ditto").args(["-x", "-k"]).args([zip, to]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status()?;
    // The disk may be full.
    if done.success() { Ok(()) } else { Err(Not::Yet("it could not be unpacked".into())) }
}

#[cfg(not(target_os = "macos"))]
fn unzip(zip: &Path, to: &Path) -> Result<(), Not> {
    let unread = |_| Not::Broken("it cannot be unpacked".into());
    zip::ZipArchive::new(File::open(zip)?).map_err(unread)?.extract(to).map_err(unread)
}

/// Whether this Mac would open the new app: its signature is whole, and the Mac is new enough. The
/// trial after this shows only that its service works.
#[cfg(target_os = "macos")]
fn opens(app: &Path) -> Result<(), Not> {
    let says = |program: &str, args: &[&str]| -> Result<Option<String>, Not> {
        let said = Command::new(program).args(args).stdin(Stdio::null()).output()?;
        Ok(said.status.success().then(|| String::from_utf8_lossy(&said.stdout).trim().to_string()))
    };
    let path = |part: &str| app.join(part).to_string_lossy().into_owned();
    if says("/usr/bin/codesign", &["--verify", "--deep", "--strict", &path("")])?.is_none() {
        return Err(Not::Broken("its signature is not whole".into()));
    }
    let wants = says("/usr/bin/plutil", &["-extract", "LSMinimumSystemVersion", "raw", "-o", "-", &path("Contents/Info.plist")])?;
    let has = says("/usr/bin/sw_vers", &["-productVersion"])?;
    match wants.zip(has) {
        Some((wants, has)) if parts(&has) >= parts(&wants) => Ok(()),
        _ => Err(Not::Broken("this Mac is too old for the app".into())),
    }
}

#[cfg(not(target_os = "macos"))]
fn opens(_: &Path) -> Result<(), Not> {
    Ok(())
}

/// The numbers of a version of the system, as `14.0` or `15.8.3`.
#[cfg(target_os = "macos")]
fn parts(version: &str) -> Vec<u32> {
    version.split('.').map(|part| part.parse().unwrap_or(0)).collect()
}

/// In one step, so that there is a whole app at its place at every moment.
#[cfg(unix)]
fn change_places(one: &Path, other: &Path) -> io::Result<()> {
    use rustix::fs::{renameat_with, RenameFlags, CWD};
    Ok(renameat_with(CWD, one, CWD, other, RenameFlags::EXCHANGE)?)
}

#[cfg(not(unix))]
fn change_places(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// One file of an `ar`, which is what a package is: a line of 60 signs before each, and each begins
/// at an even place.
fn part(mut ar: File, name: &str) -> io::Result<Option<io::Take<File>>> {
    use std::io::{Seek, SeekFrom};
    let mut begins = [0; 8];
    ar.read_exact(&mut begins)?;
    let mut head = [0; 60];
    while begins == *b"!<arch>\n" && ar.read_exact(&mut head).is_ok() {
        let text = |from: usize, to: usize| std::str::from_utf8(&head[from..to]).unwrap_or_default().trim_end();
        let Ok(size) = text(48, 58).parse::<u32>().map(u64::from) else { break };
        if text(0, 16).trim_end_matches('/') == name {
            return Ok(Some(ar.take(size)));
        }
        ar.seek(SeekFrom::Current(i64::from(u32::MAX).min(size.next_multiple_of(2) as i64)))?;
    }
    Ok(None)
}

/// Start a program that was just written. Another thread that starts one at that moment still holds
/// the file for as long as that takes.
fn start(command: &mut Command) -> io::Result<std::process::Child> {
    for _ in 0..50 {
        match command.spawn() {
            Err(why) if why.kind() == io::ErrorKind::ExecutableFileBusy => std::thread::sleep(Duration::from_millis(100)),
            started => return started,
        }
    }
    command.spawn()
}

/// Whether the new service answers here, asked from where it was unpacked: `trial`.
fn works(program: &Path, version: &str, patience: Duration) -> Result<(), Not> {
    let mut child = start(Command::new(program).args(["try", version]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())).map_err(|why| {
        // The loader it needs is not here, or it is for another kind of computer (ENOEXEC).
        let never = why.kind() == io::ErrorKind::NotFound || why.raw_os_error() == Some(8);
        if never { Not::Broken("it cannot be started here".into()) } else { Not::Yet(short(why)) }
    })?;
    let late = || Not::Yet("it did not answer in time".into());
    let begun = Instant::now();
    loop {
        match child.try_wait()? {
            Some(status) if status.success() => return Ok(()),
            Some(status) if status.code() == Some(LATE) => return Err(late()),
            Some(_) => return Err(Not::Broken("it does not work here".into())),
            None if begun.elapsed() > patience => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(late());
            }
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

/// Whether this system has all that the new app is built on. The app has nothing to show for a
/// question, so the loader is asked, as `ldd -r` does. No line of the app itself is run.
fn has_all(app: &Path) -> Result<(), Not> {
    let asked = start(Command::new(app).env("LD_TRACE_LOADED_OBJECTS", "1").env("LD_WARN", "1").env("LD_BIND_NOW", "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()))?.wait_with_output()?;
    let said = String::from_utf8_lossy(&asked.stdout) + String::from_utf8_lossy(&asked.stderr);
    let own = app.display().to_string();
    // What the system's own libraries miss of each other is not new.
    if !asked.status.success() || said.lines().any(|line| line.contains("not found") || (line.contains("undefined symbol") && line.contains(&own))) {
        return Err(Not::Broken("this system is too old for the app".into()));
    }
    Ok(())
}

/// Each new file to its place, all of them or none.
fn swap(all: &[(PathBuf, PathBuf)]) -> io::Result<()> {
    let old = |place: &Path| place.with_file_name(format!(".{}-old", place.file_name().unwrap_or_default().to_string_lossy()));
    let one = |new: &Path, place: &Path| {
        let _ = std::fs::remove_file(old(place));
        // The same file under a second name, so that there is one at its place at every moment.
        std::fs::hard_link(place, old(place)).or_else(|_| std::fs::copy(place, old(place)).map(drop))?;
        std::fs::rename(new, place)
    };
    let mut done = Ok(());
    for (at, (new, place)) in all.iter().enumerate() {
        done = one(new, place);
        if done.is_err() {
            for (_, place) in all[..at].iter().rev() {
                std::fs::rename(old(place), place)?;
            }
            break;
        }
    }
    all.iter().for_each(|(_, place)| drop(std::fs::remove_file(old(place))));
    done
}

/// `erle try <version>`: whether this program works on this computer. An Erle that is already here
/// asks it of a new one before it puts it in, so it has to go on being called this. It starts
/// itself with a folder, settings and a port of its own, and asks it to check a line.
pub fn trial(version: &str) -> Result<(), String> {
    if version != self::version() {
        return Err(format!("this is {}", self::version()));
    }
    // Another program may take the port that was free a moment ago. That says nothing about this one.
    answers().or_else(|_| answers()).or_else(|_| answers())
}

fn answers() -> Result<(), String> {
    let own = tempfile::tempdir().map_err(short)?;
    let notes = own.path().join("notes");
    std::fs::create_dir_all(&notes).map_err(short)?;
    let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map_err(short)?.port();
    let key = crate::people::key();
    let mut service = Command::new(std::env::current_exe().map_err(short)?);
    // Nothing of the writer's: not their settings, their notes, their models or what waits.
    for (name, _) in std::env::vars_os().filter(|(name, _)| ["ERLE_", "SAYDESK_"].iter().any(|p| name.to_string_lossy().starts_with(p))) {
        service.env_remove(name);
    }
    for name in ["HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"] {
        service.env(name, own.path());
    }
    // It ends when this does.
    let settings = [("KEY", key.as_str()), ("PORT", &port.to_string()), ("FOLDER", &notes.to_string_lossy()), ("OLLAMA", "http://127.0.0.1:9/"), ("ATTENDED", "1"), ("TRIAL", "1")].map(|(name, value)| (format!("ERLE_{name}"), value.to_string()));
    let mut service = service.envs(settings).current_dir(own.path()).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(short)?;
    let agent: ureq::Agent = reaching(Duration::from_secs(30)).proxy(None).build().into();
    let ask = || -> Result<String, String> {
        agent.post(format!("http://127.0.0.1:{port}/check")).header("X-Erle-Key", &key).send("I definately want to come").map_err(short)?.body_mut().read_to_string().map_err(short)
    };
    let begun = Instant::now();
    let answer = loop {
        match ask() {
            Err(_) if begun.elapsed() < PATIENCE - Duration::from_secs(40) && matches!(service.try_wait(), Ok(None)) => std::thread::sleep(Duration::from_millis(100)),
            answer => break answer,
        }
    };
    let late = answer.is_err() && matches!(service.try_wait(), Ok(None));
    let _ = service.kill();
    let _ = service.wait();
    if late {
        // Nothing is tidied up after this.
        drop(own);
        std::process::exit(LATE);
    }
    if answer?.contains("definitely") { Ok(()) } else { Err("it answered something else".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::STANDARD as BASE64;
    use base64::Engine;
    use ring::rand::SystemRandom;
    use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
    use sha2::{Digest, Sha256};
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader};
    use std::sync::atomic::AtomicU64;

    /// Where releases come from. It has what it is given, and can be made to misbehave.
    #[derive(Default)]
    struct Releases {
        files: Mutex<HashMap<String, Vec<u8>>>,
        /// It hangs up after so many bytes.
        cut: Mutex<Option<usize>>,
        /// It does not know how to send the rest of a file.
        whole: AtomicBool,
        asked: Mutex<Vec<String>>,
    }

    impl Releases {
        fn open() -> (Arc<Releases>, String) {
            let (all, listener) = (Arc::new(Releases::default()), std::net::TcpListener::bind("127.0.0.1:0").unwrap());
            let at = format!("http://{}/", listener.local_addr().unwrap());
            let on = all.clone();
            std::thread::spawn(move || listener.incoming().flatten().for_each(|to| drop(on.answer(to))));
            (all, at)
        }

        fn answer(&self, mut to: std::net::TcpStream) -> io::Result<()> {
            let asked: Vec<String> = BufReader::new(to.try_clone()?).lines().map_while(Result::ok).take_while(|line| !line.is_empty()).collect();
            let name = asked[0].split(['/', ' ']).nth(2).unwrap_or_default().to_string();
            let from = asked.iter().find_map(|line| line.to_lowercase().strip_prefix("range: bytes=")?.strip_suffix('-')?.parse::<usize>().ok()).filter(|_| !self.whole.load(Ordering::SeqCst));
            locked(&self.asked).push(asked.join("\n"));
            let Some(body) = locked(&self.files).get(&name).cloned() else {
                return to.write_all(b"HTTP/1.1 404 No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            };
            let rest = &body[from.unwrap_or(0).min(body.len())..];
            match from {
                Some(from) if from >= body.len() => return to.write_all(b"HTTP/1.1 416 No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
                Some(from) => write!(to, "HTTP/1.1 206 OK\r\nContent-Range: bytes {from}-{}/{}\r\n", body.len() - 1, body.len())?,
                None => write!(to, "HTTP/1.1 200 OK\r\n")?,
            }
            write!(to, "Content-Length: {}\r\nConnection: close\r\n\r\n", rest.len())?;
            let most = locked(&self.cut).filter(|_| !name.starts_with("latest")).unwrap_or(usize::MAX);
            to.write_all(&rest[..rest.len().min(most)])
        }

        /// How often this was asked for.
        fn times(&self, name: &str) -> usize {
            locked(&self.asked).iter().filter(|asked| asked.starts_with(&format!("GET /{name} "))).count()
        }
    }

    fn package(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut inside = tar::Builder::new(Vec::new());
        for (path, body) in files {
            let mut head = tar::Header::new_gnu();
            head.set_size(body.len() as u64);
            head.set_mode(0o755);
            inside.append_data(&mut head, path, *body).unwrap();
        }
        let inside = ruzstd::encoding::compress_to_vec(&inside.into_inner().unwrap()[..], ruzstd::encoding::CompressionLevel::Fastest);
        let mut deb = b"!<arch>\n".to_vec();
        for (name, body) in [("debian-binary", &b"2.0\n"[..]), ("control.tar.zst", b"odd"), ("data.tar.zst", &inside)] {
            deb.extend(format!("{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n", 0, 0, 0, 100_644, body.len()).bytes());
            deb.extend(body);
            deb.extend(vec![b'\n'; body.len() % 2]);
        }
        deb
    }

    /// A program that says it works, or that does what is said here.
    fn program(says: &str, trial: &str) -> Vec<u8> {
        format!("#!/bin/sh\n[ \"$1\" = try ] && {{ {trial}; }}\necho {says}\n").into_bytes()
    }

    /// A computer with version 0.1.2 in it, and a place where releases come from.
    struct Computer {
        home: tempfile::TempDir,
        releases: Arc<Releases>,
        key: EcdsaKeyPair,
        now: Arc<AtomicU64>,
        updates: Updates,
    }

    impl Computer {
        fn new(way: impl Fn(PathBuf) -> Way) -> Computer {
            let home = tempfile::tempdir().unwrap();
            let bin = home.path().join(".local/bin");
            std::fs::create_dir_all(&bin).unwrap();
            for name in ["erle", "erle-app"] {
                std::fs::write(bin.join(name), format!("old {name}")).unwrap();
            }
            let kept = home.path().join("update");
            std::fs::create_dir_all(&kept).unwrap();
            let random = SystemRandom::new();
            let key = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &random).unwrap();
            let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, key.as_ref(), &random).unwrap();
            let (releases, from) = Releases::open();
            let now = Arc::new(AtomicU64::new(1_000_000_000));
            let mut updates = Updates::new(way(bin), from, BASE64.encode(key.public_key().as_ref()), kept, Arc::new(|line| println!("{line}")));
            let clock = now.clone();
            (updates.here, updates.now, updates.quiet) = ("0.1.2".into(), Arc::new(move || clock.load(Ordering::SeqCst)), || true);
            Computer { home, releases, key, now, updates }
        }

        fn linux() -> Computer {
            Computer::new(Way::Folder)
        }

        /// A release is made, with this as its file for this system.
        fn release(&self, version: &str, file: &[u8]) {
            let name = self.updates.way.file();
            let sum: String = Sha256::digest(file).iter().map(|b| format!("{b:02x}")).collect();
            let list = serde_json::json!({"version": version, "files": {name: {"size": file.len(), "sha256": sum}}}).to_string();
            let sig = self.key.sign(&SystemRandom::new(), list.as_bytes()).unwrap();
            locked(&self.releases.files).extend([("latest.json".into(), list.into_bytes()), ("latest.sig".into(), sig.as_ref().to_vec()), (name.into(), file.to_vec())]);
        }

        fn good(&self) {
            self.release("0.1.3", &package(&[("./usr/share/doc/erle/usr/bin/erle", b"no"), ("./usr/bin/erle", &program("new", "[ $2 = 0.1.3 ] && exit 0")), ("./usr/bin/erle-app", &program("app", "exit 0"))]));
        }

        /// So many hours go by, and it is looked after once in each.
        fn hours(&self, hours: u64) -> bool {
            (0..hours).any(|_| {
                self.now.fetch_add(HOUR, Ordering::SeqCst);
                self.updates.round()
            })
        }

        fn has(&self, name: &str) -> String {
            std::fs::read_to_string(self.home.path().join(".local/bin").join(name)).unwrap()
        }

        /// The old programs are as they were, and nothing else is beside them.
        fn is_untouched(&self) {
            assert_eq!((self.has("erle").as_str(), self.has("erle-app").as_str()), ("old erle", "old erle-app"));
            assert_eq!(self.files(".local/bin"), ["erle", "erle-app"]);
        }

        fn files(&self, folder: &str) -> Vec<String> {
            let mut names: Vec<_> = std::fs::read_dir(self.home.path().join(folder)).unwrap().map(|one| one.unwrap().file_name().into_string().unwrap()).collect();
            names.sort();
            names
        }

        fn tried(&self, version: &str) -> u32 {
            remembered(&self.updates.kept).tries.get(version).copied().unwrap_or(0)
        }
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_new_one_is_put_in_and_nothing_is_said_about_who_asked() {
        let one = Computer::linux();
        one.good();
        assert!(one.updates.round());
        assert!(one.has("erle").ends_with("echo new\n") && one.has("erle-app").ends_with("echo app\n"));
        assert_eq!(one.files(".local/bin"), ["erle", "erle-app"], "nothing is left beside them");
        for asked in locked(&one.releases.asked).iter() {
            let mut lines: Vec<String> = asked.lines().skip(1).map(str::to_lowercase).filter(|line| !line.starts_with("host: ")).collect();
            lines.sort();
            assert_eq!(lines, ["accept: */*", "user-agent: erle"], "{asked}");
        }
        // The new one finds nothing to do, and throws away what brought it.
        let new = Updates { here: "0.1.3".into(), ..one.updates };
        assert!(!new.round());
        assert_eq!(std::fs::read_dir(&new.kept).unwrap().filter(|f| f.as_ref().unwrap().file_name().to_string_lossy().ends_with(".deb")).count(), 0);
        assert_eq!(remembered(&new.kept).tries, BTreeMap::new());
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn an_app_that_is_not_there_is_not_put_there() {
        let one = Computer::linux();
        std::fs::remove_file(one.home.path().join(".local/bin/erle-app")).unwrap();
        one.good();
        assert!(one.updates.round());
        assert_eq!(one.files(".local/bin"), ["erle"]);
    }

    #[test]
    fn it_looks_once_a_day() {
        let one = Computer::linux();
        one.release("0.1.2", b"what is here already");
        assert!(!one.updates.round());
        assert!(!one.hours(23));
        assert_eq!(one.releases.times("latest.json"), 1);
        one.hours(1);
        assert_eq!(one.releases.times("latest.json"), 2);
        // A clock that was a year ahead, and is right again.
        one.updates.keep(|kept| kept.look += 365 * DAY);
        one.hours(1);
        assert_eq!(one.releases.times("latest.json"), 3);
        assert_eq!(one.releases.times("erle.deb"), 0);
    }

    #[test]
    fn an_older_one_and_one_that_another_key_signed_are_not_fetched() {
        let one = Computer::linux();
        one.release("0.1.1", b"an old release");
        assert!(!one.updates.round());
        one.good();
        let other = Computer::linux();
        other.good();
        let sig = locked(&other.releases.files)["latest.sig"].clone();
        locked(&one.releases.files).insert("latest.sig".into(), sig);
        assert!(!one.hours(5 * 24));
        assert_eq!(one.releases.times("erle.deb"), 0);
        // Nobody is sent to a page that is no longer ours.
        assert!(!one.updates.is_stuck());
        one.is_untouched();
    }

    #[test]
    fn a_file_with_another_sum_or_size_is_thrown_away_and_not_fetched_for_ever() {
        let signed = b"the file that the key has seen";
        let alike = b"a file just as long as that is";
        assert_eq!(signed.len(), alike.len());
        for other in [&alike[..], b"a file that is longer than the one that was signed", b"short"] {
            let one = Computer::linux();
            one.release("0.1.3", signed);
            locked(&one.releases.files).insert("erle.deb".into(), other.to_vec());
            assert!(!one.hours(5 * 24));
            assert_eq!(one.releases.times("erle.deb"), TRIES as usize);
            assert_eq!(one.tried("0.1.3"), TRIES);
            assert!(!one.files("update").iter().any(|name| name.ends_with("erle.deb")));
            assert!(!one.updates.is_stuck(), "nobody is sent to fetch it by hand");
            one.is_untouched();
            // The next one has its own tries.
            one.release("0.1.4", b"not a package");
            one.hours(24);
            assert_eq!(one.tried("0.1.4"), TRIES);
        }
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_download_that_broke_off_goes_on_where_it_was() {
        let one = Computer::linux();
        one.good();
        let all = locked(&one.releases.files)["erle.deb"].len();
        *locked(&one.releases.cut) = Some(all / 3);
        assert!(!one.updates.round());
        one.is_untouched();
        assert!(!one.updates.round(), "not at once");
        assert_eq!(one.releases.times("erle.deb"), 1);
        assert!(one.hours(3));
        assert!(locked(&one.releases.asked).iter().any(|asked| asked.to_lowercase().contains(&format!("range: bytes={}-", all / 3 * 2))));
        assert!(one.has("erle").ends_with("echo new\n"));
    }

    #[test]
    fn a_server_that_cannot_go_on_is_not_asked_for_ever() {
        let one = Computer::linux();
        one.good();
        one.releases.whole.store(true, Ordering::SeqCst);
        *locked(&one.releases.cut) = Some(100);
        assert!(!one.hours(5 * 24));
        assert_eq!(one.releases.times("erle.deb"), 2 * TRIES as usize);
        one.is_untouched();
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn one_that_does_not_work_is_tried_once_and_the_writer_is_told_after_three_days() {
        for (trial, app) in [("exit 1", &b"#!/bin/sh\n"[..]), ("exit 0", b"#!/no/such/loader\n")] {
            let mut one = Computer::linux();
            one.updates.patience = Duration::from_millis(500);
            one.release("0.1.3", &package(&[("usr/bin/erle", &program("new", trial)), ("usr/bin/erle-app", app)]));
            assert!(!one.updates.round());
            one.is_untouched();
            assert!(!one.updates.is_stuck());
            assert!(!one.hours(3 * 24 - 1) && !one.updates.is_stuck());
            assert!(!one.hours(1));
            assert_eq!(one.releases.times("erle.deb"), 1, "{trial}");
            if app.starts_with(b"#!/bin/sh") {
                assert!(one.updates.is_stuck());
            }
            one.is_untouched();
            // The next one works.
            one.updates.patience = PATIENCE;
            one.release("0.1.4", &package(&[("usr/bin/erle", &program("new", "exit 0")), ("usr/bin/erle-app", b"#!/bin/sh\n")]));
            assert!(one.hours(24));
        }
    }

    /// The computer may only be busy: no answer in time is one try, and the next may do.
    #[test]
    #[cfg(target_os = "linux")]
    fn one_that_does_not_answer_in_time_is_tried_three_times() {
        for slow in ["sleep 30", "exit 75"] {
            let mut one = Computer::linux();
            one.updates.patience = Duration::from_millis(500);
            one.release("0.1.3", &package(&[("usr/bin/erle", &program("new", slow)), ("usr/bin/erle-app", b"#!/bin/sh\n")]));
            for tries in 1..=TRIES {
                assert!(!one.hours(1));
                assert_eq!(one.tried("0.1.3"), tries, "{slow}");
                one.is_untouched();
            }
            assert!(!one.hours(48));
            assert_eq!(one.tried("0.1.3"), TRIES);
            assert_eq!(one.releases.times("erle.deb"), 1, "{slow}");
        }
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn what_is_no_package_or_has_not_both_programs_is_not_put_in() {
        for file in [b"not a package".to_vec(), b"!<arch>\ncut".to_vec(), package(&[]), package(&[("usr/bin/erle", &program("new", "exit 0"))])] {
            let one = Computer::linux();
            one.release("0.1.3", &file);
            assert!(!one.updates.round());
            assert_eq!(one.tried("0.1.3"), TRIES);
            one.is_untouched();
        }
    }

    /// `ERLE_DEB` says where it is, and it has to be of this version.
    #[test]
    #[cfg(target_os = "linux")]
    #[ignore = "needs a package that was made"]
    fn the_package_of_a_release_is_one_that_can_be_put_in() {
        let folder = tempfile::tempdir().unwrap();
        let (erle, app) = (folder.path().join("erle"), folder.path().join("app"));
        unpack(Path::new(&std::env::var_os("ERLE_DEB").unwrap()), &[("erle", erle.clone()), ("erle-app", app.clone())]).unwrap();
        works(&erle, version(), PATIENCE).unwrap();
        has_all(&app).unwrap();
    }

    #[test]
    fn both_are_changed_or_neither() {
        let folder = tempfile::tempdir().unwrap();
        let at = |name: &str| folder.path().join(name);
        for name in ["one", "two"] {
            std::fs::write(at(name), "old").unwrap();
            std::fs::write(at(&format!(".{name}-new")), "new").unwrap();
        }
        // Nothing can be put where a folder with something in it is.
        std::fs::create_dir_all(at("full/of")).unwrap();
        assert!(swap(&[(at(".one-new"), at("one")), (at(".two-new"), at("full"))]).is_err());
        assert_eq!(std::fs::read_to_string(at("one")).unwrap(), "old");
        assert!(!at(".one-old").exists());
        std::fs::write(at(".one-new"), "new").unwrap();
        swap(&[(at(".one-new"), at("one")), (at(".two-new"), at("two"))]).unwrap();
        assert_eq!(std::fs::read_to_string(at("one")).unwrap() + &std::fs::read_to_string(at("two")).unwrap(), "newnew");
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 3);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn it_waits_for_the_writer_and_that_is_no_try() {
        let mut one = Computer::linux();
        one.good();
        one.updates.quiet = || false;
        // A day goes by with somebody writing all the time.
        let now = one.now.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(2));
            now.fetch_add(DAY, Ordering::SeqCst);
        });
        assert!(!one.updates.round());
        assert_eq!(one.tried("0.1.3"), 0);
        one.is_untouched();
        one.updates.quiet = || true;
        assert!(one.updates.round());
    }

    #[test]
    fn it_is_not_quiet_while_something_is_asked_or_was_just_written() {
        // Another test may be asking too, but nobody else writes here.
        let asked = Asked::now("/docs");
        assert!(answering() && !quiet());
        drop(asked);
        assert!(locked(&TOUCHED).is_none(), "the app asks for the list by itself");
        drop(Asked::now("/check"));
        assert!(!quiet());
        *locked(&TOUCHED) = Instant::now().checked_sub(STILL);
        assert!(answering() || quiet());
        *locked(&TOUCHED) = None;
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn only_the_programs_in_the_writers_own_folder_are_changed() {
        let home = tempfile::tempdir().unwrap();
        let at = home.path().canonicalize().unwrap();
        for folder in [".local/bin", "code/target/debug"] {
            std::fs::create_dir_all(at.join(folder)).unwrap();
            std::fs::write(at.join(folder).join("erle"), "").unwrap();
        }
        assert_eq!(Way::folder(&at.join(".local/bin/erle"), &at), Some(Way::Folder(at.join(".local/bin"))));
        assert_eq!(Way::folder(&at.join("code/target/debug/erle"), &at), None);
        assert_eq!(Way::folder(Path::new("/usr/bin/erle"), &at), None);
        // Not when that folder is the system's by another name, either.
        std::fs::remove_dir_all(at.join(".local/bin")).unwrap();
        std::os::unix::fs::symlink("/usr/bin", at.join(".local/bin")).unwrap();
        assert_eq!(Way::folder(&at.join(".local/bin/erle"), &at), None);
        assert_eq!(Way::folder(Path::new("/usr/bin/erle"), &at), None);
        // On Windows, only what the installer put there.
        let bin = at.join("Programs/Erle/bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("erle-service.exe"), "").unwrap();
        assert_eq!(Way::setup(&bin.join("erle-service.exe"), &at), Some(Way::Setup));
        assert_eq!(Way::setup(&at.join("code/target/debug/erle"), &at), None);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn off_is_off() {
        for said in ["off", "Off", "0", "no"] {
            let setting = |name: &str| Some(if name == "UPDATES" { said.into() } else { "x".to_string() });
            assert!(Updates::of_this_computer(Path::new("/x"), false, setting, Arc::new(|_| ())).is_none());
        }
    }

    /// The installer, as this service sees it: a program that is run when the app has closed.
    #[test]
    #[cfg(target_os = "linux")]
    fn the_installer_is_run_when_the_app_closes_and_what_it_says_is_heard() {
        let one = Computer::new(|_| Way::Setup);
        let runs = |one: &Computer| {
            use std::os::unix::fs::PermissionsExt;
            assert!(!one.updates.round());
            let setup = one.updates.kept.join("0.1.3-Erle-setup.exe");
            std::fs::set_permissions(setup, PermissionsExt::from_mode(0o755)).unwrap();
        };
        let ran = || std::fs::read_to_string(one.updates.kept.join("ran")).unwrap_or_default();
        let until = |times: usize| (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            ran().lines().count() == times
        });
        one.updates.closed();
        one.release("0.1.3", b"#!/bin/sh\necho \"$@\" >> ran\n");
        runs(&one);
        assert_eq!(ran(), "", "not while the app is open");
        one.updates.closed();
        assert!(until(1));
        assert_eq!(ran(), "/S /UPDATE\n");
        assert_eq!(one.tried("0.1.3"), 1);
        // Erle was opened again before it was done. That was no try, and the next time it goes on.
        std::fs::write(one.updates.kept.join("went"), "open\r\n").unwrap();
        one.updates.settle();
        assert_eq!(one.tried("0.1.3"), 0);
        assert!(!one.updates.kept.join("went").exists());
        one.updates.closed();
        assert!(until(2));
        // It says nothing and nothing is new. That is tried three times.
        one.updates.closed();
        one.updates.closed();
        one.updates.closed();
        assert!(until(4));
        assert_eq!(one.tried("0.1.3"), TRIES);
        assert!(!one.hours(3 * 24) && one.updates.is_stuck());
        // One that does not work here is tried once.
        let one = Computer::new(|_| Way::Setup);
        one.release("0.1.3", b"#!/bin/sh\n");
        runs(&one);
        std::fs::write(one.updates.kept.join("went"), "broken").unwrap();
        one.updates.closed();
        assert_eq!(one.tried("0.1.3"), TRIES);
    }

    /// An app for a Mac, as it is fetched.
    #[cfg(target_os = "linux")]
    fn app(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        for (name, body) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default().unix_permissions(0o755)).unwrap();
            zip.write_all(body).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[cfg(target_os = "linux")]
    fn mac() -> Computer {
        let one = Computer::new(|bin| Way::Bundle(bin.with_file_name("Erle.app")));
        let old = one.home.path().join(".local/Erle.app").join(SERVICE);
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        std::fs::write(old, "old").unwrap();
        one
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn on_a_mac_the_new_app_is_ready_beside_the_old_and_they_change_places_when_it_closes() {
        let one = mac();
        let has = || std::fs::read_to_string(one.home.path().join(".local/Erle.app").join(SERVICE)).unwrap();
        one.updates.closed();
        one.release("0.1.3", &app(&[("Erle.app/Contents/MacOS/erle-service", program("new", "exit 0"))]));
        assert!(!one.updates.round() && !one.updates.round());
        assert_eq!((has().as_str(), one.tried("0.1.3")), ("old", 0));
        assert_eq!(one.files(".local"), [".Erle-update", "Erle.app", "bin"]);
        one.updates.closed();
        assert!(has().ends_with("echo new\n"));
        assert_eq!(one.files(".local"), ["Erle.app", "bin"], "nothing is left beside it");
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn on_a_mac_one_that_does_not_work_or_cannot_be_put_in_leaves_the_old_one() {
        let bad = [app(&[("Erle.app/Contents/MacOS/erle-service", program("new", "exit 1"))]), app(&[("Other.app/a", vec![1])]), b"not a zip".to_vec()];
        for file in bad {
            let one = mac();
            one.release("0.1.3", &file);
            assert!(!one.updates.round());
            assert_eq!(one.tried("0.1.3"), TRIES);
            one.updates.closed();
            assert_eq!(one.files(".local"), ["Erle.app", "bin"]);
            assert_eq!(std::fs::read(one.home.path().join(".local/Erle.app").join(SERVICE)).unwrap(), b"old");
            assert!(!one.hours(3 * 24) && one.updates.is_stuck());
        }
        // Where nothing can be written beside it, the writer is asked to get it.
        let mut one = mac();
        one.updates.way = Way::Bundle(one.home.path().join("not there/Erle.app"));
        one.release("0.1.3", &app(&[("Erle.app/Contents/MacOS/erle-service", program("new", "exit 0"))]));
        assert!(!one.hours(3 * 24 + 4) && one.updates.is_stuck());
        assert_eq!(one.tried("0.1.3"), TRIES);
    }

    #[test]
    fn only_an_app_where_apps_are_kept_changes_itself() {
        let way = |app: &str| Way::bundle(&Path::new(app).join(SERVICE), Path::new("/Users/kari"));
        for app in ["/Applications/Erle.app", "/Users/kari/Applications/Erle.app", "/private/var/folders/x/T/AppTranslocation/7/d/Erle.app"] {
            assert_eq!(way(app), Some(Way::Bundle(app.into())), "{app}");
        }
        for not in ["/Users/kari/code/erle/target/Erle.app", "/Applications/Erle", "/Volumes/Erle/Erle.app"] {
            assert_eq!(way(not), None, "{not}");
        }
    }
}
