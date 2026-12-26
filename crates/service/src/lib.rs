//! The laptop end. Takes audio or words from the phone and does one thing with them: types them
//! here, hands them back, or passes them to the assistant. What it promises is in `spec/Erle.tla`,
//! and `tests/promises.rs` tries each promise on this code.

pub mod real;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{header, Method, StatusCode};
use axum::response::Response;
use axum::Router;
use http_body_util::BodyExt;
use erle_core::door::{self, Entry};
use erle_core::names::Table;
use erle_core::pipe::{self, Cleaner, Keys, Recogniser};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::Arc;

/// Whatever the phone sent, into a 16 kHz mono WAV. The file is gone when the value is dropped,
/// however the request ends, so no path through the code can leave a voice on the disk.
pub trait Decoder: Send + Sync {
    fn decode(&self, raw: &[u8]) -> Result<tempfile::NamedTempFile, String>;
}

/// Something to hand a named sentence to.
pub trait Assistant: Send + Sync {
    fn ask(&self, said: &str) -> serde_json::Value;
}

pub type Log = Arc<dyn Fn(String) + Send + Sync>;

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
    pub keys: Arc<dyn Keys>,
    pub assistant: Option<Arc<dyn Assistant>>,
    pub log: Log,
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

fn refuse(code: StatusCode, why: &str) -> Response {
    json(code, serde_json::json!({ "error": why }))
}

fn text(words: &str) -> Response {
    json(StatusCode::OK, serde_json::json!({ "text": words }))
}

async fn handle(State(app): State<Arc<App>>, req: Request) -> Response {
    let path = req.uri().path().to_string();
    match (req.method(), path.as_str()) {
        (&Method::GET, "/app") => install(&app, req.headers().get(header::HOST).and_then(|h| h.to_str().ok())),
        (&Method::GET, "/erle.apk" | "/saydesk.apk") => download(&app),
        (&Method::POST, "/say" | "/transcribe" | "/type" | "/bobby") => post(app, &path, req).await,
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
    let (parts, body) = req.into_parts();
    let head = |name: &str| parts.headers.get(name).and_then(|v| v.to_str().ok());
    let length = head("content-length").map(|n| n.trim().parse::<u64>());
    // The app from before the rename still says X-Saydesk-Key.
    let key = head("x-erle-key").or(head("x-saydesk-key"));
    let known = length.clone().and_then(Result::ok);
    match door::admit(&app.key, key, head("origin"), head("host"), known, app.max_upload) {
        Entry::Origin => return refuse(StatusCode::FORBIDDEN, "origin"),
        Entry::Key => return refuse(StatusCode::FORBIDDEN, "key"),
        Entry::TooBig => {
            take(body, app.max_upload, false).await;
            return refuse(StatusCode::PAYLOAD_TOO_LARGE, "too big");
        }
        Entry::In => {}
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
    // Everything from here waits on another program: off the threads that answer requests.
    tokio::task::spawn_blocking(move || act(&app, &path, raw))
        .await
        .unwrap_or_else(|_| refuse(StatusCode::INTERNAL_SERVER_ERROR, "failed"))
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
            let wav = match app.decoder.decode(&raw) {
                Ok(wav) => wav,
                Err(why) => {
                    (app.log)(format!("  audio    {}", why.chars().take(140).collect::<String>()));
                    return text("");
                }
            };
            // Read again each time: a name is added the moment it is seen to be wrong, and a
            // correction that waits for a restart waits for the one thing nobody is there to do.
            let names = Table::load(&app.names);
            let typing = path == "/say";
            let said = if typing {
                pipe::say(&*app.ears, &*app.cleaner, &*app.keys, &names, wav.path()).map(|(words, _)| words)
            } else {
                pipe::read(&*app.ears, &*app.cleaner, &names, wav.path())
            };
            drop(wav);
            let said = said.unwrap_or_default();
            (app.log)(format!("  {}    {} in {:.1}s", if typing { "typed" } else { "sent " }, told(app, &said), started.elapsed().as_secs_f32()));
            text(&said)
        }
    }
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

const INSTALL: &str = include_str!("install.html");

fn install(app: &App, host: Option<&str>) -> Response {
    // What the request calls this machine goes into the page, so only what an address is made of.
    let host = host.filter(|h| !h.is_empty() && h.chars().all(|c| c.is_ascii_alphanumeric() || ".:-[]".contains(c))).unwrap_or(&app.here);
    let (size, stamp) = match build(app) {
        Some((bytes, stamp)) => (format!("{:.1}", bytes.len() as f64 / 1e6), stamp),
        None => ("?".to_string(), "none".to_string()),
    };
    let page = INSTALL.replace("__HOST__", host).replace("__SIZE__", &size).replace("__STAMP__", &stamp);
    send(StatusCode::OK, "text/html; charset=utf-8", page)
}
