//! A computer that follows another hears with it. The recogniser and the cleaner are set up on
//! the server, once, as its editor is. If the server is out of reach, or does not hear, this
//! computer tries its own, if it has them.

use crate::follow::{self, Http};
use crate::App;
use erle_core::pipe::{Cleaner, Recogniser};
use std::path::Path;
use std::sync::Arc;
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
