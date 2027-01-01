//! A world to try the desk in: the real service on a folder of its own, with stand-ins for what
//! is around it, and the desk as the program it is, in a home of its own. Nothing is recorded,
//! no model hears anything, and nobody who is really here has anything to do with it.
#![allow(dead_code)]

use erle_core::pipe::{Cleaner, Keys, Recogniser};
use erle_core::typing::Landed;
use erle_service::{router, App, Decoder, Editor};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

/// What the recogniser hears in any recording.
pub const HEARD: &str = "the list goes out on friday";
pub const KEY: &str = "right";

struct Around {
    hears: AtomicBool,
    log: Mutex<Vec<String>>,
    tmp: PathBuf,
}

impl Decoder for Around {
    fn decode(&self, raw: &[u8]) -> Result<tempfile::NamedTempFile, String> {
        let wav = tempfile::NamedTempFile::new_in(&self.tmp).map_err(|why| why.to_string())?;
        std::fs::write(wav.path(), raw).map_err(|why| why.to_string())?;
        Ok(wav)
    }
}
impl Recogniser for Around {
    fn hear(&self, _: &Path) -> Option<String> {
        self.hears.load(Ordering::SeqCst).then(|| HEARD.to_string())
    }
}
impl Cleaner for Around {
    fn clean(&self, _: &str) -> Option<String> {
        None
    }
}
impl Keys for Around {
    fn put(&self, _: &str) -> Landed {
        Landed::Nowhere
    }
}
impl Editor for Around {
    fn about(&self) -> Result<erle_service::editors::About, String> {
        Ok(erle_service::editors::About { model: "a-model".into(), at: "127.0.0.1:11434".into() })
    }
    fn read(&self, _: &str, _: &str, _: Option<&str>) -> Result<Vec<erle_core::editor::Raw>, String> {
        Ok(vec![erle_core::editor::Raw { sort: "query".into(), was: "thursday".into(), offers: vec!["Friday".into()], why: "Which day?".into() }])
    }
}

pub struct World {
    pub dir: tempfile::TempDir,
    runtime: tokio::runtime::Runtime,
    around: Arc<Around>,
    serving: Option<tokio::task::JoinHandle<()>>,
    /// Where the service listens, when it does.
    pub port: u16,
    pub editor: bool,
    /// Whether the service writes the words in its log, which nobody should turn on.
    pub log_text: bool,
}

impl World {
    /// An empty folder, and the service running on it.
    pub fn new() -> World {
        let dir = tempfile::tempdir().unwrap();
        for part in ["Notes", "tmp", "home/config/erle", "home/data", "bin"] {
            std::fs::create_dir_all(dir.path().join(part)).unwrap();
        }
        // The microphone: a program with the name of the desktop's, which writes a file with
        // sound in it and ends when it is asked to, or by itself if nobody ever asks.
        let recorder = dir.path().join("bin/pw-record");
        std::fs::write(&recorder, "#!/bin/sh\nfor to; do :; done\ntrap 'exit 0' INT TERM\nhead -c 4000 /dev/zero | tr '\\0' '\\7' > \"$to\"\nn=0\nwhile [ $n -lt 600 ]; do sleep 0.05; n=$((n+1)); done\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&recorder, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let around = Arc::new(Around { hears: AtomicBool::new(true), log: Mutex::default(), tmp: dir.path().join("tmp") });
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut world = World { dir, runtime, around, serving: None, port, editor: true, log_text: false };
        world.service(true);
        world.points_at(port);
        world
    }

    pub fn at(&self, path: &str) -> PathBuf {
        self.dir.path().join(path)
    }

    fn app(&self) -> Arc<App> {
        let around = self.around.clone();
        let log = around.clone();
        Arc::new(App {
            key: KEY.into(),
            max_upload: 1_000_000,
            log_text: self.log_text,
            names: self.at("names.txt"),
            apk: self.at("none.apk"),
            here: "127.0.0.1".into(),
            decoder: around.clone(),
            ears: around.clone(),
            cleaner: around.clone(),
            typist: None,
            keys: around.clone(),
            assistant: None,
            editor: self.editor.then(|| around.clone() as Arc<dyn Editor>),
            house: self.at("editor.md"),
            folder: Some(self.at("Notes")),
            held: Some(self.at("held")),
            near: None,
            now: Arc::new(|| "2027-01-01 10:00".to_string()),
            log: Arc::new(move |line| log.log.lock().unwrap().push(line)),
            people: None,
        })
    }

    /// The service answers, or nothing does where it was.
    pub fn service(&mut self, there: bool) {
        if let Some(serving) = self.serving.take() {
            serving.abort();
            let _ = self.runtime.block_on(serving);
        }
        if !there {
            return;
        }
        let (app, port) = (self.app(), self.port);
        let listener = self.runtime.block_on(async {
            for _ in 0..50 {
                if let Ok(listener) = tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
                    return listener;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            panic!("the port is not free again");
        });
        self.serving = Some(self.runtime.spawn(async move { axum::serve(listener, router(app)).await.unwrap() }));
    }

    pub fn ears(&self, there: bool) {
        self.around.hears.store(there, Ordering::SeqCst);
    }

    /// Where the desk is told the service is: the settings file the laptop app reads.
    pub fn points_at(&self, port: u16) {
        std::fs::write(self.at("home/config/erle/env"), format!("# Erle\nERLE_KEY={KEY}\nERLE_PORT={port}\n")).unwrap();
    }

    /// How many of the stand-in for the microphone are running for this world.
    #[cfg(target_os = "linux")]
    pub fn recorders(&self) -> usize {
        let mine = self.at("bin/pw-record");
        let Ok(all) = std::fs::read_dir("/proc") else { return 0 };
        all.flatten().filter(|one| std::fs::read(one.path().join("cmdline")).is_ok_and(|line| line.split(|byte| *byte == 0).any(|part| part == mine.as_os_str().as_encoded_bytes()))).count()
    }

    /// The desk, started.
    pub fn desk(&self) -> Desk {
        let log = std::fs::OpenOptions::new().create(true).append(true).open(self.at("desk.log")).unwrap();
        // Cargo says where the desk is to a test, and not to the example that serves a world.
        let Some(program) = option_env!("CARGO_BIN_EXE_erle-desk") else { panic!("only a test starts the desk") };
        let mut child = Command::new(program)
            .env_clear()
            .env("HOME", self.at("home"))
            .env("XDG_CONFIG_HOME", self.at("home/config"))
            .env("XDG_DATA_HOME", self.at("home/data"))
            .env("TMPDIR", self.at("tmp"))
            .env("PATH", format!("{}:/usr/bin:/bin", self.at("bin").display()))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(log)
            .spawn()
            .unwrap();
        let (tell, lines) = mpsc::channel();
        let said = BufReader::new(child.stdout.take().unwrap());
        std::thread::spawn(move || {
            for line in said.lines().map_while(Result::ok) {
                if tell.send(serde_json::from_str(&line).unwrap_or(Value::String(line))).is_err() {
                    break;
                }
            }
        });
        Desk { stdin: child.stdin.take(), child, lines, next: 0, last: Value::Null, early: Vec::new() }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.at("Notes").join(format!("{name}.md"))
    }

    /// Somebody else writes a note whole, past the desk.
    pub fn write(&self, name: &str, text: &str) {
        let file = self.file(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    pub fn delete(&self, name: &str) {
        std::fs::remove_file(self.file(name)).unwrap();
    }

    pub fn note(&self, name: &str) -> String {
        std::fs::read_to_string(self.file(name)).unwrap_or_default()
    }

    /// Wait until the note reads so. How it reads in the end, if it never does.
    pub fn reads(&self, name: &str, wanted: &str) -> Result<(), String> {
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            if self.note(name) == wanted {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Err(self.note(name))
    }

    /// What the service wrote in its log.
    pub fn log(&self) -> String {
        self.around.log.lock().unwrap().join("\n")
    }

    /// What the desk wrote where errors go, every time it ran.
    pub fn desk_log(&self) -> String {
        std::fs::read_to_string(self.at("desk.log")).unwrap_or_default()
    }

    /// Every file under a folder of this world.
    pub fn files(&self, under: &str) -> Vec<PathBuf> {
        fn all(dir: &Path) -> Vec<PathBuf> {
            std::fs::read_dir(dir).into_iter().flatten().flatten().flat_map(|f| if f.path().is_dir() { all(&f.path()) } else { vec![f.path()] }).collect()
        }
        all(&self.at(under))
    }

    /// What the desk keeps on this device until the service has it: what was typed, what was said.
    pub fn kept(&self) -> Vec<PathBuf> {
        self.files("home/data/erle/desk").into_iter().filter(|file| file.file_name().is_some_and(|name| name != "taken")).collect()
    }

    /// Wait until the desk keeps nothing any more.
    pub fn settles(&self) -> bool {
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            if self.kept().is_empty() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }
}

pub struct Desk {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: mpsc::Receiver<Value>,
    next: u64,
    /// The id of what was last asked and waited for.
    pub last: Value,
    /// Lines that came while another was waited for.
    early: Vec<Value>,
}

impl Desk {
    /// One line to it, as it is.
    pub fn line(&mut self, line: &str) {
        let stdin = self.stdin.as_mut().expect("it is still open");
        writeln!(stdin, "{line}").and_then(|()| stdin.flush()).expect("the desk reads");
    }

    /// One question, given an id if it has none. The id.
    pub fn send(&mut self, mut asked: Value) -> Value {
        if asked.get("id").is_none() {
            self.next += 1;
            asked["id"] = format!("q{}", self.next).into();
        }
        self.line(&asked.to_string());
        asked["id"].clone()
    }

    /// The next line that answers that question, if one comes in time.
    pub fn answer(&mut self, id: &Value, within: Duration) -> Option<Value> {
        let until = Instant::now() + within;
        loop {
            if let Some(at) = self.early.iter().position(|line| line.get("id") == Some(id)) {
                return Some(self.early.remove(at));
            }
            self.early.push(self.lines.recv_timeout(until.checked_duration_since(Instant::now())?).ok()?);
        }
    }

    /// Ask, and wait for the answer. It is given back without the id, unless the question had one.
    pub fn ask(&mut self, asked: Value) -> Value {
        let own = asked.get("id").is_some();
        let id = self.send(asked.clone());
        self.last = id.clone();
        let mut answer = self.answer(&id, Duration::from_secs(20)).unwrap_or_else(|| json!({"no answer to": asked}));
        if !own {
            if let Some(answer) = answer.as_object_mut() {
                answer.remove("id");
            }
        }
        answer
    }

    /// Open the microphone on a note, and wait until somebody has spoken.
    pub fn speak(&mut self, name: &str, near: &str) -> bool {
        let id = self.send(json!({"hear": "start", "name": name, "near": near}));
        self.sound(&id)
    }

    /// Wait until the microphone that was opened by that question has sound in it.
    pub fn sound(&mut self, id: &Value) -> bool {
        let until = Instant::now() + Duration::from_secs(10);
        while let Some(line) = until.checked_duration_since(Instant::now()).and_then(|within| self.answer(id, within)) {
            match line["level"].as_f64() {
                Some(level) if level > 0.0 => return true,
                Some(_) => {}
                None => return false,
            }
        }
        false
    }

    /// Killed, with no time to put anything away.
    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    /// The window closes: nothing more is asked. Whether the desk ended by itself in time.
    pub fn close(&mut self, within: Duration) -> bool {
        self.stdin.take();
        let until = Instant::now() + within;
        while Instant::now() < until {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.kill();
    }
}

/// What stands between the desk and the service, and what it does to what passes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    /// Passed on, and the answer passed back.
    Pass,
    /// Held, and never passed on: the service is slow, or the line is dead.
    Stall,
    /// Passed on, and the answer never passed back.
    Swallow,
    /// Broken on purpose: what says it was sent before is taken off, so it is done again.
    Forgetful,
    /// Broken on purpose: passed on without the place it was for.
    NoPlace,
}

/// Stands where the desk thinks the service is. What it does to requests whose path begins
/// with `about`; every other is passed.
pub struct Between {
    pub port: u16,
    way: Arc<Mutex<Way>>,
    /// How many of those it has dealt with: held, or passed on.
    pub seen: Arc<AtomicUsize>,
}

impl Between {
    pub fn new(service: u16, about: &'static str, way: Way) -> Between {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (way, seen) = (Arc::new(Mutex::new(way)), Arc::new(AtomicUsize::new(0)));
        let (how, count) = (way.clone(), seen.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (how, count) = (how.clone(), count.clone());
                std::thread::spawn(move || {
                    let _ = passed(stream, service, about, &how, &count);
                });
            }
        });
        Between { port, way, seen }
    }

    pub fn set(&self, way: Way) {
        *self.way.lock().unwrap() = way;
    }

    /// Wait until it has dealt with that many.
    pub fn saw(&self, many: usize) -> bool {
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            if self.seen.load(Ordering::SeqCst) >= many {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }
}

/// One message whole: its head, and as much body as the head says.
fn message(from: &mut TcpStream) -> std::io::Result<(String, Vec<u8>)> {
    let (mut all, mut buffer) = (Vec::new(), [0u8; 8192]);
    loop {
        if let Some(at) = all.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&all[..at + 4]).to_string();
            let length: usize = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
            if all.len() >= at + 4 + length {
                return Ok((head, all[at + 4..at + 4 + length].to_vec()));
            }
        }
        let n = from.read(&mut buffer)?;
        if n == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        all.extend_from_slice(&buffer[..n]);
    }
}

fn forward(service: u16, head: &str, body: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut to = TcpStream::connect(("127.0.0.1", service))?;
    to.write_all(head.as_bytes())?;
    to.write_all(body)?;
    let (head, body) = message(&mut to)?;
    Ok([head.as_bytes(), &body].concat())
}

/// The head with one thing taken out of what is asked after the `?`.
fn without(head: &str, key: &str) -> String {
    let (first, rest) = head.split_once("\r\n").unwrap_or((head, ""));
    let mut parts = first.splitn(3, ' ');
    let (method, target, version) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let query: Vec<&str> = query.split('&').filter(|pair| !pair.starts_with(&format!("{key}=")) && !pair.is_empty()).collect();
    format!("{method} {path}?{} {version}\r\n{rest}", query.join("&"))
}

fn passed(mut stream: TcpStream, service: u16, about: &str, way: &Mutex<Way>, seen: &AtomicUsize) -> std::io::Result<()> {
    let (head, body) = message(&mut stream)?;
    let path = head.split(' ').nth(1).unwrap_or_default();
    let way = if path.starts_with(about) { *way.lock().unwrap() } else { Way::Pass };
    // Until whoever asked gives up, or is gone.
    let hold = |stream: &mut TcpStream| {
        let mut nothing = [0u8; 16];
        while stream.read(&mut nothing).is_ok_and(|n| n > 0) {}
    };
    match way {
        Way::Pass => stream.write_all(&forward(service, &head, &body)?)?,
        Way::Stall => {
            seen.fetch_add(1, Ordering::SeqCst);
            hold(&mut stream);
        }
        Way::Swallow => {
            forward(service, &head, &body)?;
            seen.fetch_add(1, Ordering::SeqCst);
            hold(&mut stream);
        }
        Way::Forgetful => {
            stream.write_all(&forward(service, &without(&head, "once"), &body)?)?;
            seen.fetch_add(1, Ordering::SeqCst);
        }
        Way::NoPlace => {
            stream.write_all(&forward(service, &without(&head, "after"), &body)?)?;
            seen.fetch_add(1, Ordering::SeqCst);
        }
    }
    Ok(())
}
