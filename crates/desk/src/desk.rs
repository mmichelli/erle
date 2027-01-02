//! The desk: one line asked, one line back. `spec/desk-lines.txt` has every line with its answer,
//! and `spec/Window.tla` says what is promised of how it keeps and sends.
//!
//! The checking and the settings are answered where the line is read, at once. So is what was
//! typed: it is written down here and answered for, and sent afterwards. Everything else that
//! is about the notes waits its turn with one worker, in the order it was asked, so that a note is
//! not read before what waits for it is sent. The AI editor and finding are slow and change
//! nothing, and each has a thread to itself. No word of a note is written anywhere but in what
//! waits, and nothing at all where errors go.

use crate::kept::{self, Places, Sheet, Sheets, Voice, Voices};
use crate::service::{self, Said, Service};
use erle_core::merge::merge;
use erle_core::words;
use erle_phone::Phone;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// What a question was called, to go on every line that answers it.
type Id = Option<Value>;

const JSON: &str = "application/json";

/// How long the service has for the notes. What was typed waits here meanwhile, and is on the disk.
const PATIENCE: u64 = 10;

/// A little longer than the service waits for a model that reads.
const EDITOR: u64 = 260;

/// How often what waits is tried again while the service is away.
const AGAIN: Duration = Duration::from_secs(2);

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The microphone, open.
struct Listening {
    recorder: Child,
    /// What it records into.
    part: PathBuf,
    name: String,
    near: String,
    /// Which part of the note the caret was in when speaking began, once the service has said.
    place: Arc<Mutex<Option<u32>>>,
    over: Arc<AtomicBool>,
    /// Who closes the microphone if the desk is killed: see `minder`.
    minder: Option<Child>,
}

enum Job {
    Notes(Id, bool),
    Read(Id, String, bool),
    New(Id, String, Option<String>),
    Back(Id, String),
    /// Find the part of the note that reads so, before more is typed in it.
    Place(Arc<Mutex<Option<u32>>>, String, String),
    Stop(Id, Listening),
    /// Something was handed over: send it.
    Go,
    End,
}

/// What came of a recording that was sent.
enum Came {
    /// Its words are in the note, or it was silence.
    Down,
    Refused(Value),
}

/// How a try to send went.
#[derive(PartialEq)]
enum Went {
    Done,
    /// No answer: the service is away, or too slow.
    Away,
    /// It answered, and will not take it now.
    Stays,
}

struct At {
    places: Places,
    out: Mutex<Box<dyn Write + Send>>,
    sheets: Mutex<Sheets>,
    voices: Mutex<Voices>,
    /// How the folder stood when the list was last told.
    state: Mutex<Option<String>>,
    listening: Mutex<Option<Listening>>,
    came: Mutex<HashMap<String, Came>>,
    names: AtomicU64,
}

pub struct Desk {
    /// The checking. It takes a moment to open the dictionary, and nothing else waits for that.
    phone: Arc<OnceLock<Mutex<Phone>>>,
    at: Arc<At>,
    work: mpsc::Sender<Job>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Desk {
    /// The desk, with what waited when it last ended, which it begins to send.
    pub fn start(places: Places, out: Box<dyn Write + Send>) -> Desk {
        let (sheets, voices) = (Sheets::open(&places.kept), Voices::open(&places.kept));
        let at = Arc::new(At {
            places,
            out: Mutex::new(out),
            sheets: Mutex::new(sheets),
            voices: Mutex::new(voices),
            state: Mutex::default(),
            listening: Mutex::default(),
            came: Mutex::default(),
            names: AtomicU64::new(0),
        });
        let (work, jobs) = mpsc::channel();
        let (worker, phone) = (at.clone(), Arc::new(OnceLock::new()));
        let opens = phone.clone();
        std::thread::spawn(move || {
            opens.get_or_init(Mutex::default);
        });
        Desk { phone, at, work, worker: Some(std::thread::spawn(move || worker.works(&jobs))) }
    }

    fn queue(&self, job: Job) {
        let _ = self.work.send(job);
    }

    /// One line from the window.
    pub fn line(&mut self, line: &str) {
        let asked: Value = serde_json::from_str(line).unwrap_or_default();
        let id = asked.get("id").cloned();
        let text = |key: &str| asked.get(key).and_then(Value::as_str);
        if let Some(how) = asked.get("notes") {
            self.queue(Job::Notes(id, how["all"] == true));
        } else if let Some(words) = text("find") {
            let (at, words) = (self.at.clone(), words.to_string());
            std::thread::spawn(move || at.tell(&id, at.find(&words)));
        } else if let Some(name) = text("read") {
            self.queue(Job::Read(id, name.into(), false));
        } else if let Some(name) = text("new") {
            self.queue(Job::New(id, name.into(), text("template").map(String::from)));
        } else if let Some(name) = text("write") {
            if let Some(answer) = self.write(&id, name, &asked) {
                self.at.tell(&id, answer);
            }
        } else if let Some(what) = text("hear") {
            if let Some(answer) = self.hear(&id, what, &asked) {
                self.at.tell(&id, answer);
            }
        } else if asked.get("ask").is_some() {
            let at = self.at.clone();
            std::thread::spawn(move || at.tell(&id, at.ask(&asked)));
        } else if let Some(name) = text("back") {
            self.queue(Job::Back(id, name.into()));
        } else if let Some(how) = asked.get("words") {
            self.at.tell(&id, listed("words", &kept::List::words(&self.at.places), how));
        } else if let Some(how) = asked.get("left") {
            self.at.tell(&id, listed("left", &kept::List::left(&self.at.places), how));
        } else if let Some(name) = text("changed") {
            let taught = &self.at.places.taught;
            let answer = if !is_name(name) {
                own("name")
            } else if kept::changed(taught, name, asked.get("changes").unwrap_or(&Value::Null)) {
                json!({})
            } else {
                own("not kept")
            };
            self.at.tell(&id, answer);
        } else if let Some(name) = text("changes") {
            self.at.tell(&id, if is_name(name) { json!({"changes": kept::changes(&self.at.places.taught, name)}) } else { own("name") });
        } else if let Some(name) = text("keep").and_then(|key| key.strip_prefix(LANGUAGE_OF)) {
            // Under a note's name, so it is beside the changes in the note and not among the settings.
            let kept = is_name(name) && kept::keep_language(&self.at.places.taught, name, asked.get("value").unwrap_or(&Value::Null));
            self.at.tell(&id, if kept { json!({}) } else { own("not kept") });
        } else if let Some(name) = text("kept").and_then(|key| key.strip_prefix(LANGUAGE_OF)) {
            self.at.tell(&id, json!({"value": kept::language(&self.at.places.taught, name)}));
        } else if let Some(key) = text("keep") {
            let kept = kept::keep(&self.at.places.settings, key, asked.get("value").unwrap_or(&Value::Null));
            self.at.tell(&id, if kept { json!({}) } else { own("not kept") });
        } else if let Some(key) = text("kept") {
            self.at.tell(&id, json!({"value": kept::kept(&self.at.places.settings, key)}));
        } else {
            // The checking, as the phone has it.
            let answer = lock(self.phone.get_or_init(Mutex::default)).told(&asked);
            self.at.tell(&id, answer);
        }
    }

    /// The window handed over what was typed: the note read `was` there and reads `now`. That
    /// change is done to the note as the desk has it, written down, and answered for with how
    /// the note reads at the desk. Then it is sent. Nothing is answered here for what was handed
    /// over before: that is read from the service.
    fn write(&self, id: &Id, name: &str, asked: &Value) -> Option<Value> {
        let text = |key: &str| asked.get(key).and_then(Value::as_str);
        let (Some(was), Some(now)) = (text("was"), text("now")) else { return Some(own("was and now")) };
        let once = match asked.get("once") {
            None => None,
            Some(once) => match once.as_str().filter(|once| (8..=64).contains(&once.len()) && once.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) {
                Some(once) => Some(once),
                None => return Some(own("once")),
            },
        };
        let mut sheets = lock(&self.at.sheets);
        if once.is_some_and(|once| sheets.took(once)) {
            drop(sheets);
            self.queue(Job::Read(id.clone(), name.into(), true));
            return None;
        }
        let mut sheet = sheets.get(name).cloned().unwrap_or_else(|| Sheet::seen(was));
        sheet.now = if sheet.now == was { now.to_string() } else { merge(was, now, &sheet.now) };
        let answer = json!({"text": sheet.now, "stamp": sheet.stamp});
        if sheets.keep(name, sheet).is_err() {
            return Some(own("not kept"));
        }
        if let Some(once) = once {
            sheets.take(once);
        }
        drop(sheets);
        self.queue(Job::Go);
        Some(answer)
    }

    fn hear(&self, id: &Id, what: &str, asked: &Value) -> Option<Value> {
        let mut listening = lock(&self.at.listening);
        if what != "start" {
            return match listening.take() {
                Some(open) if what == "stop" => {
                    self.queue(Job::Stop(id.clone(), open));
                    None
                }
                Some(open) => {
                    *listening = Some(open);
                    Some(json!({}))
                }
                None => Some(own("not listening")),
            };
        }
        if listening.is_some() {
            return Some(own("listening"));
        }
        let text = |key: &str| asked.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
        let (name, near) = (text("name"), text("near"));
        let Ok(part) = lock(&self.at.voices).part() else { return Some(own("not kept")) };
        let Some((program, args)) = service::recorder(service::have, &part) else {
            let _ = std::fs::remove_file(&part);
            return Some(own("no microphone"));
        };
        let Ok(recorder) = Command::new(program).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
            let _ = std::fs::remove_file(&part);
            return Some(own("microphone"));
        };
        let (place, over) = (Arc::new(Mutex::new(None)), Arc::new(AtomicBool::new(false)));
        if !near.trim().is_empty() {
            self.queue(Job::Place(place.clone(), name.clone(), near.clone()));
        }
        // How loud it is, ten times a second, for as long as it listens.
        let (at, id, file, done) = (self.at.clone(), id.clone(), part.clone(), over.clone());
        at.tell(&id, json!({"level": 0.0}));
        std::thread::spawn(move || {
            let mut read = 44;
            loop {
                std::thread::sleep(Duration::from_millis(100));
                if done.load(Ordering::SeqCst) {
                    break;
                }
                at.tell(&id, json!({"level": loudness(&file, &mut read)}));
            }
        });
        let minder = minder(recorder.id());
        *listening = Some(Listening { recorder, part, name, near, place, over, minder });
        None
    }

    /// The window is gone. What was being said is kept, what can be sent is, and the rest waits
    /// on the disk for the next time.
    pub fn end(mut self) {
        if let Some(open) = lock(&self.at.listening).take() {
            self.queue(Job::Stop(None, open));
        }
        self.queue(Job::End);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// How loud the newest of a recording is, from 0 to 1: a WAV of 16 bits, read from where it was
/// read to last.
fn loudness(wav: &Path, read: &mut u64) -> f64 {
    let mut new = Vec::new();
    let got = std::fs::File::open(wav).and_then(|mut file| {
        file.seek(SeekFrom::Start(*read))?;
        file.take(1 << 20).read_to_end(&mut new)
    });
    if got.is_err() {
        return 0.0;
    }
    let (pairs, _) = new.as_chunks::<2>();
    *read += pairs.len() as u64 * 2;
    let peak = pairs.iter().map(|pair| i16::from_le_bytes(*pair).unsigned_abs()).max().unwrap_or(0);
    (f64::from(peak) / 32768.0 * 100.0).round() / 100.0
}

/// Close the microphone: asked to stop, so that it finishes the file, and killed only if it will not.
fn close(recorder: &mut Child) {
    let ended = |recorder: &mut Child| recorder.try_wait().is_ok_and(|ended| ended.is_some());
    if !ended(recorder) {
        let asked = cfg!(unix) && Command::new("kill").args(["-INT", &recorder.id().to_string()]).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        let until = Instant::now() + Duration::from_secs(3);
        while asked && !ended(recorder) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        if !ended(recorder) {
            let _ = recorder.kill();
        }
    }
    let _ = recorder.wait();
}

/// Somebody to close the microphone if the desk is killed, for a desk that is killed closes
/// nothing: the desk's own program in another part, waiting at a pipe. The desk says `done` into
/// it when it has closed the microphone itself. A pipe that ends without that word is a desk that
/// is gone.
fn minder(recorder: u32) -> Option<Child> {
    let program = std::env::current_exe().ok()?;
    Command::new(program).args([MIND, &recorder.to_string()]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()
}

/// The word that makes the desk's program a minder, followed by which program it minds.
pub const MIND: &str = "--mind";

/// The microphone is closed: the minder has nothing to do.
fn dismiss(minder: Option<Child>) {
    let Some(mut minder) = minder else { return };
    if let Some(mut pipe) = minder.stdin.take() {
        let _ = pipe.write_all(b"done\n");
    }
    let _ = minder.wait();
}

/// What the minder does: it waits until the desk has said `done` or is gone, and if it is gone,
/// the recorder is asked to end, and made to if it will not.
pub fn mind(recorder: &str, mut desk: impl Read) {
    let mut said = String::new();
    let _ = desk.read_to_string(&mut said);
    if said.trim() == "done" || recorder.parse::<u32>().is_err() {
        return;
    }
    let tell = |how: &[&str]| Command::new(how[0]).args(&how[1..]).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    if !cfg!(unix) {
        tell(&["taskkill", "/PID", recorder, "/F"]);
        return;
    }
    // Asked as the desk asks, then told (a program started in the background of a script never
    // hears the first), then made to. What it was recording is nobody's now.
    for (how, within) in [("-INT", 500), ("-TERM", 1000), ("-KILL", 0)] {
        tell(&["kill", how, recorder]);
        let until = Instant::now() + Duration::from_millis(within);
        while tell(&["kill", "-0", recorder]) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        if !tell(&["kill", "-0", recorder]) {
            return;
        }
    }
}

/// A place counted in UTF-16 units, as the page counts, in characters, as the service counts. One
/// in the middle of a letter is before it.
fn in_chars(text: &str, units: u64) -> u64 {
    let mut seen = 0;
    text.chars().take_while(|letter| {
        seen += letter.len_utf16() as u64;
        seen <= units
    }).count() as u64
}

/// And the other way. A place after the end is the end.
fn in_units(text: &str, chars: u64) -> u64 {
    text.chars().take(usize::try_from(chars).unwrap_or(usize::MAX)).map(|letter| letter.len_utf16() as u64).sum()
}

/// A list of things with places in them (`start`, `end`, `to`), each place counted over.
fn counted(list: &Value, over: impl Fn(u64) -> u64) -> Value {
    let Some(all) = list.as_array() else { return list.clone() };
    all.iter()
        .map(|one| {
            let mut one = one.clone();
            for key in ["start", "end", "to"] {
                if let Some(place) = one.get(key).and_then(Value::as_u64) {
                    one[key] = json!(over(place));
                }
            }
            one
        })
        .collect()
}

/// One of the writer's lists, asked for, or with one entry more or less.
fn listed(key: &str, list: &kept::List, how: &Value) -> Value {
    let all = match (how["add"].as_str(), how["drop"].as_str()) {
        (Some(entry), _) => list.add(entry),
        (None, Some(entry)) => list.drop(entry),
        (None, None) => Some(list.all()),
    };
    all.map_or_else(|| own("not kept"), |all| json!({ key: all }))
}

/// Whether a note could be called so: what the service would not take as a name is refused
/// here, where the service is not asked.
fn is_name(name: &str) -> bool {
    !name.is_empty() && !name.contains('\\') && !name.chars().any(char::is_control) && name.split('/').all(|part| !part.is_empty() && !part.starts_with('.') && part.trim() == part)
}

/// The setting that is one note's: which language it is in.
const LANGUAGE_OF: &str = "text-language:";

/// What the desk itself refuses, as the service says what it refuses.
fn own(code: &str) -> Value {
    json!({"error": code, "say": words::say(code)})
}

/// What the service refused: its code, and the sentence for it.
fn refused(status: u16, body: &Value) -> Value {
    json!({"error": body["error"].as_str().map_or_else(|| status.to_string(), String::from), "say": service::trouble(status, body)})
}

fn away() -> Value {
    json!({"away": true})
}

impl At {
    /// One line back. Whoever reads it may be gone.
    fn tell(&self, id: &Id, mut answer: Value) {
        if let (Some(id), Some(answer)) = (id, answer.as_object_mut()) {
            answer.insert("id".into(), id.clone());
        }
        let mut out = lock(&self.out);
        let _ = writeln!(out, "{answer}").and_then(|()| out.flush());
    }

    /// The service, from its own settings file, read each time so that a change is seen.
    fn service(&self) -> Option<Service> {
        service::service(&std::fs::read_to_string(self.places.settings.join("env")).ok()?)
    }

    fn asks(&self, service: &Service, path: &str, body: &Value) -> Option<(u16, Value)> {
        service.reach(path, JSON, body.to_string().as_bytes(), PATIENCE)
    }

    fn works(&self, jobs: &mpsc::Receiver<Job>) {
        self.sends();
        let mut pause = AGAIN;
        loop {
            match jobs.recv_timeout(pause) {
                Ok(Job::End) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Ok(job) => {
                    self.does(job);
                    pause = AGAIN;
                }
                // Nobody asks. What waits is tried again, and less often the longer it has waited:
                // a recording is sent whole each time.
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if self.waits() {
                        self.sends();
                    }
                    pause = if self.waits() { (pause * 2).min(AGAIN * 15) } else { AGAIN };
                }
            }
        }
    }

    fn waits(&self) -> bool {
        !lock(&self.sheets).waiting().is_empty() || !lock(&self.voices).none()
    }

    fn does(&self, job: Job) {
        match job {
            Job::Go => drop(self.sends()),
            Job::Notes(id, all) => self.tell(&id, self.notes(all)),
            Job::Read(id, name, already) => self.tell(&id, self.read(&name, already)),
            Job::New(id, name, template) => self.tell(&id, self.made(&name, template.as_deref())),
            Job::Back(id, name) => self.tell(&id, self.back(&name)),
            Job::Place(place, name, near) => {
                if let Some(service) = self.sends() {
                    let found = self.place(&service, &name, &near);
                    *lock(&place) = found;
                }
            }
            Job::Stop(id, open) => self.tell(&id, self.stop(open)),
            Job::End => {}
        }
    }

    // ── what waits, to the service ───────────────────────────────────────

    /// Everything that waits is tried: what was typed first, then what was said, the oldest
    /// first. The service, if it answered all the way.
    fn sends(&self) -> Option<Service> {
        let service = self.service().filter(Service::up)?;
        let waiting = lock(&self.sheets).waiting();
        for name in waiting {
            if self.send(&service, &name) == Went::Away {
                return None;
            }
        }
        loop {
            // The lock is let go of before it is sent: that takes a while.
            let oldest = lock(&self.voices).first();
            let Some(voice) = oldest else { break };
            match self.say(&service, &voice) {
                Went::Done => {}
                Went::Away => return None,
                Went::Stays => break,
            }
        }
        Some(service)
    }

    /// One note, until the service has all of it. What goes, and under which name, is on the
    /// disk before it goes, so that sent again it is the same again.
    fn send(&self, service: &Service, name: &str) -> Went {
        loop {
            let (was, text, id) = {
                let mut sheets = lock(&self.sheets);
                let Some(mut sheet) = sheets.get(name).filter(|sheet| sheet.waits()).cloned() else { return Went::Done };
                if sheet.sent.is_none() {
                    sheet.sent = Some(sheet.now.clone());
                    sheet.id = Some(kept::name("desk", self.names.fetch_add(1, Ordering::SeqCst)));
                    if sheets.keep(name, sheet.clone()).is_err() {
                        return Went::Stays;
                    }
                }
                (sheet.base, sheet.sent.unwrap_or_default(), sheet.id.unwrap_or_default())
            };
            let body = json!({"name": name, "was": was, "now": text, "together": true});
            let told = match self.asks(service, &format!("/doc/write?once={id}"), &body) {
                None => return Went::Away,
                // Done before, and the answer was lost: how the note reads is not told again.
                Some((200, answer)) => answer["note"].as_str().map(String::from),
                // It can never be written: a name that is none. Kept, it would wait for ever.
                Some((400 | 413, _)) => {
                    lock(&self.sheets).forget(name);
                    return Went::Done;
                }
                Some(_) => return Went::Stays,
            };
            let mut sheets = lock(&self.sheets);
            let Some(mut sheet) = sheets.get(name).cloned() else { return Went::Done };
            match told.filter(|_| sheet.now == text) {
                Some(told) => (sheet.base, sheet.now) = (told.clone(), told),
                // More was typed meanwhile: that is what is sent next, as a change to this.
                None => sheet.base = text,
            }
            (sheet.sent, sheet.id) = (None, None);
            let waits = sheet.waits();
            let kept = sheets.keep(name, sheet);
            drop(sheets);
            if !waits {
                // How it reads now, and when it changed: the answer does not say when.
                self.fetch(service, name);
                return Went::Done;
            }
            if kept.is_err() {
                return Went::Stays;
            }
        }
    }

    /// How the note reads at the service, taken up by the desk unless something waits. The note
    /// as the desk has it then, or what the service said instead, or nothing if it said nothing.
    fn fetch(&self, service: &Service, name: &str) -> Option<Result<Sheet, Value>> {
        let (status, answer) = self.asks(service, "/doc", &json!({"name": name, "brief": true}))?;
        let mut sheets = lock(&self.sheets);
        let waiting = sheets.get(name).filter(|sheet| sheet.waits()).cloned();
        if let Some(waiting) = waiting {
            return Some(Ok(waiting));
        }
        let Some(note) = answer["note"].as_str().filter(|_| status == 200) else {
            sheets.forget(name);
            if status == 404 {
                kept::forget(&self.places.taught, name);
            }
            return Some(Err(refused(status, &answer)));
        };
        let mut sheet = Sheet::seen(note);
        sheet.stamp = answer["stamp"].as_u64();
        let _ = sheets.keep(name, sheet.clone());
        Some(Ok(sheet))
    }

    /// Which part of the note reads so: the paragraph the caret is in. The first, if several do.
    fn place(&self, service: &Service, name: &str, near: &str) -> Option<u32> {
        let near = near.trim();
        if near.is_empty() {
            return None;
        }
        let (status, doc) = self.asks(service, "/doc", &json!({"name": name}))?;
        let title = near.trim_start_matches('#').trim_start();
        doc["blocks"].as_array().filter(|_| status == 200)?.iter().find_map(|part| {
            let text = part["text"].as_str()?.trim();
            let is = text == near || (part["level"].as_u64()? > 0 && text == title);
            is.then(|| u32::try_from(part["id"].as_u64()?).ok()).flatten()
        })
    }

    /// One recording, to the service. It is the desk's until the service has it, or says that it
    /// was nothing.
    fn say(&self, service: &Service, voice: &Voice) -> Went {
        let Ok(wav) = std::fs::read(&voice.file) else {
            lock(&self.voices).over(&voice.once);
            return Went::Done;
        };
        let after = voice.after.or_else(|| self.place(service, &voice.name, &voice.near));
        let said = Said { name: voice.name.clone(), after, once: voice.once.clone(), wav: wav.into() };
        let mut made = false;
        let came = loop {
            // Without asking the service to hold it: the desk keeps it until its words are in the note.
            match service.said(&said, false) {
                None => return Went::Away,
                Some((200, _)) => break Came::Down,
                // The note is gone, or called something else. What was said is not lost with it.
                Some((404, _)) if !made => {
                    made = true;
                    if self.asks(service, "/doc/new", &json!({"name": voice.name})).is_none() {
                        return Went::Away;
                    }
                }
                Some((400, answer)) if answer["error"] == "nothing said" => break Came::Down,
                // It can never be taken: kept, it would keep everything said after it waiting.
                Some((status @ (400 | 404 | 413), answer)) => break Came::Refused(refused(status, &answer)),
                // Nothing can hear it now.
                Some(_) => return Went::Stays,
            }
        };
        lock(&self.voices).over(&voice.once);
        if matches!(came, Came::Down) {
            // Its words reach the window from the note, as anything written elsewhere does.
            self.fetch(service, &voice.name);
        }
        let mut all = lock(&self.came);
        if all.len() > 100 {
            all.clear();
        }
        all.insert(voice.once.clone(), came);
        Went::Done
    }

    // ── what the worker answers ──────────────────────────────────────────

    /// The microphone is closed, and what was said is the desk's to keep, and then sent.
    fn stop(&self, mut open: Listening) -> Value {
        open.over.store(true, Ordering::SeqCst);
        close(&mut open.recorder);
        dismiss(open.minder.take());
        // Longer than the head of the file, or there is no sound in it.
        if !std::fs::metadata(&open.part).is_ok_and(|file| file.len() > 44) {
            let _ = std::fs::remove_file(&open.part);
            return own("microphone");
        }
        let once = kept::name("said", self.names.fetch_add(1, Ordering::SeqCst));
        let after = *lock(&open.place);
        if lock(&self.voices).keep(&open.part, &open.name, &open.near, after, &once).is_err() {
            let _ = std::fs::remove_file(&open.part);
            return own("not kept");
        }
        let service = self.sends();
        let came = lock(&self.came).remove(&once);
        match came {
            Some(Came::Down) => self.shown(service.as_ref(), &open.name, false),
            Some(Came::Refused(why)) => why,
            None => json!({"later": true}),
        }
    }

    /// The note as the desk has it. `later` if the service has yet to be told something of it.
    fn shown(&self, service: Option<&Service>, name: &str, named: bool) -> Value {
        let known = lock(&self.sheets).get(name).cloned();
        let sheet = match known {
            Some(sheet) => sheet,
            None => match service.and_then(|service| self.fetch(service, name)) {
                Some(Ok(sheet)) => sheet,
                Some(Err(why)) => return why,
                None => return away(),
            },
        };
        let mut told = json!({"text": sheet.now, "stamp": sheet.stamp});
        if named {
            told["name"] = name.into();
        }
        if sheet.waits() {
            told["later"] = true.into();
        }
        told
    }

    /// One note. What waits for it is sent first. If that cannot be, the note is as the desk
    /// has it, and the answer says that the folder does not have it yet.
    fn read(&self, name: &str, already: bool) -> Value {
        let service = self.sends();
        let waits = lock(&self.sheets).get(name).is_some_and(Sheet::waits);
        let mut told = if waits {
            self.shown(None, name, !already)
        } else {
            match service.as_ref().and_then(|service| self.fetch(service, name)) {
                Some(Ok(_)) => self.shown(None, name, !already),
                Some(Err(why)) => why,
                None => away(),
            }
        };
        if already && told.get("text").is_some() {
            told["already"] = true.into();
        }
        told
    }

    /// A new note, perhaps with the headings of a template.
    fn made(&self, name: &str, template: Option<&str>) -> Value {
        let Some(service) = self.sends() else { return away() };
        let mut body = json!({"name": name});
        if let Some(template) = template {
            body["template"] = template.into();
        }
        match self.asks(&service, "/doc/new", &body) {
            None => away(),
            Some((200, _)) => {
                lock(&self.sheets).forget(name);
                self.shown(Some(&service), name, true)
            }
            Some((409, answer)) if answer["error"] == "taken" => json!({"taken": true}),
            Some((status, answer)) => refused(status, &answer),
        }
    }

    /// The note as it was before what was last written in it. Not while something waits to be
    /// written: then there is nothing to go back from yet.
    fn back(&self, name: &str) -> Value {
        let Some(service) = self.sends() else { return away() };
        if lock(&self.sheets).get(name).is_some_and(Sheet::waits) {
            return away();
        }
        match self.asks(&service, "/doc/change", &json!({"name": name, "change": {"undo": {}}})) {
            None => away(),
            Some((200, _)) => {
                lock(&self.sheets).forget(name);
                self.shown(Some(&service), name, true)
            }
            Some((status, answer)) => refused(status, &answer),
        }
    }

    /// The list. Asked again, only what changed since, if the service still knows how it stood.
    fn notes(&self, all: bool) -> Value {
        let Some(service) = self.service() else { return away() };
        let seen = lock(&self.state).clone().filter(|_| !all);
        let Some((status, answer)) = self.asks(&service, "/docs", &seen.map_or(json!({}), |state| json!({"state": state}))) else { return away() };
        if status != 200 {
            return refused(status, &answer);
        }
        *lock(&self.state) = answer["state"].as_str().map(String::from);
        for gone in answer["gone"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            kept::forget(&self.places.taught, gone);
        }
        if answer["same"] == true {
            return json!({"same": true});
        }
        let changed = |name: &str| json!({"name": name, "changed": answer["changed"][name]});
        match answer["documents"].as_array() {
            Some(names) => json!({"notes": names.iter().filter_map(Value::as_str).map(changed).collect::<Vec<_>>(), "templates": answer["templates"]}),
            None => json!({"notes": answer["changed"].as_object().into_iter().flat_map(|all| all.keys()).map(|name| changed(name)).collect::<Vec<_>>(), "gone": answer["gone"]}),
        }
    }

    fn find(&self, words: &str) -> Value {
        match self.service().and_then(|service| self.asks(&service, "/docs/find", &json!({"words": words}))) {
            None => away(),
            Some((200, answer)) => json!({"found": answer["found"]}),
            Some((status, answer)) => refused(status, &answer),
        }
    }

    /// The AI editor, about the words that are marked. It only offers: nothing here is written.
    fn ask(&self, asked: &Value) -> Value {
        // The page counts places in UTF-16 units, and the service in characters.
        let text = asked["ask"].as_str().unwrap_or_default();
        let marks = counted(asked.get("marks").unwrap_or(&json!([])), |place| in_chars(text, place));
        let body = json!({"text": asked["ask"], "marks": marks, "note": asked.get("note").unwrap_or(&json!(""))});
        match self.service().and_then(|service| service.reach("/ask", JSON, body.to_string().as_bytes(), EDITOR)) {
            None => json!({"none": "away", "say": "Erle isn't running on this computer"}),
            Some((200, answer)) => json!({"suggestions": counted(&answer["suggestions"], |place| in_units(text, place))}),
            Some((status, answer)) => {
                let why = refused(status, &answer);
                json!({"none": why["error"], "say": why["say"]})
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_counted_over_between_the_page_and_the_service() {
        // Five letters of one unit, a space, an emoji of two, a space, a word.
        let text = "blåbæ 🫐 day";
        for (units, chars) in [(0, 0), (3, 3), (6, 6), (8, 7), (9, 8), (12, 11)] {
            assert_eq!((in_chars(text, units), in_units(text, chars)), (chars, units));
        }
        // In the middle of the emoji is before it, and after the end is the end.
        assert_eq!((in_chars(text, 7), in_chars(text, 99), in_units(text, 99)), (6, 11, 12));
        let marks = json!([{"start": 9, "end": 12, "to": null}, {"start": 0, "end": 8, "to": 9}]);
        assert_eq!(counted(&marks, |place| in_chars(text, place)), json!([{"start": 8, "end": 11, "to": null}, {"start": 0, "end": 7, "to": 8}]));
        assert_eq!(counted(&json!(null), |place| place), json!(null));
    }
}
