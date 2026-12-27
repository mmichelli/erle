//! A computer that follows another hears with it. The recogniser and the cleaner are set up on
//! the server, once, as its editor is. If the server is out of reach, or does not hear, this
//! computer tries its own, if it has them.

use crate::follow::{self, Http};
use crate::{asked, json, refuse, say_into, App};
use axum::http::StatusCode;
use axum::response::Response;
use erle_core::pipe::{Cleaner, Recogniser};
use std::path::Path;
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

/// A recording that nothing could hear yet, and where its words go.
struct Waiting {
    app: Arc<App>,
    query: String,
    after: Option<u32>,
    raw: Vec<u8>,
}

/// They are held in memory and never on the disk, so they are gone if the service ends first.
static WAITING: Mutex<Vec<Waiting>> = Mutex::new(Vec::new());

/// Together no more than this is held: more than an hour of speech.
const MOST: usize = 150_000_000;

/// A recording said into a document. With `later=1` it is held if nothing can hear it now, and
/// said into the document once something can.
pub fn say(app: &Arc<App>, query: &str, raw: Vec<u8>) -> Response {
    let after = match asked(query, "after").map(|a| a.parse::<u32>()) {
        Some(Err(_)) => return refuse(StatusCode::BAD_REQUEST, "after"),
        Some(Ok(id)) => Some(id),
        None => None,
    };
    match say_into(app, query, after, &raw) {
        Ok(done) => crate::answer(app, "say", &asked(query, "name").unwrap_or_default(), done),
        Err(why) if why.status() == StatusCode::SERVICE_UNAVAILABLE && app.folder.is_some() && asked(query, "later").as_deref() == Some("1") => {
            let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
            if waiting.iter().map(|w| w.raw.len()).sum::<usize>() + raw.len() > MOST {
                return why;
            }
            waiting.push(Waiting { app: app.clone(), query: query.to_string(), after, raw });
            if waiting.len() == 1 {
                std::thread::spawn(until_heard);
            }
            json(StatusCode::OK, serde_json::json!({"later": true}))
        }
        Err(why) => why,
    }
}

/// The oldest first, until none is left.
fn until_heard() {
    let mut pause = Duration::from_secs(2);
    loop {
        std::thread::sleep(pause);
        let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(Waiting { app, query, after, raw }) = waiting.first().map(|w| Waiting { app: w.app.clone(), query: w.query.clone(), after: w.after, raw: w.raw.clone() }) else { return };
        drop(waiting);
        let said = match say_into(&app, &query, after, &raw) {
            // The part it was to stand after was cut meanwhile: at the end, then.
            Ok(Err(_)) if after.is_some() => say_into(&app, &query, None, &raw),
            said => said,
        };
        if said.as_ref().is_err_and(|why| why.status() == StatusCode::SERVICE_UNAVAILABLE) {
            pause = (pause * 2).min(Duration::from_secs(30));
            continue;
        }
        pause = Duration::from_millis(1);
        waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.remove(0);
        // What was said next into the same place goes after this, not before it.
        if let Ok(Ok(doc)) = said {
            let new = doc.blocks().iter().map(|b| b.id).max();
            let name = asked(&query, "name");
            for next in waiting.iter_mut().filter(|w| Arc::ptr_eq(&w.app, &app) && w.after.is_some() && w.after == after && asked(&w.query, "name") == name) {
                next.after = new;
            }
        }
        if waiting.is_empty() {
            return;
        }
    }
}
