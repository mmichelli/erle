//! The recogniser is set up on the server, and a computer that follows it hears with it. Tried
//! over real ports, without ffmpeg. A program of its own, because which server a computer
//! follows is one thing for the whole program.

use axum::body::Bytes;
use axum::routing::post;
use axum::Router;
use erle_core::wav;
use erle_service::{follow, real, router, App};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

type Heard = Arc<Mutex<Vec<Bytes>>>;

async fn serve(app: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    at
}

/// Something that hears `words` in any recording, and tidies any words to `tidied`.
async fn ears(words: &'static str, tidied: &'static str) -> (String, Heard) {
    let heard = Heard::default();
    let kept = heard.clone();
    let listens = post(move |body: Bytes| async move {
        kept.lock().unwrap().push(body);
        json!({"text": words}).to_string()
    });
    let tidies = post(move || async move { json!({"response": tidied}).to_string() });
    (serve(Router::new().route("/hear", listens).route("/clean", tidies)).await, heard)
}

fn computer(folder: &std::path::Path, ears: &str) -> Arc<App> {
    std::fs::create_dir_all(folder).unwrap();
    std::fs::write(folder.join("Plan.md"), "First.\n").unwrap();
    let log: erle_service::Log = Arc::new(|_| {});
    Arc::new(App {
        key: "right".into(),
        max_upload: 100_000,
        log_text: false,
        names: folder.join("Style sheet.md"),
        apk: folder.join("none.apk"),
        here: "127.0.0.1".into(),
        decoder: Arc::new(real::Ffmpeg),
        ears: Arc::new(real::HttpEars { url: format!("http://{ears}/hear"), log: log.clone() }),
        cleaner: Arc::new(real::Ollama { url: format!("http://{ears}/clean"), model: String::new(), style: String::new(), log: log.clone() }),
        keys: Arc::new(real::ProcessKeys { typers: Vec::new(), log: log.clone() }),
        assistant: None,
        editor: None,
        house: folder.join("Editor.md"),
        folder: Some(folder.to_path_buf()),
        near: None,
        now: Arc::new(|| "2026-12-27 10:00".to_string()),
        log,
    })
}

async fn say(at: &str, into: &str, voice: &[u8]) -> (u16, String) {
    let (url, body) = (format!("http://{at}{into}"), wav::file(voice));
    tokio::task::spawn_blocking(move || {
        let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
        let mut answer = agent.post(url).header("X-Erle-Key", "right").send(&body[..]).unwrap();
        (answer.status().as_u16(), answer.body_mut().read_to_string().unwrap())
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_computer_that_follows_hears_with_the_server_and_by_itself_when_it_is_away() {
    const INTO: &str = "/doc/say?name=Plan";
    let disk = tempfile::tempdir().unwrap();
    let voice: Vec<u8> = (0..8000u16).flat_map(u16::to_le_bytes).collect();
    let (theirs, heard) = ears("um the lira fell", "The lira fell.").await;
    let server = serve(router(computer(&disk.path().join("server"), &theirs))).await;
    let deaf = serve(router(computer(&disk.path().join("deaf"), "127.0.0.1:1"))).await;
    let here = disk.path().join("laptop");
    let laptop = serve(router(computer(&here, "127.0.0.1:1"))).await;
    let note = || std::fs::read_to_string(here.join("Plan.md")).unwrap();

    // On its own it has no ears, says so, and writes nothing.
    assert_eq!(say(&laptop, INTO, &voice).await.0, 503);
    assert_eq!(note(), "First.\n");

    follow::set(Some((server.clone(), "right".into())));
    let (code, doc) = say(&laptop, INTO, &voice).await;
    assert_eq!((code, note().as_str()), (200, "First.\n\nThe lira fell.\n"));
    let doc: Value = serde_json::from_str(&doc).unwrap();
    assert_eq!(doc["blocks"][1]["kind"], "repaired");
    // What the recogniser was given is the voice as it was said, and the server kept none of it.
    let given = heard.lock().unwrap()[0].clone();
    assert!(given.windows(voice.len()).any(|part| part == &voice[..]));
    assert_eq!(std::fs::read_to_string(disk.path().join("server/Plan.md")).unwrap(), "First.\n");
    assert_eq!(say(&laptop, "/transcribe", &voice).await, (200, json!({"text": "The lira fell."}).to_string()));

    // A server with no ears, one that is away, and a wrong key: it is not heard, and it says so.
    for (at, key) in [(deaf.as_str(), "right"), ("127.0.0.1:1", "right"), (&server, "wrong"), (&laptop, "right")] {
        follow::set(Some((at.to_string(), key.into())));
        assert_eq!(say(&laptop, INTO, &voice).await.0, 503, "{at} {key}");
    }
    // With ears of its own it goes on when the server is away.
    let (own, _) = ears("by myself", "By myself.").await;
    let other = serve(router(computer(&disk.path().join("other"), &own))).await;
    follow::set(Some(("127.0.0.1:1".into(), "right".into())));
    assert_eq!(say(&other, "/transcribe", &voice).await.1, json!({"text": "By myself."}).to_string());
    follow::set(None);
}
