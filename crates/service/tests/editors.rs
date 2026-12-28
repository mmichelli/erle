//! Any model can read as the editor, and it is set up in one place: the server. Tried over a
//! real port, with a model that answers as the servers of models do. A program of its own,
//! because which server a computer follows is one thing for the whole program.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::Router;
use erle_service::editors::Chat;
use erle_service::{follow, real, router, App, Editor};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const TEXT: &str = "The river is wide. We walk on thursday.";
type Asked = Arc<Mutex<Vec<Value>>>;

async fn serve(app: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    at
}

/// What the model answers is in its name, as this only tries how it is asked.
async fn model(State(asked): State<Asked>, headers: HeaderMap, body: String) -> (StatusCode, String) {
    let ask: Value = serde_json::from_str(&body).unwrap();
    asked.lock().unwrap().push(ask.clone());
    let refuse = |code| (code, json!({"error": {"message": "no"}}).to_string());
    let told = json!({"suggestions": [
        {"sort": "query", "was": "thursday", "offers": ["Friday"], "why": "Which day?"},
        {"sort": "order", "was": "The river is wide.", "offers": ["The river is very wide."], "why": "clearer"},
    ]}).to_string();
    let quick = ask["reasoning_effort"] == "none";
    let one = |sort: &str, was: &str, offer: &str| json!({"suggestions": [{"sort": sort, "was": was, "offers": [offer], "why": ""}]}).to_string();
    let (said, ended) = match ask["model"].as_str().unwrap() {
        _ if headers.get("authorization").is_none_or(|k| k != "Bearer sesame") => return refuse(StatusCode::UNAUTHORIZED),
        "gone" => return refuse(StatusCode::NOT_FOUND),
        "unpaid" => return refuse(StatusCode::PAYMENT_REQUIRED),
        "elsewhere" => return refuse(StatusCode::TEMPORARY_REDIRECT),
        "old" if ask.get("response_format").is_some() => return refuse(StatusCode::BAD_REQUEST),
        "strict" if ask.get("reasoning_effort").is_some() => return refuse(StatusCode::BAD_REQUEST),
        "mover" if quick => (one("move", "The river is wide.", "The river is wide."), "stop"),
        "silent" if quick => (json!({"suggestions": []}).to_string(), "stop"),
        "dreamer" if quick => (one("change", "The sea is wide.", "The sea is big."), "stop"),
        "rambler" if quick => ("What a lovely river!".to_string(), "stop"),
        "chatty" => ("What a lovely river!".to_string(), "stop"),
        "long" => (told, "length"),
        _ => (told, "stop"),
    };
    (StatusCode::OK, json!({"choices": [{"message": {"role": "assistant", "content": said}, "finish_reason": ended}]}).to_string())
}

async fn a_model() -> (String, Asked) {
    let asked = Asked::default();
    (serve(Router::new().route("/v1/chat/completions", post(model)).with_state(asked.clone())).await, asked)
}

struct AsHeard;
impl erle_core::pipe::Cleaner for AsHeard {
    fn clean(&self, _: &str) -> Option<String> {
        None
    }
}

fn app(folder: &std::path::Path, editor: Option<Chat>) -> Arc<App> {
    std::fs::create_dir_all(folder.join("Erle")).unwrap();
    let nowhere = || "http://127.0.0.1:1/".to_string();
    let log: erle_service::Log = Arc::new(|_| {});
    Arc::new(App {
        key: "right".into(),
        max_upload: 10_000,
        log_text: false,
        names: folder.join("Style sheet.md"),
        apk: folder.join("none.apk"),
        here: "127.0.0.1".into(),
        decoder: Arc::new(real::Ffmpeg),
        ears: Arc::new(real::HttpEars { url: nowhere(), log: log.clone() }),
        cleaner: Arc::new(AsHeard), typist: None,
        keys: Arc::new(real::ProcessKeys { typers: Vec::new(), log: log.clone() }),
        assistant: None,
        editor: editor.map(|e| Arc::new(e) as Arc<dyn Editor>),
        house: folder.join("Erle/Editor.md"),
        folder: Some(folder.to_path_buf()),
        held: None,
        near: None,
        now: Arc::new(|| "2026-12-27 10:00".to_string()),
        log,
        people: None,
    })
}

async fn ask(at: &str, path: &str, body: String) -> (u16, Value) {
    let url = format!("http://{at}{path}");
    tokio::task::spawn_blocking(move || {
        let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
        let mut answer = agent.post(url).header("X-Erle-Key", "right").send(body).unwrap();
        (answer.status().as_u16(), answer.body_mut().read_json().unwrap())
    }).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn any_model_reads_and_why_it_could_not_is_said() {
    let (at, asked) = a_model().await;
    let read = |model: &'static str, key: &'static str| {
        let at = at.clone();
        tokio::task::spawn_blocking(move || Chat::new(&at, model, Some(key)).unwrap().read("BRIEF", TEXT, None).map(|said| said.len()))
    };
    assert_eq!(read("good", "sesame").await.unwrap(), Ok(2));
    let first = asked.lock().unwrap()[0].clone();
    assert!(first["messages"][0]["content"].as_str().unwrap().starts_with("BRIEF"));
    assert!(first["messages"][1]["content"].as_str().unwrap().contains(TEXT));
    // One that cannot be held to a shape is asked again without it.
    assert_eq!(read("old", "sesame").await.unwrap(), Ok(2));
    for (model, key, why) in [
        ("good", "wrong", "the AI didn't accept that key"),
        ("gone", "sesame", "gone is not there"),
        ("unpaid", "sesame", "your AI account is out of credit"),
        ("elsewhere", "sesame", "something went wrong with the AI (307)"),
        ("chatty", "sesame", "this AI can't work as an editor. Try another model"),
        ("long", "sesame", "the editor's answer was cut short"),
    ] {
        assert_eq!(read(model, key).await.unwrap(), Err(why.to_string()));
    }
    let nobody = tokio::task::spawn_blocking(|| Chat::new("127.0.0.1:1", "m", None).unwrap().read("", TEXT, None).map(|_| ())).await.unwrap();
    assert_eq!(nobody, Err("out of reach".into()));
}

/// Thinking takes long, so a model nearby is asked to do it only where the quick answer won't do.
#[tokio::test(flavor = "multi_thread")]
async fn it_thinks_only_when_the_quick_answer_is_not_enough() {
    let (at, asked) = a_model().await;
    let efforts = |model: &'static str, request: Option<&'static str>| {
        let (at, asked) = (at.clone(), asked.clone());
        tokio::task::spawn_blocking(move || {
            asked.lock().unwrap().clear();
            let said = Chat::new(&at, model, Some("sesame")).unwrap().read("BRIEF", TEXT, request).map(|said| said.len());
            let asked = asked.lock().unwrap();
            (said, asked.iter().map(|ask| (ask["reasoning_effort"] == "none", ask.get("response_format").is_some())).collect::<Vec<_>>())
        })
    };
    let (quick, thinking) = ((true, true), (false, true));
    for (model, request, said, tries) in [
        ("good", None, 2, vec![quick]),
        ("good", Some("shorter"), 2, vec![quick]),
        ("mover", Some("put it last"), 2, vec![quick, thinking]),
        ("silent", Some("shorter"), 2, vec![quick, thinking]),
        ("dreamer", Some("shorter"), 2, vec![quick, thinking]),
        ("rambler", None, 2, vec![quick, thinking]),
        // Read by itself, a text with nothing wrong in it is the usual thing.
        ("silent", None, 0, vec![quick]),
        // One that does not know the setting is asked without it, and keeps the shape.
        ("strict", None, 2, vec![quick, thinking]),
        ("old", None, 2, vec![quick, thinking, (false, false)]),
    ] {
        assert_eq!(efforts(model, request).await.unwrap(), (Ok(said), tries), "{model} {request:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn it_is_set_up_on_the_server_and_a_computer_that_follows_it_has_it() {
    let (at, asked) = a_model().await;
    let disk = tempfile::tempdir().unwrap();
    let chat = Chat::new(&at, "good", Some("sesame")).unwrap();
    let server = app(&disk.path().join("server"), Some(chat));
    std::fs::write(&server.house, "THE SERVER'S BRIEF").unwrap();
    let bare = serve(router(app(&disk.path().join("bare"), None))).await;
    let server = serve(router(server)).await;
    let laptop = serve(router(app(&disk.path().join("laptop"), None))).await;

    // On its own it has none, and says so.
    assert_eq!(ask(&laptop, "/editor", "{}".into()).await, (200, json!({"editor": null})));
    assert_eq!(ask(&laptop, "/edit", TEXT.into()).await, (503, json!({"error": "no editor", "say": "The AI editor is off"})));
    // One is tried before it is chosen.
    let which = |key: &str| json!({"address": at, "model": "good", "key": key}).to_string();
    assert_eq!(ask(&laptop, "/editor/ask", which("sesame")).await.0, 200);
    assert_eq!(ask(&laptop, "/editor/ask", which("wrong")).await, (502, json!({"error": "the AI didn't accept that key", "say": "The AI didn't accept that key"})));

    follow::set(Some((server.clone(), "right".into())));
    let (_, about) = ask(&laptop, "/editor", "{}".into()).await;
    assert_eq!(about, json!({"editor": {"model": "good", "at": server}}), "the server's own machine is not called this one");
    assert!(!about.to_string().contains("sesame"));
    asked.lock().unwrap().clear();
    let (code, answer) = ask(&laptop, "/edit", TEXT.into()).await;
    assert_eq!((code, answer["suggestions"].as_array().unwrap().len()), (200, 1), "only what is allowed: {answer}");
    let brief = asked.lock().unwrap()[0]["messages"][0]["content"].as_str().unwrap().to_string();
    assert!(brief.contains("THE SERVER'S BRIEF"));

    // What is asked about the text goes the same way, outside the text, with a brief of its own.
    asked.lock().unwrap().clear();
    let request = |marks: Value, note: &str| json!({"text": TEXT, "marks": marks, "note": note}).to_string();
    let (code, answer) = ask(&laptop, "/ask", request(json!([{"start": 29, "end": 37}]), "IT IS ON FRIDAY")).await;
    assert_eq!((code, &answer["suggestions"][1]["offers"][0]), (200, &json!("Friday")), "{answer}");
    let told = asked.lock().unwrap()[0].clone();
    assert!(told["messages"][0]["content"].as_str().unwrap().contains("THE SERVER'S BRIEF"));
    let user = told["messages"][1]["content"].as_str().unwrap();
    assert!(user.rsplit("-----").next().unwrap().contains("IT IS ON FRIDAY"), "{user}");
    assert_eq!(ask(&laptop, "/ask", request(json!([]), " ")).await, (400, json!({"error": "nothing asked", "say": "Mark something or write a question first"})));
    assert_eq!(ask(&laptop, "/ask", "{}".into()).await.0, 400);

    // One that has none has none for those that follow it, and following in a ring ends.
    follow::set(Some((bare, "right".into())));
    assert_eq!(ask(&laptop, "/editor", "{}".into()).await, (200, json!({"editor": null})));
    follow::set(Some((laptop.clone(), "right".into())));
    assert_eq!(ask(&laptop, "/edit", TEXT.into()).await.0, 503);
    follow::set(Some(("127.0.0.1:1".into(), "right".into())));
    assert_eq!(ask(&laptop, "/edit", TEXT.into()).await, (502, json!({"error": "out of reach", "say": "Couldn't connect"})));
    follow::set(None);
}
