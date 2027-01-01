//! The laptop end. Takes audio or words from the phone and does one thing with them: types them
//! here, hands them back, or passes them to the assistant. What it promises is in `spec/Erle.tla`,
//! and `tests/promises.rs` tries each promise on this code.

pub mod editors;
pub mod follow;
mod hearing;
pub mod install;
#[cfg(any(windows, target_os = "macos"))]
pub mod native;
pub mod near;
pub mod people;
pub mod real;
pub mod renewed;
pub mod tidier;
pub mod update;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{header, Method, StatusCode};
use axum::response::Response;
use axum::Router;
use http_body_util::BodyExt;
use erle_core::door::{self, Entry};
use erle_core::find::Looking;
use erle_core::spine::Kind;
use erle_core::{answer, editor, words};
use erle_core::names::Table;
use erle_core::pipe::{self, Cleaner, Keys, Recogniser};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Whatever the phone sent, into a 16 kHz mono WAV. The file is gone when the value is dropped,
/// however the request ends, so no path through the code can leave it on the disk. What nothing could hear yet is kept
/// apart from this, and on purpose: `hearing.rs`.
pub trait Decoder: Send + Sync {
    fn decode(&self, raw: &[u8]) -> Result<tempfile::NamedTempFile, String>;
}

/// Something to hand a named sentence to.
pub trait Assistant: Send + Sync {
    fn ask(&self, said: &str) -> serde_json::Value;
}

/// The large model, asked to read as a copy editor. What it answers is not trusted: only what
/// `erle_core::editor::admit` lets through is ever sent on.
pub trait Editor: Send + Sync {
    /// `request` is what the writer asks about the text, told in words, if this is an answer to one.
    fn read(&self, brief: &str, text: &str, request: Option<&str>) -> Result<Vec<editor::Raw>, String>;
    fn about(&self) -> Result<editors::About, String>;
}

pub use erle_vault as vault;
pub use hearing::go_on;

pub type Log = Arc<dyn Fn(String) + Send + Sync>;

#[derive(Clone)]
pub struct App {
    pub key: String,
    pub max_upload: u64,
    /// Off unless somebody is debugging their own setup: a log line of the words is keeping them.
    pub log_text: bool,
    pub names: PathBuf,
    pub apk: PathBuf,
    /// Where the install page says the laptop is when the request does not say.
    pub here: String,
    pub decoder: Arc<dyn Decoder>,
    pub ears: Arc<dyn Recogniser>,
    pub cleaner: Arc<dyn Cleaner>,
    /// Knows which word was meant where one was typed wrong. Without it the dictionary answers alone.
    pub typist: Option<Arc<dyn erle_writing::Reads>>,
    pub keys: Arc<dyn Keys>,
    pub assistant: Option<Arc<dyn Assistant>>,
    /// Off unless it was turned on: this is the one thing here that sends words off the machine.
    pub editor: Option<Arc<dyn Editor>>,
    /// The writer's own brief to the editor, a note in their folder. Read again each time.
    pub house: PathBuf,
    /// The folder the documents are notes in. None until one is chosen.
    pub folder: Option<PathBuf>,
    /// Where a recording that nothing can hear yet waits, on the disk and away from the notes.
    /// None if none may.
    pub held: Option<PathBuf>,
    /// Finds documents by what they are about. None without a folder.
    pub near: Option<Arc<near::Near>>,
    /// What time it is, as the journal writes it. Handed in, so that a test can say.
    pub now: Arc<dyn Fn() -> String + Send + Sync>,
    pub log: Log,
    /// Who else has a key here. None if nobody can.
    pub people: Option<Arc<people::People>>,
}

pub fn router(app: Arc<App>) -> Router {
    Router::new().fallback(handle).with_state(app)
}

fn send(code: StatusCode, kind: &str, body: impl Into<Body>) -> Response {
    Response::builder()
        .status(code)
        .header(header::CONTENT_TYPE, kind)
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::REFERRER_POLICY, "no-referrer")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        // It loads nothing from anywhere. Saying so turns a future mistake into a blocked request.
        .header(header::CONTENT_SECURITY_POLICY, "default-src 'none'; style-src 'unsafe-inline'; form-action 'none'; frame-ancestors 'none'")
        .body(body.into())
        .expect("a response from fixed headers")
}

fn json(code: StatusCode, value: serde_json::Value) -> Response {
    send(code, "application/json", value.to_string())
}

/// `why` is a code, which apps act on, or a reason in words. The sentence for it goes beside it.
fn refuse(code: StatusCode, why: &str) -> Response {
    json(code, serde_json::json!({ "error": why, "say": words::say(why) }))
}

fn text(words: &str) -> Response {
    json(StatusCode::OK, serde_json::json!({ "text": words }))
}

async fn handle(State(app): State<Arc<App>>, req: Request) -> Response {
    let path = req.uri().path().to_string();
    match (req.method(), path.as_str()) {
        (&Method::GET, "/erle.apk" | "/saydesk.apk") => download(&app),
        (&Method::POST, "/say" | "/transcribe" | "/type" | "/bobby" | "/check" | "/turn" | "/others" | "/learnt" | "/edit" | "/ask" | "/docs" | "/docs/find" | "/doc" | "/doc/new" | "/doc/change" | "/doc/write" | "/doc/say" | "/doc/edit" | "/doc/ask" | "/doc/accept" | "/note" | "/note/change" | "/note/back" | "/follow" | "/follow/ask" | "/follow/set" | "/follow/list" | "/follow/text" | "/follow/write" | "/follow/away" | "/follow/editor" | "/follow/read" | "/follow/hear" | "/follow/clean" | "/editor" | "/editor/ask" | "/update") => post(app, &path, req).await,
        _ => json(StatusCode::NOT_FOUND, serde_json::json!({})),
    }
}

enum Upload {
    Whole(Vec<u8>),
    TooBig,
    Broken,
}

/// The body, as long as it is under the cap. One that runs over is read on and thrown away rather
/// than hung up on: a phone that is cut off while it writes reports that the connection failed,
/// which is the one thing that did not happen. Read no further than twice the cap, so refusing
/// costs less than accepting would.
async fn take(mut body: Body, cap: u64, keep: bool) -> Upload {
    let (mut held, mut seen) = (Vec::new(), 0u64);
    while let Some(frame) = body.frame().await {
        let Ok(frame) = frame else { return Upload::Broken };
        let Ok(data) = frame.into_data() else { continue };
        seen += data.len() as u64;
        if seen > cap * 2 {
            return Upload::TooBig;
        }
        if keep && seen <= cap {
            held.extend_from_slice(&data);
        }
    }
    if !keep || seen > cap { Upload::TooBig } else { Upload::Whole(held) }
}

async fn post(app: Arc<App>, path: &str, req: Request) -> Response {
    // Nothing new is put in until this is answered.
    let being_asked = install::Asked::now(path);
    let (parts, body) = req.into_parts();
    let head = |name: &str| parts.headers.get(name).and_then(|v| v.to_str().ok());
    let length = head("content-length").map(|n| n.trim().parse::<u64>());
    // The app from before the rename still says X-Saydesk-Key.
    let key = head("x-erle-key").or(head("x-saydesk-key"));
    let known = length.clone().and_then(Result::ok);
    // Whose key it is, and with that which folder. A page from elsewhere is not told.
    let owner = door::allowed(&app.key, key);
    let guest = match (&app.people, key) {
        (Some(people), Some(key)) if !owner && door::same_origin(head("origin"), head("host")) => people.who(&app, key),
        _ => None,
    };
    let opens = if guest.is_some() { key.unwrap_or_default() } else { &app.key };
    match door::admit(opens, key, head("origin"), head("host"), known, app.max_upload) {
        Entry::Origin => return refuse(StatusCode::FORBIDDEN, "origin"),
        Entry::Key => return refuse(StatusCode::FORBIDDEN, "key"),
        Entry::TooBig => {
            take(body, app.max_upload, false).await;
            return refuse(StatusCode::PAYLOAD_TOO_LARGE, "too big");
        }
        Entry::In => {}
    }
    let app = guest.unwrap_or(app);
    if !owner && !people::may(path) {
        return refuse(StatusCode::FORBIDDEN, "not yours");
    }
    if matches!(length, Some(Err(_))) {
        return refuse(StatusCode::BAD_REQUEST, "length");
    }
    let raw = match take(body, app.max_upload, true).await {
        Upload::Whole(raw) => raw,
        Upload::TooBig => return refuse(StatusCode::PAYLOAD_TOO_LARGE, "too big"),
        Upload::Broken => return refuse(StatusCode::BAD_REQUEST, "upload"),
    };
    let path = path.to_string();
    let query = parts.uri.query().unwrap_or("").to_string();
    // Everything from here waits on another program: off the threads that answer requests.
    tokio::task::spawn_blocking(move || {
        let _being_asked = being_asked;
        // A phone that was out of reach sends later what it kept, and may send it twice: it
        // never learns whether the first time arrived. With `once=`, the second does nothing.
        let once = sent_as(&query);
        let _turn = once.as_deref().map(Turn::wait);
        if let (Some(id), Some(root)) = (&once, &app.folder) {
            if is_done(root, id) {
                return json(StatusCode::OK, serde_json::json!({"already": true}));
            }
        }
        let answer = if path == "/doc/say" { hearing::say(&app, &query, raw) } else { act(&app, &path, raw) };
        if let (Some(id), Some(root), true) = (&once, &app.folder, answer.status() == StatusCode::OK) {
            let _ = note_done(root, id);
        }
        answer
    })
        .await
        .unwrap_or_else(|_| refuse(StatusCode::INTERNAL_SERVER_ERROR, "failed"))
}

/// The name the app gave to what it sent, if it is one.
fn sent_as(query: &str) -> Option<String> {
    asked(query, "once").filter(|id| (8..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
}

/// What was done in this folder, a line for each, so that it is not done twice.
fn once(root: &Path) -> PathBuf {
    root.join(".erle").join("once.txt")
}

fn is_done(root: &Path, id: &str) -> bool {
    std::fs::read_to_string(once(root)).is_ok_and(|ids| ids.lines().any(|line| line == id))
}

fn note_done(root: &Path, id: &str) -> std::io::Result<()> {
    use std::io::Write;
    if is_done(root, id) {
        return Ok(());
    }
    std::fs::create_dir_all(root.join(".erle"))?;
    std::fs::OpenOptions::new().create(true).append(true).open(once(root))?.write_all(format!("{id}\n").as_bytes())
}

/// "3 words", and the words themselves only when logging them was turned on.
fn told(app: &App, words: &str) -> String {
    let count = words.split_whitespace().count();
    if app.log_text { format!("{count} words: \"{words}\"") } else { format!("{count} words") }
}

fn act(app: &App, path: &str, raw: Vec<u8>) -> Response {
    match path {
        // Words, for the assistant. Never typed here.
        "/bobby" => {
            let Some(assistant) = &app.assistant else {
                return json(StatusCode::OK, serde_json::json!({"said": "No assistant is configured.", "changed": false}));
            };
            let said = String::from_utf8_lossy(&raw).trim().to_string();
            (app.log)(format!("  bobby    {}", told(app, &said)));
            let answer = assistant.ask(&said);
            let back = answer.get("said").and_then(|s| s.as_str()).unwrap_or("");
            (app.log)(format!("  bobby -> {}", told(app, back)));
            json(StatusCode::OK, answer)
        }
        // The documents in the folder, and one of them, and changes to it.
        "/docs" | "/docs/find" | "/doc" | "/doc/new" | "/doc/change" | "/doc/write" | "/doc/edit" | "/doc/ask" | "/doc/accept" | "/note" | "/note/change" | "/note/back" => documents(app, path, &raw),
        // Keeping this folder the same as another computer's.
        "/follow" | "/follow/ask" | "/follow/set" | "/follow/list" | "/follow/text" | "/follow/write" | "/follow/away" | "/follow/editor" | "/follow/read" | "/follow/hear" | "/follow/clean" => follow::asked(app, path, &raw),
        // Words, to be checked for spelling and grammar here. Nothing leaves.
        "/check" => {
            let words = String::from_utf8_lossy(&raw).to_string();
            let (found, typed) = erle_writing::Writing::default().check(&words, &Table::load(&app.names), app.typist.as_deref());
            (app.log)(format!("  checked  {}, {} found", told(app, &words), found.len()));
            let mut said = erle_writing::told(&words, &found);
            said["typed"] = typed.into();
            json(StatusCode::OK, said)
        }
        // A sentence with who did it, other words for a word, and what is worth remembering. All of it stays here.
        "/turn" | "/others" | "/learnt" => {
            let asked: serde_json::Value = serde_json::from_slice(&raw).unwrap_or_default();
            let text = asked["text"].as_str().unwrap_or_default();
            let place = |key: &str| asked[key].as_u64().unwrap_or_default() as usize;
            json(StatusCode::OK, match path {
                "/turn" => erle_writing::turned(text, place("at"), asked["who"].as_str().unwrap_or_default()),
                "/others" => erle_writing::others_told(text, place("start"), place("end")),
                _ => erle_writing::learnt(&asked["pairs"]),
            })
        }
        // Words, for the editor to read. It suggests; nothing here is changed or typed.
        "/edit" => {
            let words = String::from_utf8_lossy(&raw).to_string();
            if words.trim().is_empty() {
                return json(StatusCode::OK, serde_json::json!({"suggestions": []}));
            }
            let started = std::time::Instant::now();
            let said = match reads(app, editor_for(app).as_deref(), &words, None) {
                Ok(said) => said,
                Err(refused) => return refused,
            };
            let shown = editor::admit(&words, &said);
            (app.log)(format!("  edited   {}, {} suggested, {} shown, in {:.1}s", told(app, &words), said.len(), shown.len(), started.elapsed().as_secs_f32()));
            let shown: Vec<_> = shown.iter().map(|s| serde_json::json!({
                "sort": s.sort.name(), "start": s.start, "end": s.end, "why": s.why, "offers": s.offers,
            })).collect();
            json(StatusCode::OK, serde_json::json!({"suggestions": shown}))
        }
        // The writer asks about places they marked. The editor may rephrase those, and it is
        // still the writer who changes the page.
        "/ask" => {
            let Ok(asked) = serde_json::from_slice::<Asking>(&raw) else {
                return refuse(StatusCode::BAD_REQUEST, "text, marks and note");
            };
            let marks = asked.marks.iter().map(|m| editor::Mark { start: m.start, end: m.end, to: m.to }).collect();
            let request = editor::Request { marks, note: asked.note };
            if asked.text.trim().is_empty() || (request.marks.is_empty() && request.note.trim().is_empty()) {
                return refuse(StatusCode::BAD_REQUEST, "nothing asked");
            }
            let shown = match asks(app, &asked.text, &request) {
                Ok(shown) => shown,
                Err(refused) => return refused,
            };
            let shown: Vec<_> = shown.iter().map(|s| serde_json::json!({
                "sort": s.sort.name(), "start": s.start, "end": s.end, "why": s.why, "offers": s.offers, "to": s.to,
            })).collect();
            json(StatusCode::OK, serde_json::json!({"suggestions": shown}))
        }
        // Which editor reads: this computer's, or the one the server it follows has.
        "/editor" => match editor_for(app).map_or(Err(editors::NONE.to_string()), |e| e.about()) {
            Ok(about) => json(StatusCode::OK, serde_json::json!({"editor": about})),
            Err(why) if why == editors::NONE => json(StatusCode::OK, serde_json::json!({"editor": null})),
            Err(why) => refuse(StatusCode::BAD_GATEWAY, &why),
        },
        // Whether the writer has to fetch the new Erle themselves.
        "/update" => json(StatusCode::OK, serde_json::json!({"stuck": install::stuck()})),
        // Whether one would do, before it is written in the settings.
        "/editor/ask" => {
            let asked: serde_json::Value = serde_json::from_slice(&raw).unwrap_or_default();
            let (Some(address), Some(model)) = (asked["address"].as_str(), asked["model"].as_str()) else {
                return refuse(StatusCode::BAD_REQUEST, "address and model");
            };
            match editors::Chat::new(address, model, asked["key"].as_str()).and_then(|chat| chat.works()) {
                Ok(()) => json(StatusCode::OK, serde_json::json!({})),
                Err(why) => refuse(StatusCode::BAD_GATEWAY, &why),
            }
        }
        // Words, already heard, to be typed here.
        "/type" => {
            let words = String::from_utf8_lossy(&raw).trim().to_string();
            if words.is_empty() {
                return text("");
            }
            let landed = app.keys.put(&words);
            (app.log)(format!("  typed    {} via {}", told(app, &words), landed.name()));
            text(&words)
        }
        // A recording. /say types what was said here; /transcribe hands it back and types nothing.
        _ => {
            if raw.len() < 2000 {
                return text(""); // too short to be anything said
            }
            let started = std::time::Instant::now();
            let heard = match hears(app, &raw) {
                Ok(heard) => heard,
                Err(refused) => return refused,
            };
            // Read again each time: a name is added the moment it is seen to be wrong, and a
            // correction that waits for a restart waits for the one thing nobody is there to do.
            let names = Table::load(&app.names);
            let typing = path == "/say";
            let said = if typing {
                pipe::say(&heard, &*hearing::cleaner(app), &*app.keys, &names).map(|(words, _)| words)
            } else {
                pipe::tidy(&heard, &*hearing::cleaner(app), &names).map(|(_, words)| words)
            };
            let said = said.unwrap_or_default();
            (app.log)(format!("  {}    {} in {:.1}s", if typing { "typed" } else { "sent " }, told(app, &said), started.elapsed().as_secs_f32()));
            text(&said)
        }
    }
}

/// A change reads the note, changes it and writes it. Two at once would have the second write
/// over the first, so they wait their turn.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Listening takes a while, and a phone that gave up waiting sends the same again meanwhile. The
/// second waits here until the first is over, and then finds that it was done.
struct Turn(String);

static UNDER_WAY: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
static OVER: std::sync::Condvar = std::sync::Condvar::new();

impl Turn {
    fn wait(id: &str) -> Turn {
        let ids = UNDER_WAY.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut ids = OVER.wait_while(ids, |ids| ids.iter().any(|other| other == id)).unwrap_or_else(|poisoned| poisoned.into_inner());
        ids.push(id.to_string());
        Turn(id.to_string())
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        UNDER_WAY.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).retain(|id| *id != self.0);
        OVER.notify_all();
    }
}

/// One thing asked for after the `?`: `name=Board%20paper`.
fn asked(query: &str, key: &str) -> Option<String> {
    let value = query.split('&').find_map(|pair| pair.strip_prefix(key)?.strip_prefix('='))?;
    let (mut bytes, mut rest) = (Vec::new(), value.bytes());
    while let Some(b) = rest.next() {
        bytes.push(match b {
            b'+' => b' ',
            b'%' => u8::from_str_radix(std::str::from_utf8(&[rest.next()?, rest.next()?]).ok()?, 16).ok()?,
            other => other,
        });
    }
    String::from_utf8(bytes).ok()
}

/// The words in a recording. One that cannot be heard now is not the same as silence: whoever
/// sent it must not throw it away for this.
fn hears(app: &App, raw: &[u8]) -> Result<String, Response> {
    let wav = app.decoder.decode(raw).inspect_err(|why| (app.log)(format!("  audio    {}", why.chars().take(140).collect::<String>())));
    wav.ok().and_then(|wav| hearing::ears(app).hear(wav.path())).ok_or_else(|| refuse(StatusCode::SERVICE_UNAVAILABLE, "not heard"))
}

/// A recording, said into a document: heard, tidied if every word of the tidying was said, and
/// added as a block after `after`, or first. Nothing is typed. The document as it is now, or the
/// answer that says why nothing was added. `held` is where it waited, if it did.
fn say_into(app: &App, query: &str, after: Option<u32>, raw: &[u8], held: Option<&Path>) -> Result<Result<erle_core::spine::Spine, vault::Trouble>, Response> {
    use erle_core::spine::{Kind, Op};
    let (Some(root), Some(name)) = (&app.folder, asked(query, "name")) else {
        return Err(refuse(if app.folder.is_some() { StatusCode::BAD_REQUEST } else { StatusCode::SERVICE_UNAVAILABLE }, if app.folder.is_some() { "name" } else { "no folder" }));
    };
    if raw.len() < 2000 {
        return Err(refuse(StatusCode::BAD_REQUEST, "nothing said"));
    }
    let heard = hears(app, raw)?;
    let Some((heard, written)) = pipe::tidy(&heard, &*hearing::cleaner(app), &Table::load(&app.names)) else {
        return Err(refuse(StatusCode::BAD_REQUEST, "nothing said"));
    };
    let kind = if written == heard { Kind::Said } else { Kind::Repaired };
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let folder = vault::Vault { root: root.clone() };
    // After the part it was said after, or if that is gone, at the end. A document that cannot be
    // read is told of by the change below.
    let doc = folder.open(&name);
    let after = hearing::stand(root, &name, after, doc.as_ref().unwrap_or(&Default::default()), None);
    if let (Some(file), Ok(doc)) = (held, &doc) {
        if let Err(why) = hearing::about_to(file, &written, doc) {
            return Ok(Err(vault::Trouble::Folder(why.to_string())));
        }
    }
    if let Err(vault::Trouble::Folder(why)) = folder.heard(&(app.now)(), &heard) {
        (app.log)(format!("  folder   {}", why.chars().take(140).collect::<String>()));
    }
    (app.log)(format!("  said     {} into a document, {}", told(app, &written), kind.name()));
    let done = folder.change(&name, &Op::Add { after, level: 0, text: written, kind }, &(app.now)());
    if let (Some(file), Ok(now)) = (held, &done) {
        if let Some(new) = now.blocks().iter().map(|b| b.id).max() {
            hearing::written(root, &name, file, after, new);
        }
    }
    Ok(done)
}

/// The editor answers what the writer asked about this text.
fn asks(app: &App, text: &str, request: &editor::Request) -> Result<Vec<editor::Suggestion>, Response> {
    let started = std::time::Instant::now();
    let said = reads(app, editor_for(app).as_deref(), text, Some(&editor::told(text, request)))?;
    let shown = editor::admit_asked(text, request, &said);
    (app.log)(format!("  asked    {}, {} marks, {} suggested, {} shown, in {:.1}s", told(app, &request.note), request.marks.len(), said.len(), shown.len(), started.elapsed().as_secs_f32()));
    Ok(shown)
}

/// What `/ask` is sent: the page, and what the writer marked and said about it.
#[derive(serde::Deserialize)]
struct Asking {
    text: String,
    #[serde(default)]
    marks: Vec<Marked>,
    #[serde(default)]
    note: String,
}

#[derive(serde::Deserialize)]
struct Marked {
    start: usize,
    end: usize,
    to: Option<usize>,
}

/// The server's editor for a computer that follows one: it is set up there, once. Else its own.
fn editor_for(app: &App) -> Option<Arc<dyn Editor>> {
    follow::server().map(|server| Arc::new(editors::Theirs(server)) as Arc<dyn Editor>).or_else(|| app.editor.clone())
}

/// The editor reads this, with the writer's brief. What it said, not yet let through, or the
/// answer that says there is none or that it could not.
fn reads(app: &App, reader: Option<&dyn Editor>, text: &str, request: Option<&str>) -> Result<Vec<editor::Raw>, Response> {
    let house = std::fs::read_to_string(&app.house).unwrap_or_default();
    let brief = if request.is_some() { editor::asked_brief(&house) } else { editor::brief(&house) };
    let said = reader.map_or(Err(editors::NONE.to_string()), |reader| reader.read(&brief, text, request));
    said.map_err(|why| {
        if why == editors::NONE {
            return refuse(StatusCode::SERVICE_UNAVAILABLE, editors::NONE);
        }
        (app.log)(format!("  editor   {}", why.chars().take(140).collect::<String>()));
        // The writer can do something about a missing sign-in, so it is told apart.
        let code = if why == editors::NO_SIGN_IN { StatusCode::SERVICE_UNAVAILABLE } else { StatusCode::BAD_GATEWAY };
        refuse(code, &why)
    })
}

/// The editor reads a whole document. Each suggestion it is allowed belongs to one block.
fn read_document(app: &App, folder: &vault::Vault, name: &str) -> Response {
    let doc = match folder.open(name) {
        Ok(doc) => doc,
        Err(trouble) => return answer(app, "edit", name, Err(trouble)),
    };
    // Headings are the writer's plan, and properties, code, tables and quotes are not prose. The
    // editor reads them and suggests nothing about them.
    let blocks: Vec<(u32, &str)> = doc.blocks().iter().filter(|b| b.prose()).map(|b| (b.id, b.text.as_str())).collect();
    if blocks.is_empty() {
        return json(StatusCode::OK, serde_json::json!({"name": name, "suggestions": []}));
    }
    let started = std::time::Instant::now();
    let said = match reads(app, editor_for(app).as_deref(), &doc.markdown(), None) {
        Ok(said) => said,
        Err(refused) => return refused,
    };
    let shown = editor::admit_in(&blocks, &said);
    (app.log)(format!("  edited   a document, {} suggested, {} shown, in {:.1}s", said.len(), shown.len(), started.elapsed().as_secs_f32()));
    let shown: Vec<_> = shown.iter().map(|(block, s)| serde_json::json!({
        "block": block, "sort": s.sort.name(), "start": s.start, "end": s.end, "why": s.why, "offers": s.offers,
    })).collect();
    json(StatusCode::OK, serde_json::json!({"name": name, "suggestions": shown}))
}

/// The writer asks the editor about places in a document, each a part and characters in it. The
/// answers say the same of what they are about, and are taken with `/doc/accept`.
fn ask_document(app: &App, folder: &vault::Vault, name: &str, asked: &serde_json::Value) -> Response {
    #[derive(serde::Deserialize)]
    struct Within {
        block: u32,
        start: usize,
        end: usize,
    }
    let doc = match folder.open(name) {
        Ok(doc) => doc,
        Err(trouble) => return answer(app, "ask", name, Err(trouble)),
    };
    let marks = asked.get("marks").cloned().unwrap_or(serde_json::json!([]));
    let Ok(marks) = serde_json::from_value::<Vec<Within>>(marks) else {
        return refuse(StatusCode::BAD_REQUEST, "marks");
    };
    let note = asked.get("note").and_then(|n| n.as_str()).unwrap_or_default().to_string();
    let (places, head) = (answer::places(&doc), answer::head(&doc));
    let text: String = doc.markdown().chars().skip(head).collect();
    let mut request = editor::Request { marks: Vec::new(), note };
    for mark in marks {
        let Some(place) = places.iter().find(|p| p.id == mark.block && p.from >= head && mark.start <= mark.end && p.words + mark.end <= p.end) else {
            return refuse(StatusCode::CONFLICT, "changed");
        };
        request.marks.push(editor::Mark { start: place.words + mark.start - head, end: place.words + mark.end - head, to: None });
    }
    if text.trim().is_empty() || (request.marks.is_empty() && request.note.trim().is_empty()) {
        return refuse(StatusCode::BAD_REQUEST, "nothing asked");
    }
    let shown = match asks(app, &text, &request) {
        Ok(shown) => shown,
        Err(refused) => return refused,
    };
    let chars: Vec<char> = text.chars().collect();
    let shown: Vec<_> = shown.iter().filter_map(|s| {
        let (start, end) = (s.start + head, s.end + head);
        let about: Vec<_> = places.iter().filter(|p| p.from < end && start < p.end).collect();
        let marks: Vec<_> = about.iter().map(|p| serde_json::json!({"block": p.id, "start": start.max(p.words) - p.words, "end": end.clamp(p.words, p.end) - p.words})).collect();
        let mut told = serde_json::json!({
            "sort": s.sort.name(), "marks": marks, "from": start - about.first()?.from, "was": chars[s.start..s.end].iter().collect::<String>(), "why": s.why, "offers": s.offers,
        });
        if let Some(to) = s.to {
            told["before"] = places.iter().find(|p| p.from >= to + head).map(|p| p.id).into();
        }
        Some(told)
    }).collect();
    json(StatusCode::OK, serde_json::json!({"name": name, "suggestions": shown}))
}

/// The writer takes an answer to what they asked: other words for those that begin `from`
/// characters into a part, none, or those parts to before another, or last.
fn take_answer(folder: &vault::Vault, name: &str, asked: &serde_json::Value, when: &str) -> Result<erle_core::spine::Spine, vault::Trouble> {
    use vault::Trouble;
    let doc = folder.open(name)?;
    let places = answer::places(&doc);
    let place = |id: &serde_json::Value| places.iter().find(|p| id.as_u64() == Some(u64::from(p.id))).ok_or(Trouble::Changed);
    let was = asked["was"].as_str().filter(|was| !was.is_empty()).ok_or(Trouble::Changed)?;
    let start = asked["from"].as_u64().and_then(|n| usize::try_from(n).ok()).and_then(|from| from.checked_add(place(&asked["block"]).ok()?.from)).ok_or(Trouble::Changed)?;
    let end = start + was.chars().count();
    if start < answer::head(&doc) || !doc.markdown().chars().skip(start).take(end - start).eq(was.chars()) {
        return Err(Trouble::Changed);
    }
    let to = match asked.get("before") {
        None => None,
        Some(serde_json::Value::Null) => Some(doc.markdown().chars().count()),
        Some(id) => Some(place(id)?.from),
    };
    folder.change(name, &answer::change(&doc, start, end, to, asked["offer"].as_str().unwrap_or_default()), when)
}

/// The writer accepts one suggestion: its offer goes where it said, and the block is marked as
/// edited. What stands there must still be what the suggestion was about.
fn accept(folder: &vault::Vault, name: &str, asked: &serde_json::Value, when: &str) -> Result<erle_core::spine::Spine, vault::Trouble> {
    use erle_core::spine::{Kind, Op, Refused};
    use vault::Trouble;
    let number = |key: &str| asked.get(key).and_then(|n| n.as_u64()).and_then(|n| usize::try_from(n).ok());
    let (Some(block), Some(start), Some(end), Some(was), Some(offer)) =
        (number("block"), number("start"), number("end"), asked.get("was").and_then(|w| w.as_str()), asked.get("offer").and_then(|o| o.as_str()))
    else {
        return Err(Trouble::Refused(Refused::Empty));
    };
    let doc = folder.open(name)?;
    let id = u32::try_from(block).map_err(|_| Trouble::Refused(Refused::NoSuchBlock))?;
    let text: Vec<char> = doc.blocks().iter().find(|b| b.id == id).ok_or(Trouble::Refused(Refused::NoSuchBlock))?.text.chars().collect();
    if start > end || end > text.len() || text[start..end].iter().collect::<String>() != was {
        return Err(Trouble::Refused(Refused::NoSuchBlock)); // it has changed since the editor read it
    }
    let now: String = text[..start].iter().collect::<String>() + offer + &text[end..].iter().collect::<String>();
    folder.change(name, &Op::Rework { id, text: now, kind: Kind::Edited }, when)
}

fn answer(app: &App, what: &str, name: &str, done: Result<erle_core::spine::Spine, vault::Trouble>) -> Response {
    use vault::Trouble;
    match done {
        Ok(spine) => {
            (app.log)(format!("  document {what}, {} blocks", spine.blocks().len()));
            let mut told = vault::told(name.trim(), &spine);
            told["note"] = spine.markdown().into();
            json(StatusCode::OK, told)
        }
        Err(trouble) => {
            if let Trouble::Folder(why) = &trouble {
                (app.log)(format!("  folder   {}", why.chars().take(140).collect::<String>()));
            }
            let code = match trouble {
                Trouble::Name => StatusCode::BAD_REQUEST,
                Trouble::NotThere => StatusCode::NOT_FOUND,
                Trouble::Taken | Trouble::Changed | Trouble::Refused(_) => StatusCode::CONFLICT,
                Trouble::Folder(_) => StatusCode::INTERNAL_SERVER_ERROR,
            };
            refuse(code, trouble.code())
        }
    }
}

/// The documents. A phone on a thin line asks with the `state` it was last told, and is told what
/// changed since, if this still knows how the folder stood then. If not, all of it.
fn list(folder: &vault::Vault, seen: Option<&str>) -> Response {
    type Stamps = std::collections::BTreeMap<String, u64>;
    static TOLD: std::sync::Mutex<std::collections::VecDeque<(PathBuf, String, Stamps)>> = std::sync::Mutex::new(std::collections::VecDeque::new());
    let stamps = folder.stamps();
    let state = short(&serde_json::json!([folder.root, folder.adjustments(), stamps]).to_string());
    if seen == Some(state.as_str()) {
        return json(StatusCode::OK, serde_json::json!({"state": state, "same": true}));
    }
    let mut told = TOLD.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let since = seen.and_then(|seen| told.iter().find(|(root, state, _)| *root == folder.root && state == seen)).map(|(_, _, before)| {
        let changed: Stamps = stamps.iter().filter(|(name, at)| before.get(*name) != Some(at)).map(|(name, at)| (name.clone(), *at)).collect();
        let gone: Vec<&String> = before.keys().filter(|name| !stamps.contains_key(*name)).collect();
        serde_json::json!({"state": state, "changed": changed, "gone": gone})
    });
    let all = since.unwrap_or_else(|| serde_json::json!({"documents": folder.documents(), "templates": folder.templates(), "notes": folder.adjustments(), "changed": stamps, "state": state}));
    if !told.iter().any(|(_, known, _)| *known == state) {
        told.push_front((folder.root.clone(), state, stamps));
        // The last eight of each folder.
        let mut kept = 0;
        told.retain(|(root, ..)| *root != folder.root || { kept += 1; kept <= 8 });
    }
    json(StatusCode::OK, all)
}

/// A name for a text, the same wherever it is worked out.
fn short(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// A change to a long note, sent as the change alone: from character `at`, `cut` characters are
/// `put` instead. `of` names the text it was made in. If the note does not read so, whoever sent
/// it is asked for both texts whole, and those are brought together.
fn patch(app: &App, folder: &vault::Vault, name: &str, patch: &serde_json::Value, kind: Kind) -> Response {
    let place = |key: &str| patch.get(key).and_then(|n| n.as_u64()).and_then(|n| usize::try_from(n).ok());
    let text = |key: &str| patch.get(key).and_then(|t| t.as_str());
    let (Some(at), Some(cut), Some(put), Some(of)) = (place("at"), place("cut"), text("put"), text("of")) else {
        return refuse(StatusCode::BAD_REQUEST, "patch");
    };
    let was = match folder.text(name) {
        Ok(Some(was)) if short(&was) == of => was,
        Ok(Some(_)) => return refuse(StatusCode::CONFLICT, "whole"),
        Ok(None) => return answer(app, "write", name, Err(vault::Trouble::NotThere)),
        Err(trouble) => return answer(app, "write", name, Err(trouble)),
    };
    let mut rest = was.chars();
    let mut now: String = rest.by_ref().take(at).collect();
    now.push_str(put);
    now.extend(rest.skip(cut));
    match folder.write_together(kind, name, &was, &now, &(app.now)()) {
        Ok(doc) if doc.markdown() == now => json(StatusCode::OK, serde_json::json!({"name": name, "same": true, "stamp": folder.stamp(name)})),
        done => answer(app, "write", name, done),
    }
}

/// As many as anybody reads through. More words find fewer.
const FOUND: usize = 50;

fn documents(app: &App, path: &str, raw: &[u8]) -> Response {
    let Some(root) = &app.folder else {
        return refuse(StatusCode::SERVICE_UNAVAILABLE, "no folder");
    };
    let one = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let folder = vault::Vault { root: root.clone() };
    let asked: serde_json::Value = serde_json::from_slice(raw).unwrap_or_default();
    if path == "/docs" {
        return list(&folder, asked.get("state").and_then(|s| s.as_str()));
    }
    if path == "/docs/find" {
        // Nothing is written, so nobody has to wait while every document is read.
        drop(one);
        let words = asked.get("words").and_then(|w| w.as_str()).unwrap_or_default();
        let found = if asked["near"] == true {
            app.near.as_ref().map(|n| n.find(words)).unwrap_or_default()
        } else {
            Looking::of(words).map(|l| folder.find(&l, FOUND)).unwrap_or_default()
        };
        let found: Vec<_> = found.into_iter().map(|(name, line)| serde_json::json!({"name": name, "line": line})).collect();
        return json(StatusCode::OK, serde_json::json!({"found": found}));
    }
    let Some(name) = asked.get("name").and_then(|n| n.as_str()) else {
        return refuse(StatusCode::BAD_REQUEST, "name");
    };
    if path == "/doc/edit" {
        // The editor takes its time and changes nothing: the documents can be written meanwhile.
        drop(one);
        return read_document(app, &folder, name);
    }
    if path == "/doc/ask" {
        drop(one);
        return ask_document(app, &folder, name, &asked);
    }
    // The notes that say how Erle behaves: the style sheet, the editor's brief, the templates.
    if path.starts_with("/note") {
        let done = match path {
            "/note" => Ok(()),
            "/note/back" => folder.take_back(name, &(app.now)()),
            _ => match asked.get("text").and_then(|t| t.as_str()) {
                Some(text) => folder.adjust_by(name, text, &(app.now)(), asked.get("who").and_then(|w| w.as_str()).filter(|w| *w == "by hand").unwrap_or("by an assistant")),
                None => return refuse(StatusCode::BAD_REQUEST, "text"),
            },
        };
        return match done.and_then(|()| folder.adjustment(name)) {
            Ok(text) => json(StatusCode::OK, serde_json::json!({"name": name, "text": text})),
            Err(trouble) => answer(app, "note", name, Err(trouble)),
        };
    }
    // What was written is by hand, unless it is a suggestion of the editor's that was accepted.
    let kind = if asked.get("edited").and_then(|e| e.as_bool()) == Some(true) { Kind::Edited } else { Kind::Hand };
    let done = match path {
        "/doc/accept" if asked.get("from").is_some() => take_answer(&folder, name, &asked, &(app.now)()),
        "/doc/accept" => accept(&folder, name, &asked, &(app.now)()),
        "/doc" if asked.get("brief").and_then(|b| b.as_bool()) == Some(true) => {
            return match folder.text(name) {
                Ok(Some(note)) => json(StatusCode::OK, serde_json::json!({"name": name, "note": note, "stamp": folder.stamp(name)})),
                Ok(None) => answer(app, "read", name, Err(vault::Trouble::NotThere)),
                Err(trouble) => answer(app, "read", name, Err(trouble)),
            };
        }
        "/doc" => folder.open(name),
        "/doc/write" if asked.get("patch").is_some() => return patch(app, &folder, name, &asked["patch"], kind),
        "/doc/write" => {
            let text = |key: &str| asked.get(key).and_then(|t| t.as_str());
            let (Some(was), Some(now)) = (text("was"), text("now")) else {
                return refuse(StatusCode::BAD_REQUEST, "was and now");
            };
            if asked.get("together").and_then(|t| t.as_bool()) == Some(true) {
                return answer(app, "write", name, folder.write_together(kind, name, was, now, &(app.now)()));
            }
            match folder.write(name, was, now, &(app.now)()) {
                Ok(vault::Written::Changed(stands)) => return json(StatusCode::OK, serde_json::json!({"name": name, "changed": stands})),
                Ok(vault::Written::Down(doc)) => Ok(doc),
                Err(trouble) => Err(trouble),
            }
        }
        "/doc/new" => folder.create(name, asked.get("template").and_then(|t| t.as_str()), &(app.now)()),
        _ => match (asked.get("change").and_then(vault::op), asked.get("was").and_then(|w| w.as_str())) {
            // Whoever asks says what the part read when they saw it. Then nothing that
            // changed since is written over.
            (Some(op), Some(was)) => {
                return match folder.change_as_seen(name, &op, was, &(app.now)()) {
                    Ok((doc, beside)) => {
                        let mut told = vault::told(name.trim(), &doc);
                        told["beside"] = beside.into();
                        json(StatusCode::OK, told)
                    }
                    Err(trouble) => answer(app, "change", name, Err(trouble)),
                };
            }
            (Some(op), None) => folder.change(name, &op, &(app.now)()),
            (None, _) => return refuse(StatusCode::BAD_REQUEST, "change"),
        },
    };
    answer(app, path.trim_start_matches("/doc").trim_start_matches('/'), name, done)
}

/// The build on its way to the phone, and seven letters that are different for every build.
fn build(app: &App) -> Option<(Vec<u8>, String)> {
    let bytes = std::fs::read(&app.apk).ok()?;
    let stamp: String = Sha256::digest(&bytes).iter().take(4).map(|b| format!("{b:02x}")).collect();
    Some((bytes, stamp[..7].to_string()))
}

/// Served without the key, like the page: the key is what lets you type on this computer, the app
/// is just an app, and a header would make it impossible to download from a browser.
fn download(app: &App) -> Response {
    let Some((bytes, stamp)) = build(app) else {
        return send(StatusCode::NOT_FOUND, "text/plain; charset=utf-8", "no app built. cd apps/android && ./gradlew assembleDebug\n");
    };
    // A different name per build. Android keeps the old download and saves the new one as
    // "erle(1).apk", so the obvious one to tap is the version from before.
    let mut res = send(StatusCode::OK, "application/vnd.android.package-archive", bytes);
    let name = format!("attachment; filename=\"erle-{stamp}.apk\"");
    res.headers_mut().insert(header::CONTENT_DISPOSITION, name.parse().expect("letters and digits"));
    res
}

