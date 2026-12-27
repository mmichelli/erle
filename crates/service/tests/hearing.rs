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

/// Which server is followed is one thing here, so one test at a time.
static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

type Heard = Arc<Mutex<Vec<Bytes>>>;

async fn serve(app: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    at
}

/// Something that hears `words` in any recording.
async fn ears(words: &'static str) -> (String, Heard) {
    let heard = Heard::default();
    let kept = heard.clone();
    let listens = post(move |body: Bytes| async move {
        kept.lock().unwrap().push(body);
        json!({"text": words}).to_string()
    });
    (serve(Router::new().route("/hear", listens)).await, heard)
}

/// Leaves out the "um", and nothing else.
struct NoUms;
impl erle_core::pipe::Cleaner for NoUms {
    fn clean(&self, heard: &str) -> Option<String> {
        Some(heard.replace("um ", ""))
    }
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
        cleaner: Arc::new(NoUms), typist: None,
        keys: Arc::new(real::ProcessKeys { typers: Vec::new(), log: log.clone() }),
        assistant: None,
        editor: None,
        house: folder.join("Editor.md"),
        folder: Some(folder.to_path_buf()),
        held: Some(folder.with_extension("held")),
        near: None,
        now: Arc::new(|| "2026-12-27 10:00".to_string()),
        log,
        people: None,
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
    let _one = ONE.lock().await;
    let disk = tempfile::tempdir().unwrap();
    let voice: Vec<u8> = (0..8000u16).flat_map(u16::to_le_bytes).collect();
    let (theirs, heard) = ears("um the lira fell").await;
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
    assert_eq!((code, note().as_str()), (200, "First.\n\nthe lira fell\n"));
    let doc: Value = serde_json::from_str(&doc).unwrap();
    assert_eq!(doc["blocks"][1]["kind"], "repaired");
    // What the recogniser was given is the voice as it was said, and the server kept none of it.
    let given = heard.lock().unwrap()[0].clone();
    assert!(given.windows(voice.len()).any(|part| part == &voice[..]));
    assert_eq!(std::fs::read_to_string(disk.path().join("server/Plan.md")).unwrap(), "First.\n");
    assert_eq!(say(&laptop, "/transcribe", &voice).await, (200, json!({"text": "the lira fell"}).to_string()));

    // A server with no ears, one that is away, and a wrong key: it is not heard, and it says so.
    for (at, key) in [(deaf.as_str(), "right"), ("127.0.0.1:1", "right"), (&server, "wrong"), (&laptop, "right")] {
        follow::set(Some((at.to_string(), key.into())));
        assert_eq!(say(&laptop, INTO, &voice).await.0, 503, "{at} {key}");
    }
    // With ears of its own it goes on when the server is away.
    let (own, _) = ears("by myself").await;
    let other = serve(router(computer(&disk.path().join("other"), &own))).await;
    follow::set(Some(("127.0.0.1:1".into(), "right".into())));
    assert_eq!(say(&other, "/transcribe", &voice).await.1, json!({"text": "by myself"}).to_string());
    follow::set(None);
}

/// Said is not lost: with nothing to hear it, it is held, and lands where it was said to, in the
/// order it was said.
#[tokio::test(flavor = "multi_thread")]
async fn what_nothing_can_hear_yet_is_held_and_lands_when_something_can() {
    let _one = ONE.lock().await;
    let disk = tempfile::tempdir().unwrap();
    // A place for ears, with nobody there yet.
    let free = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = free.local_addr().unwrap();
    drop(free);
    let here = disk.path().join("alone");
    let laptop = serve(router(computer(&here, &at.to_string()))).await;
    std::fs::write(here.join("Plan.md"), "First.\n\nLast.\n").unwrap();
    // Said twice after the first part, and once at the end.
    for into in ["after=0&later=1", "after=0&later=1", "later=1"] {
        assert_eq!(say(&laptop, &format!("/doc/say?name=Plan&{into}"), &[1; 4000]).await, (200, json!({"later": true}).to_string()));
    }
    // Into another one, which is then deleted.
    std::fs::write(here.join("Gone.md"), "Old.\n").unwrap();
    assert_eq!(say(&laptop, "/doc/say?name=Gone&later=1", &[1; 4000]).await.0, 200);
    std::fs::remove_file(here.join("Gone.md")).unwrap();
    // Only when it is asked for: a phone keeps it itself.
    assert_eq!(say(&laptop, "/doc/say?name=Plan", &[1; 4000]).await.0, 503);
    assert!(!format!("{:?}", files(&here)).contains("wav"), "{:?}", files(&here));

    let turn = Arc::new(Mutex::new(0));
    let listens = post(move |_: Bytes| async move {
        let mut turn = turn.lock().unwrap();
        *turn += 1;
        json!({"text": format!("Said {turn}.")}).to_string()
    });
    let ears = tokio::net::TcpListener::bind(at).await.unwrap();
    tokio::spawn(async move { axum::serve(ears, Router::new().route("/hear", listens)).await.unwrap() });
    // Somebody writes at the end meanwhile: it was said before that, and stands before it.
    std::fs::write(here.join("Plan.md"), "First.\n\nLast.\n\nTyped.\n").unwrap();
    let wanted = "First.\n\nSaid 1.\n\nSaid 2.\n\nLast.\n\nSaid 3.\n\nTyped.\n";
    let note = || std::fs::read_to_string(here.join("Plan.md")).unwrap();
    for _ in 0..60 {
        if note() == wanted {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    assert_eq!(note(), wanted);
    // The caret is where it was, and what is said now goes after what landed there.
    assert_eq!(say(&laptop, "/doc/say?name=Plan&after=0&later=1", &[1; 4000]).await.0, 200);
    let after = note();
    assert!(after.starts_with("First.\n\nSaid 1.\n\nSaid 2.\n\nSaid "), "{after}");
    // Made anew first, and then said into.
    let gone = || std::fs::read_to_string(here.join("Gone.md")).unwrap_or_default();
    for _ in 0..60 {
        if gone().starts_with("Said ") {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    assert!(gone().starts_with("Said "), "{}", gone());
}

fn files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(dir).unwrap().flatten().flat_map(|f| if f.path().is_dir() { files(&f.path()) } else { vec![f.path()] }).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_in_which_nothing_changed_is_not_told_of_again_and_every_change_is() {
    let _one = ONE.lock().await;
    let home = tempfile::tempdir().unwrap();
    let at = serve(router(computer(&home.path().join("server"), "nobody"))).await;
    let here = home.path().join("here");
    tokio::task::spawn_blocking(move || {
        let there = home.path().join("server");
        let server = follow::Http::new(&at, "right");
        let mut following = follow::Follow::new(here.clone());
        let read = |name: &str| std::fs::read_to_string(here.join(name)).unwrap_or_default();
        for (name, text) in [("Plan.md", "First.\n"), ("Yard.md", "Dig.\n"), ("Plan.md", "First, and more.\n")] {
            std::fs::write(there.join(name), text).unwrap();
            for _ in 0..3 {
                following.round(&server).unwrap();
            }
            assert_eq!(read(name), text);
        }
        std::fs::remove_file(there.join("Yard.md")).unwrap();
        following.round(&server).unwrap();
        assert!(!here.join("Yard.md").exists());
        // The same question as the program asks it.
        let ask = |state: Value| -> Value {
            let asked = ureq::post(format!("http://{at}/follow/list")).header("X-Erle-Key", "right").send(json!({"state": state}).to_string());
            serde_json::from_str(&asked.unwrap().body_mut().read_to_string().unwrap()).unwrap()
        };
        let all = ask(Value::Null);
        assert!(all["notes"]["Plan"].is_u64() && all["folder"].is_string());
        assert_eq!(ask(all["state"].clone()), json!({"state": all["state"], "same": true}));
        std::fs::write(there.join("New.md"), "New.\n").unwrap();
        assert!(ask(all["state"].clone())["notes"]["New"].is_u64());
    })
    .await
    .unwrap();
}
