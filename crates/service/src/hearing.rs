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

/// Together no more than this is held: more than an hour of speech.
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
            if waiting.iter().map(|w| w.raw.len()).sum::<usize>() + raw.len() > MOST {
                return why;
            }
            waiting.push(Waiting { app: app.clone(), query: query.to_string(), after, raw: Arc::new(raw) });
            if waiting.len() == 1 {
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

/// The oldest first, until none is left.
fn until_heard() {
    const SOON: Duration = Duration::from_secs(2);
    let mut pause = SOON;
    loop {
        std::thread::sleep(pause);
        let first = WAITING.lock().unwrap_or_else(PoisonError::into_inner).first().cloned();
        let Some(Waiting { app, query, after, raw }) = first else { return };
        let wait = match say_into(&app, &query, after, &raw, true) {
            Err(why) => why.status() == StatusCode::SERVICE_UNAVAILABLE,
            Ok(Err(Trouble::Folder(_))) => true,
            // Deleted since, or called something else. What was said is not lost with it.
            Ok(Err(Trouble::NotThere)) => {
                let made = anew(&app, &query);
                if made.is_ok() {
                    pause = Duration::ZERO;
                    continue;
                }
                matches!(made, Err(Trouble::Folder(_)))
            }
            Ok(_) => false,
        };
        if wait {
            pause = (pause * 2).clamp(SOON, SOON * 15);
            continue;
        }
        pause = Duration::ZERO;
        let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.remove(0);
        if waiting.is_empty() {
            return;
        }
    }
}
