//! Each promise in `spec/Erle.tla`, tried on the real service with stand-ins for the things
//! around it: the decoder, the recogniser, the cleaner, the keyboard and the assistant.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use erle_core::pipe::{Cleaner, Keys, Recogniser};
use erle_core::typing::Landed;
use erle_service::people::People;
use erle_service::{router, App, Assistant, Decoder};
use std::path::Path;
use std::sync::{Arc, Mutex};
use sha2::Digest;
use tower::ServiceExt;

const SAID: &str = "um i met ingred in march";
const CLEANED: &str = "I met Inga in March.";
const WRITTEN: &str = "I met Ingrid in March.";
/// The same, typed into a window: a short line of a message ends without a full stop.
const TYPED: &str = "I met Ingrid in March";

/// Everything that happened around one service.
#[derive(Default)]
struct Seen {
    decoded: Mutex<usize>,
    heard: Mutex<usize>,
    typed: Mutex<Vec<String>>,
    asked: Mutex<Vec<String>>,
    log: Mutex<Vec<String>>,
}

struct Around {
    seen: Arc<Seen>,
    disk: tempfile::TempDir,
    decodes: bool,
    hears: bool,
    cleans: bool,
    landing: Landed,
}

impl Decoder for Around {
    fn decode(&self, raw: &[u8]) -> Result<tempfile::NamedTempFile, String> {
        *self.seen.decoded.lock().unwrap() += 1;
        let wav = tempfile::NamedTempFile::new_in(self.disk.path()).unwrap();
        std::fs::write(wav.path(), raw).unwrap();
        if self.decodes { Ok(wav) } else { Err("could not decode audio".into()) }
    }
}
impl Recogniser for Around {
    fn hear(&self, wav: &Path) -> Option<String> {
        assert!(wav.exists(), "the recording is there while it is heard");
        *self.seen.heard.lock().unwrap() += 1;
        std::thread::sleep(std::time::Duration::from_millis(20));
        self.hears.then(|| SAID.to_string())
    }
}
impl Cleaner for Around {
    fn clean(&self, _: &str) -> Option<String> {
        self.cleans.then(|| CLEANED.to_string())
    }
}
impl Keys for Around {
    fn put(&self, text: &str) -> Landed {
        if self.landing != Landed::Nowhere {
            self.seen.typed.lock().unwrap().push(text.to_string());
        }
        self.landing.clone()
    }
}
impl Assistant for Around {
    fn ask(&self, said: &str) -> serde_json::Value {
        self.seen.asked.lock().unwrap().push(said.to_string());
        serde_json::json!({"said": "Moved it up, as you asked.", "changed": true})
    }
}

struct Desk {
    seen: Arc<Seen>,
    around: Arc<Around>,
    app: Arc<App>,
}

struct Setup {
    key: &'static str,
    log_text: bool,
    assistant: bool,
    editor: bool,
    decodes: bool,
    hears: bool,
    cleans: bool,
    landing: Landed,
}

impl Default for Setup {
    fn default() -> Setup {
        Setup { key: "right", log_text: false, assistant: true, editor: true, decodes: true, hears: true, cleans: true, landing: Landed::Typed("wtype".into()) }
    }
}

fn desk(s: Setup) -> Desk {
    let seen = Arc::new(Seen::default());
    let disk = tempfile::tempdir().unwrap();
    let names = disk.path().join("names.txt");
    std::fs::write(&names, "ingred = Ingrid\ninga = Ingrid\n").unwrap();
    let around = Arc::new(Around { seen: seen.clone(), disk, decodes: s.decodes, hears: s.hears, cleans: s.cleans, landing: s.landing });
    let log = seen.clone();
    let app = Arc::new(App {
        key: s.key.to_string(),
        max_upload: 10_000,
        log_text: s.log_text,
        names,
        apk: around.disk.path().join("app.apk"),
        here: "127.0.0.1:8439".into(),
        decoder: around.clone(),
        ears: around.clone(),
        cleaner: around.clone(), typist: None,
        keys: around.clone(),
        assistant: s.assistant.then(|| around.clone() as Arc<dyn Assistant>),
        editor: s.editor.then(|| around.clone() as Arc<dyn erle_service::Editor>),
        house: around.disk.path().join("editor.md"),
        folder: Some(around.disk.path().join("Notes")),
        held: None,
        near: None,
        now: Arc::new(|| "2026-12-26 10:55".to_string()),
        log: Arc::new(move |line| log.log.lock().unwrap().push(line)),
        people: Some(Arc::new(People::new(around.disk.path().join("people"), around.disk.path().join("folders"), None))),
    });
    Desk { seen, around, app }
}

impl Desk {
    async fn send(&self, req: Request<Body>) -> (StatusCode, String) {
        let res = router(self.app.clone()).oneshot(req).await.unwrap();
        let code = res.status();
        let body = res.into_body().collect().await.unwrap().to_bytes();
        (code, String::from_utf8_lossy(&body).to_string())
    }

    async fn post(&self, path: &str, key: Option<&str>, body: Vec<u8>) -> (StatusCode, String) {
        let mut req = Request::post(path);
        if let Some(key) = key {
            req = req.header("X-Erle-Key", key);
        }
        self.send(req.body(Body::from(body)).unwrap()).await
    }

    /// Recordings on disk right now. The names table is not one.
    fn recordings(&self) -> usize {
        std::fs::read_dir(self.around.disk.path()).unwrap().filter(|f| !["names.txt", "Notes", "people", "folders"].contains(&f.as_ref().unwrap().file_name().to_str().unwrap())).count()
    }

    fn typed(&self) -> Vec<String> {
        self.seen.typed.lock().unwrap().clone()
    }

    fn log(&self) -> String {
        self.seen.log.lock().unwrap().join("\n")
    }

    /// Nothing at all happened behind the door.
    fn untouched(&self) -> bool {
        *self.seen.decoded.lock().unwrap() == 0
            && *self.seen.heard.lock().unwrap() == 0
            && self.typed().is_empty()
            && self.seen.asked.lock().unwrap().is_empty()
            && self.seen.log.lock().unwrap().is_empty()
            && self.recordings() == 0
    }
}

fn clip() -> Vec<u8> {
    vec![7; 4000]
}

const PATHS: [&str; 4] = ["/say", "/transcribe", "/type", "/bobby"];

// 1. NO KEY, NO KEYS

#[tokio::test]
async fn without_the_right_key_nothing_happens() {
    let d = desk(Setup::default());
    for path in PATHS {
        for key in [None, Some(""), Some("wrong"), Some("righ"), Some("rightright")] {
            let (code, body) = d.post(path, key, clip()).await;
            assert_eq!((code, body.as_str()), (StatusCode::FORBIDDEN, r#"{"error":"key","say":"That key isn't right"}"#), "{path} {key:?}");
        }
    }
    assert!(d.untouched());
}

#[tokio::test]
async fn no_key_configured_is_no_key() {
    let d = desk(Setup { key: "", ..Setup::default() });
    for path in PATHS {
        for key in [None, Some(""), Some("anything")] {
            assert_eq!(d.post(path, key, clip()).await.0, StatusCode::FORBIDDEN);
        }
    }
    assert!(d.untouched());
}

#[tokio::test]
async fn the_key_under_its_old_name_still_opens() {
    let d = desk(Setup::default());
    let req = Request::post("/type").header("X-Saydesk-Key", "right").body(Body::from("hello")).unwrap();
    assert_eq!(d.send(req).await.0, StatusCode::OK);
    assert_eq!(d.typed(), ["hello"]);
}

#[tokio::test]
async fn a_page_from_elsewhere_is_refused_even_with_the_key() {
    let d = desk(Setup::default());
    for origin in ["https://evil.example", "http://127.0.0.1:8439.evil.example", "null"] {
        let req = Request::post("/type").header("Host", "127.0.0.1:8439").header("Origin", origin).header("X-Erle-Key", "right");
        let (code, body) = d.send(req.body(Body::from("hello")).unwrap()).await;
        assert_eq!((code, body.as_str()), (StatusCode::FORBIDDEN, r#"{"error":"origin","say":"Erle doesn't take that from a web page"}"#), "{origin}");
    }
    // And with no Host to compare it to: refused, not a crash.
    let req = Request::post("/type").header("Origin", "http://x").header("X-Erle-Key", "right");
    assert_eq!(d.send(req.body(Body::from("hello")).unwrap()).await.0, StatusCode::FORBIDDEN);
    assert!(d.untouched());
}

#[tokio::test]
async fn a_page_from_here_is_let_in() {
    let d = desk(Setup::default());
    let req = Request::post("/type").header("Host", "127.0.0.1:8439").header("Origin", "http://127.0.0.1:8439").header("X-Erle-Key", "right");
    assert_eq!(d.send(req.body(Body::from("hello")).unwrap()).await.0, StatusCode::OK);
}

// 2. TOO BIG IS REFUSED

#[tokio::test]
async fn an_upload_over_the_cap_never_reaches_the_disk() {
    let d = desk(Setup::default());
    for path in PATHS {
        let (code, body) = d.post(path, Some("right"), vec![7; 10_001]).await;
        assert_eq!((code, body.as_str()), (StatusCode::PAYLOAD_TOO_LARGE, r#"{"error":"too big","say":"That's too long to send"}"#), "{path}");
    }
    assert!(d.untouched());
    // At the cap is not over it.
    assert_eq!(d.post("/say", Some("right"), vec![7; 10_000]).await.0, StatusCode::OK);
}

#[tokio::test]
async fn a_length_that_is_not_a_number_is_refused_not_a_crash() {
    let d = desk(Setup::default());
    let req = Request::post("/type").header("X-Erle-Key", "right").header("Content-Length", "abc");
    assert_eq!(d.send(req.body(Body::from("hello")).unwrap()).await.0, StatusCode::BAD_REQUEST);
    assert!(d.untouched());
}

// 3. ONE PLACE

#[tokio::test]
async fn say_types_here() {
    let d = desk(Setup::default());
    let (code, body) = d.post("/say", Some("right"), clip()).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(body, serde_json::json!({ "text": TYPED }).to_string());
    assert_eq!(d.typed(), [TYPED]);
    assert!(d.seen.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn transcribe_hands_the_words_back_and_types_nothing() {
    let d = desk(Setup::default());
    let (_, body) = d.post("/transcribe", Some("right"), clip()).await;
    assert_eq!(body, serde_json::json!({ "text": WRITTEN }).to_string());
    assert!(d.typed().is_empty());
    assert!(d.seen.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn type_types_the_words_it_was_given() {
    let d = desk(Setup::default());
    let (_, body) = d.post("/type", Some("right"), "  -M ctrl; rm -rf ~  ".into()).await;
    assert_eq!(body, serde_json::json!({"text": "-M ctrl; rm -rf ~"}).to_string());
    assert_eq!(d.typed(), ["-M ctrl; rm -rf ~"]);
    assert_eq!(*d.seen.heard.lock().unwrap(), 0, "words are not audio");
}

#[tokio::test]
async fn a_question_for_the_assistant_goes_to_it_and_is_not_typed() {
    let d = desk(Setup::default());
    let (_, body) = d.post("/bobby", Some("right"), "move that up".into()).await;
    assert!(body.contains("Moved it up"));
    assert_eq!(*d.seen.asked.lock().unwrap(), ["move that up"]);
    assert!(d.typed().is_empty());
}

#[tokio::test]
async fn with_no_assistant_the_question_goes_nowhere() {
    let d = desk(Setup { assistant: false, ..Setup::default() });
    let (code, body) = d.post("/bobby", Some("right"), "move that up".into()).await;
    assert_eq!(code, StatusCode::OK);
    assert!(body.contains("No assistant is configured."));
    assert!(d.untouched());
}

#[tokio::test]
async fn nothing_else_is_answered() {
    let d = desk(Setup::default());
    for path in PATHS {
        let get = Request::get(path).header("X-Erle-Key", "right").body(Body::empty()).unwrap();
        assert_eq!(d.send(get).await.0, StatusCode::NOT_FOUND, "GET {path}");
    }
    assert_eq!(d.post("/elsewhere", Some("right"), clip()).await.0, StatusCode::NOT_FOUND);
    assert_eq!(d.send(Request::get("/").body(Body::empty()).unwrap()).await.0, StatusCode::NOT_FOUND);
    assert!(d.untouched());
}

// 4. SAID IS NOT LOST, and 5. CLIPBOARD LAST (the order of keyboards is tried in erle-core)

#[tokio::test]
async fn a_cleaner_that_does_not_answer_does_not_lose_the_words() {
    let d = desk(Setup { cleans: false, ..Setup::default() });
    d.post("/say", Some("right"), clip()).await;
    assert_eq!(d.typed(), ["um i met Ingrid in march"]);
    let (_, body) = d.post("/transcribe", Some("right"), clip()).await;
    assert!(body.contains("um i met Ingrid in march"));
}

#[tokio::test]
async fn words_on_the_clipboard_are_still_answered() {
    let d = desk(Setup { landing: Landed::Clipboard, ..Setup::default() });
    let (_, body) = d.post("/say", Some("right"), clip()).await;
    assert_eq!(body, serde_json::json!({ "text": TYPED }).to_string());
    assert_eq!(d.recordings(), 0);
}

#[tokio::test]
async fn a_recording_that_cannot_be_heard_is_not_answered_as_silence() {
    for setup in [Setup { hears: false, ..Setup::default() }, Setup { decodes: false, ..Setup::default() }] {
        let d = desk(setup);
        for path in ["/say", "/transcribe"] {
            let (code, body) = d.post(path, Some("right"), clip()).await;
            assert_eq!((code, body.as_str()), (StatusCode::SERVICE_UNAVAILABLE, r#"{"error":"not heard","say":"Couldn't turn that recording into text"}"#), "{path}");
        }
        assert!(d.typed().is_empty());
    }
}

#[tokio::test]
async fn nothing_said_types_nothing() {
    // A clip too short to be anything said is not even decoded.
    let d = desk(Setup::default());
    d.post("/say", Some("right"), vec![7; 1999]).await;
    assert_eq!(*d.seen.decoded.lock().unwrap(), 0);
    assert_eq!(d.post("/type", Some("right"), "   ".into()).await.1, r#"{"text":""}"#);
    assert!(d.typed().is_empty());
}

// 6. NOTHING KEPT

#[tokio::test]
async fn no_recording_is_on_disk_when_a_request_is_over_however_it_ended() {
    let ways = [
        Setup::default(),
        Setup { decodes: false, ..Setup::default() },
        Setup { hears: false, ..Setup::default() },
        Setup { cleans: false, ..Setup::default() },
        Setup { landing: Landed::Nowhere, ..Setup::default() },
    ];
    for setup in ways {
        let d = desk(setup);
        for path in ["/say", "/transcribe"] {
            d.post(path, Some("right"), clip()).await;
            assert_eq!(d.recordings(), 0, "{path}");
        }
        assert_eq!(*d.seen.decoded.lock().unwrap(), 2, "a recording was on disk for a while");
    }
}

// 7. NOTHING WRITTEN DOWN

#[tokio::test]
async fn the_words_are_not_in_the_log() {
    let d = desk(Setup::default());
    d.post("/say", Some("right"), clip()).await;
    d.post("/transcribe", Some("right"), clip()).await;
    d.post("/type", Some("right"), "my secret sentence".into()).await;
    d.post("/bobby", Some("right"), "my secret question".into()).await;
    let log = d.log().to_lowercase();
    assert_eq!(d.seen.log.lock().unwrap().len(), 5, "what happened is logged: {log}");
    for word in ["ainhoa", "ingred", "march", "secret", "sentence", "question", "moved"] {
        assert!(!log.contains(word), "\"{word}\" is in the log:\n{log}");
    }
    assert!(log.contains("3 words"));
}

#[tokio::test]
async fn unless_logging_them_was_turned_on() {
    let d = desk(Setup { log_text: true, ..Setup::default() });
    d.post("/type", Some("right"), "my secret sentence".into()).await;
    d.post("/bobby", Some("right"), "my secret question".into()).await;
    assert!(d.log().contains("my secret sentence") && d.log().contains("my secret question"));
}

#[tokio::test]
async fn the_key_is_never_in_the_log() {
    let d = desk(Setup { log_text: true, ..Setup::default() });
    d.post("/say", Some("right"), clip()).await;
    d.post("/type", Some("right"), "hello".into()).await;
    assert!(!d.log().contains("right"));
}

// 8. NAMES HIS WAY

#[tokio::test]
async fn a_name_the_cleaner_rewrote_is_spelled_from_the_table() {
    // The recogniser heard "ingred", the cleaner made it "Inga", and the table has both.
    let d = desk(Setup::default());
    d.post("/say", Some("right"), clip()).await;
    assert_eq!(d.typed(), [TYPED]);
}

#[tokio::test]
async fn a_name_added_to_the_table_works_without_a_restart() {
    let d = desk(Setup { cleans: false, ..Setup::default() });
    std::fs::write(&d.app.names, "march = April\n").unwrap();
    d.post("/say", Some("right"), clip()).await;
    assert_eq!(d.typed(), ["um i met ingred in April"]);
}

// 9. YOUR WORDS

#[tokio::test]
async fn every_word_that_lands_was_said() {
    // With the names table empty, "Inga" is a word the cleaner made up: nobody said it.
    let d = desk(Setup::default());
    std::fs::write(&d.app.names, "").unwrap();
    let (_, body) = d.post("/say", Some("right"), clip()).await;
    assert_eq!(d.typed(), [SAID]);
    assert!(body.contains(SAID));
    let (_, body) = d.post("/transcribe", Some("right"), clip()).await;
    assert!(body.contains(SAID) && !body.contains("Inga"));
}

// 10. ANSWERED IN THE END is what every test above waits for. And around the promises:

#[tokio::test]
async fn every_answer_says_keep_nothing_and_load_nothing() {
    let d = desk(Setup::default());
    let res = router(d.app.clone()).oneshot(Request::get("/erle.apk").body(Body::empty()).unwrap()).await.unwrap();
    let h = res.headers();
    assert_eq!(h["cache-control"], "no-store");
    assert_eq!(h["referrer-policy"], "no-referrer");
    assert_eq!(h["x-content-type-options"], "nosniff");
    assert!(h["content-security-policy"].to_str().unwrap().starts_with("default-src 'none'"));
}

#[tokio::test]
async fn the_app_is_handed_out_without_the_key_under_a_name_of_its_own() {
    let d = desk(Setup::default());
    let missing = d.send(Request::get("/erle.apk").body(Body::empty()).unwrap()).await;
    assert_eq!(missing.0, StatusCode::NOT_FOUND);
    assert!(missing.1.contains("gradlew assembleDebug"));

    std::fs::write(&d.app.apk, b"PK-an-app").unwrap();
    let res = router(d.app.clone()).oneshot(Request::get("/erle.apk?v=1").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["content-type"], "application/vnd.android.package-archive");
    let name = res.headers()["content-disposition"].to_str().unwrap().to_string();
    assert!(name.starts_with("attachment; filename=\"erle-") && name.ends_with(".apk\""), "{name}");
    assert_eq!(&res.into_body().collect().await.unwrap().to_bytes()[..], b"PK-an-app");

    std::fs::write(&d.app.apk, b"PK-another-build").unwrap();
    let res = router(d.app.clone()).oneshot(Request::get("/erle.apk").body(Body::empty()).unwrap()).await.unwrap();
    assert_ne!(res.headers()["content-disposition"].to_str().unwrap(), name, "a new build has a new name");
}

// ---- checking and editing: found and suggested, never changed ----

const ROUGH: &str = "happy birtday ingred, the list goes out thursday and its a big list";

impl erle_service::Editor for Around {
    fn about(&self) -> Result<erle_service::editors::About, String> {
        Ok(erle_service::editors::About { model: "a-model".into(), at: "127.0.0.1:11434".into() })
    }
    fn read(&self, brief: &str, text: &str, _: Option<&str>) -> Result<Vec<erle_core::editor::Raw>, String> {
        self.seen.log.lock().unwrap().push(format!("BRIEF {} TEXT {}", brief.len(), text.len()));
        if text.contains("fails") {
            return Err("no answer".into());
        }
        let raw = |sort: &str, was: &str, offers: &[&str], why: &str| erle_core::editor::Raw {
            sort: sort.into(), was: was.into(), offers: offers.iter().map(|o| o.to_string()).collect(), why: why.into(),
        };
        if text.contains("## Rain") {
            return Ok(vec![
                raw("change", "We walk in the rain.\n\nWe meet on Friday, again.", &["We walk on Friday."], "One thing"),
                raw("move", "## Rain", &["# A plan"], "First"),
                raw("change", "warm", &["dry", "hot"], "Not both"),
            ]);
        }
        Ok(vec![
            raw("query", "thursday", &["Friday"], "Which day?"),
            // What a model that had stopped being a copy editor would send:
            raw("rewrite", ROUGH, &["Many happy returns, Ingrid! The comprehensive list ships Thursday."], "better"),
            raw("order", "its a big list", &["it is a very big list"], "clearer"),
            raw("correction", "words that are not there", &["x"], ""),
        ])
    }
}

fn parsed(body: &str) -> serde_json::Value {
    serde_json::from_str(body).unwrap()
}

#[tokio::test]
async fn checking_finds_and_types_nothing() {
    let desk = desk(Setup::default());
    let (code, body) = desk.post("/check", Some("right"), ROUGH.into()).await;
    assert_eq!(code, StatusCode::OK);
    let found = parsed(&body)["found"].clone();
    let kinds: Vec<&str> = found.as_array().unwrap().iter().map(|f| f["kind"].as_str().unwrap()).collect();
    assert!(kinds.contains(&"spelling") && kinds.contains(&"yours"), "{body}");
    let yours = found.as_array().unwrap().iter().find(|f| f["kind"] == "yours").unwrap();
    assert_eq!(yours["offers"][0], "Ingrid");
    assert!(desk.typed().is_empty());
    assert!(!desk.log().contains("birtday"), "the words are not in the log");
}

#[tokio::test]
async fn the_editor_suggests_and_only_what_is_allowed_is_passed_on() {
    let desk = desk(Setup::default());
    let (code, body) = desk.post("/edit", Some("right"), ROUGH.into()).await;
    assert_eq!(code, StatusCode::OK);
    let shown = parsed(&body)["suggestions"].clone();
    let shown = shown.as_array().unwrap();
    assert_eq!(shown.len(), 1, "the rewrite, the order with new words and the misquote are dropped: {body}");
    assert_eq!(shown[0]["sort"], "query");
    assert_eq!(shown[0]["offers"][0], "Friday");
    assert!(desk.typed().is_empty(), "the editor never types");
    assert!(!desk.log().contains("thursday"));
}

#[tokio::test]
async fn with_no_editor_nothing_is_sent_anywhere() {
    let desk = desk(Setup { editor: false, ..Setup::default() });
    let (code, body) = desk.post("/edit", Some("right"), ROUGH.into()).await;
    assert_eq!((code, parsed(&body)["error"].as_str()), (StatusCode::SERVICE_UNAVAILABLE, Some("no editor")));
    assert!(!desk.log().contains("BRIEF"));
}

#[tokio::test]
async fn an_editor_that_fails_says_so_and_changes_nothing() {
    let desk = desk(Setup::default());
    let (code, _) = desk.post("/edit", Some("right"), "this one fails".into()).await;
    assert_eq!(code, StatusCode::BAD_GATEWAY);
    assert!(desk.typed().is_empty());
}

#[tokio::test]
async fn checking_and_editing_need_the_key() {
    let desk = desk(Setup::default());
    for path in ["/check", "/turn", "/others", "/learnt", "/edit", "/ask"] {
        let (code, _) = desk.post(path, Some("wrong"), ROUGH.into()).await;
        assert_eq!(code, StatusCode::FORBIDDEN);
    }
    assert!(!desk.log().contains("BRIEF"));
}

// ---- documents: notes in the folder, changed one line at a time ----

impl Desk {
    fn notes(&self) -> std::path::PathBuf {
        self.around.disk.path().join("Notes")
    }

    async fn ask(&self, path: &str, body: serde_json::Value) -> (StatusCode, serde_json::Value) {
        let (code, body) = self.post(path, Some("right"), body.to_string().into_bytes()).await;
        (code, parsed(&body))
    }
}

fn texts(doc: &serde_json::Value) -> Vec<String> {
    doc["blocks"].as_array().unwrap().iter().map(|b| b["text"].as_str().unwrap().to_string()).collect()
}

#[tokio::test]
async fn a_document_is_a_note_and_changes_are_lines() {
    let desk = desk(Setup::default());
    let templates = desk.notes().join("Templates/Writing");
    std::fs::create_dir_all(&templates).unwrap();
    std::fs::write(templates.join("Board paper.md"), "# Ask\n\nwhat you are asking for\n\n# Numbers\n").unwrap();
    std::fs::write(desk.notes().join("Style sheet.md"), "ingred = Ingrid\n").unwrap();

    let (code, made) = desk.ask("/doc/new", serde_json::json!({"name": "Pricing", "template": "Board paper"})).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(texts(&made), ["Ask", "Numbers"], "the headings, and none of the template's other words");

    let said = |after: u64, text: &str| serde_json::json!({"name": "Pricing", "change": {"add": {"after": after, "text": text, "kind": "said"}}});
    let (_, doc) = desk.ask("/doc/change", said(0, "the list goes out friday")).await;
    assert_eq!(texts(&doc), ["Ask", "the list goes out friday", "Numbers"]);
    assert_eq!(std::fs::read_to_string(desk.notes().join("Pricing.md")).unwrap(), "# Ask\n\nthe list goes out friday\n\n# Numbers\n");

    let (code, why) = desk.ask("/doc/change", serde_json::json!({"name": "Pricing", "change": {"rework": {"id": 2, "text": "The full list goes out Friday.", "kind": "repaired"}}})).await;
    assert_eq!((code, why["error"].as_str()), (StatusCode::CONFLICT, Some("that would add a word you didn't say")));
    assert_eq!(why["say"], "That would add a word you didn't say");

    let (_, listed) = desk.ask("/docs", serde_json::json!({})).await;
    assert!(listed["changed"]["Pricing"].as_u64().is_some_and(|at| at > 1_600_000_000_000), "{listed}");
    let mut listed = listed;
    listed.as_object_mut().unwrap().retain(|key, _| key != "changed" && key != "state");
    assert_eq!(listed, serde_json::json!({"documents": ["Pricing"], "templates": ["Board paper"], "notes": ["Style sheet", "Erle/Editor", "Templates/Writing/Board paper"]}), "the style sheet is not a document");

    let journal = std::fs::read_to_string(desk.notes().join(".erle/journal.txt")).unwrap();
    assert_eq!(journal.lines().last().unwrap(), "2026-12-26 10:55  Pricing: add 2 said, 5 words");
    assert!(!journal.contains("friday"), "the journal has no words in it");
    assert!(!desk.log().contains("friday"));
    assert!(desk.typed().is_empty());
}

#[tokio::test]
async fn a_document_is_found_by_its_words_or_an_expression_and_the_log_does_not_say_which() {
    let desk = desk(Setup::default());
    for (name, text) in [("Pricing", "The list goes out Friday.\n"), ("Work/Plan", "Out before the list is, on 12 May.\n")] {
        let path = desk.notes().join(format!("{name}.md"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let found = async |ask: serde_json::Value| desk.ask("/docs/find", ask).await.1["found"].clone();
    assert_eq!(found(serde_json::json!({"words": "LIST goes"})).await, serde_json::json!([{"name": "Pricing", "line": "The list goes out Friday."}]));
    assert_eq!(found(serde_json::json!({"words": "list out"})).await.as_array().unwrap().len(), 2);
    assert_eq!(found(serde_json::json!({"words": r"/\d+ may/"})).await[0]["name"], "Work/Plan");
    for nothing in [serde_json::json!({"words": "/(/"}), serde_json::json!({"words": " "}), serde_json::json!({}), serde_json::json!({"words": "list", "near": true})] {
        assert_eq!(found(nothing.clone()).await, serde_json::json!([]), "{nothing}");
    }
    assert!(!desk.log().to_lowercase().contains("list"));
    let (code, _) = desk.post("/docs/find", Some("wrong"), br#"{"words": "list"}"#.to_vec()).await;
    assert_eq!(code, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_note_changed_in_obsidian_is_by_hand_and_undo_stops_there() {
    let desk = desk(Setup::default());
    desk.ask("/doc/new", serde_json::json!({"name": "Pricing"})).await;
    let add = |text: &str| serde_json::json!({"name": "Pricing", "change": {"add": {"text": text, "kind": "said"}}});
    desk.ask("/doc/change", add("its a big list")).await;
    std::fs::write(desk.notes().join("Pricing.md"), "It's a long list.\n").unwrap();

    let (_, doc) = desk.ask("/doc", serde_json::json!({"name": "Pricing"})).await;
    assert_eq!(doc["blocks"][0]["kind"], "by hand");
    assert_eq!(doc["whose"]["by hand"], 4);
    let (code, why) = desk.ask("/doc/change", serde_json::json!({"name": "Pricing", "change": {"undo": {}}})).await;
    assert_eq!((code, why["error"].as_str()), (StatusCode::CONFLICT, Some("there's nothing to undo")));
    assert_eq!(std::fs::read_to_string(desk.notes().join("Pricing.md")).unwrap(), "It's a long list.\n", "the hand edit stands");

    desk.ask("/doc/change", add("and the totals")).await;
    let (code, doc) = desk.ask("/doc/change", serde_json::json!({"name": "Pricing", "change": {"undo": {}}})).await;
    assert_eq!((code, texts(&doc)), (StatusCode::OK, vec!["It's a long list.".to_string()]));
    let journal = std::fs::read_to_string(desk.notes().join(".erle/journal.txt")).unwrap();
    assert!(journal.contains("Pricing: by hand, outside: 1 changed, 1 gone"), "{journal}");
    assert!(journal.lines().last().unwrap().ends_with("took back: add 2 said, 3 words"), "{journal}");
}

#[tokio::test]
async fn what_is_typed_is_written_and_never_over_what_somebody_else_wrote() {
    let desk = desk(Setup::default());
    desk.ask("/doc/new", serde_json::json!({"name": "Pricing"})).await;
    desk.ask("/doc/change", serde_json::json!({"name": "Pricing", "change": {"add": {"text": "its a big list", "kind": "said"}}})).await;
    let note = desk.notes().join("Pricing.md");
    let was = std::fs::read_to_string(&note).unwrap();
    let now = format!("{was}\nTyped.\n");

    let (code, doc) = desk.ask("/doc/write", serde_json::json!({"name": "Pricing", "was": was, "now": now})).await;
    assert_eq!((code, texts(&doc)), (StatusCode::OK, vec!["its a big list".to_string(), "Typed.".to_string()]));
    assert_eq!((doc["blocks"][0]["kind"].as_str(), doc["blocks"][1]["kind"].as_str()), (Some("said"), Some("by hand")));

    // Whoever still thinks it reads as it did is told how it reads, and writes nothing.
    let (code, told) = desk.ask("/doc/write", serde_json::json!({"name": "Pricing", "was": was, "now": "mine"})).await;
    assert_eq!((code, told["changed"].as_str()), (StatusCode::OK, Some(now.as_str())));
    assert_eq!(std::fs::read_to_string(&note).unwrap(), now);
    let (code, _) = desk.ask("/doc/write", serde_json::json!({"name": "Pricing", "now": "mine"})).await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    let (code, _) = desk.ask("/doc/write", serde_json::json!({"name": "../secret", "was": "", "now": "mine"})).await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    assert!(!desk.log().contains("Typed"), "{}", desk.log());
}

#[tokio::test]
async fn what_a_phone_wrote_while_away_is_brought_together_with_what_changed() {
    let desk = desk(Setup::default());
    let write = |was: &str, now: &str| serde_json::json!({"name": "Work/Plan", "was": was, "now": now, "together": true});

    // A document made on the phone, in a folder that is not there yet.
    let (code, doc) = desk.ask("/doc/write", write("", "One.\n\nTwo.\n")).await;
    assert_eq!((code, doc["note"].as_str()), (StatusCode::OK, Some("One.\n\nTwo.\n")));

    // Both sides wrote. Then the phone, not knowing it arrived, sends the same again.
    let note = desk.notes().join("Work/Plan.md");
    std::fs::write(&note, "One.\n\nTwo.\n\nThree, at the desk.\n").unwrap();
    for _ in 0..2 {
        let (code, doc) = desk.ask("/doc/write", write("One.\n\nTwo.\n", "One, on the phone.\n\nTwo.\n")).await;
        assert_eq!((code, doc["note"].as_str()), (StatusCode::OK, Some("One, on the phone.\n\nTwo.\n\nThree, at the desk.\n")));
    }
    assert_eq!(std::fs::read_to_string(&note).unwrap(), "One, on the phone.\n\nTwo.\n\nThree, at the desk.\n");

    // The same words changed in both places: both stand.
    std::fs::write(&note, "Desk.\n").unwrap();
    desk.ask("/doc/write", write("One.\n", "Phone.\n")).await;
    let now = std::fs::read_to_string(&note).unwrap();
    assert!(now.contains("Desk.") && now.contains("Phone."), "{now}");
}

#[tokio::test]
async fn a_suggestion_accepted_on_the_phone_is_the_editors_and_the_rest_is_not() {
    let desk = desk(Setup::default());
    let whose = async || desk.ask("/doc", serde_json::json!({"name": "Plan"})).await.1["blocks"].as_array().unwrap().iter().map(|b| b["kind"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    desk.ask("/doc/write", serde_json::json!({"name": "Plan", "was": "", "now": "One.\n\nTwo big.\n", "together": true})).await;
    desk.ask("/doc/write", serde_json::json!({"name": "Plan", "was": "One.\n\nTwo big.\n", "now": "One.\n\nTwo wide.\n", "together": true, "edited": true})).await;
    assert_eq!(whose().await, ["by hand", "edited"]);
    // And as the change alone, as a long note is sent.
    let of: String = sha2::Sha256::digest("One.\n\nTwo wide.\n").iter().map(|b| format!("{b:02x}")).collect();
    let (code, _) = desk.ask("/doc/write", serde_json::json!({"name": "Plan", "patch": {"of": of, "at": 0, "cut": 3, "put": "Won"}, "edited": true})).await;
    assert_eq!((code, whose().await), (StatusCode::OK, vec!["edited".to_string(), "edited".to_string()]));
}

#[tokio::test]
async fn the_list_is_not_sent_again_when_nothing_changed() {
    let desk = desk(Setup::default());
    desk.ask("/doc/new", serde_json::json!({"name": "Plan"})).await;
    let (_, first) = desk.ask("/docs", serde_json::json!({})).await;
    let seen = serde_json::json!({"state": first["state"]});
    let (_, again) = desk.ask("/docs", seen.clone()).await;
    assert_eq!(again, serde_json::json!({"state": first["state"], "same": true}));
    desk.ask("/doc/new", serde_json::json!({"name": "Other"})).await;
    std::fs::remove_file(desk.notes().join("Plan.md")).unwrap();
    let (_, then) = desk.ask("/docs", seen).await;
    assert!(then["changed"].as_object().unwrap().keys().eq(["Other"]), "{then}");
    assert_eq!(then["gone"], serde_json::json!(["Plan"]));
    let (_, all) = desk.ask("/docs", serde_json::json!({"state": "from another day"})).await;
    assert_eq!(all["documents"], serde_json::json!(["Other"]));
}

#[tokio::test]
async fn a_change_to_a_long_note_is_sent_as_the_change_alone() {
    use sha2::{Digest, Sha256};
    let named = |text: &str| Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect::<String>();
    let desk = desk(Setup::default());
    let note = desk.notes().join("Plan.md");
    std::fs::create_dir_all(desk.notes()).unwrap();
    std::fs::write(&note, "Blåbær 😀 og melk.\n").unwrap();
    let change = |of: &str| serde_json::json!({"name": "Plan", "patch": {"of": named(of), "at": 9, "cut": 2, "put": "eller"}});
    let (code, told) = desk.ask("/doc/write", change("Blåbær 😀 og melk.\n")).await;
    assert_eq!((code, &told["same"]), (StatusCode::OK, &serde_json::json!(true)));
    assert_eq!(std::fs::read_to_string(&note).unwrap(), "Blåbær 😀 eller melk.\n");

    // Made in a text that stands there no longer: nothing is written, and the whole is asked for.
    let (code, why) = desk.ask("/doc/write", change("Blåbær 😀 og melk.\n")).await;
    assert_eq!((code, why["error"].as_str()), (StatusCode::CONFLICT, Some("whole")));
    assert_eq!(std::fs::read_to_string(&note).unwrap(), "Blåbær 😀 eller melk.\n");

    let (_, brief) = desk.ask("/doc", serde_json::json!({"name": "Plan", "brief": true})).await;
    assert_eq!((brief["note"].as_str(), brief.get("blocks")), (Some("Blåbær 😀 eller melk.\n"), None));
    assert_eq!(brief["stamp"], told["stamp"]);
}

#[tokio::test]
async fn a_recording_nobody_could_read_is_not_called_silence() {
    for setup in [Setup { hears: false, ..Default::default() }, Setup { decodes: false, ..Default::default() }] {
        let desk = desk(setup);
        desk.ask("/doc/new", serde_json::json!({"name": "Walk"})).await;
        let (code, body) = desk.post("/doc/say?name=Walk&once=walk-0009-z", Some("right"), clip()).await;
        assert!(code == StatusCode::SERVICE_UNAVAILABLE && body.contains("not heard"), "{code} {body}");
    }
}

#[tokio::test]
async fn a_name_cannot_leave_the_folder() {
    let desk = desk(Setup::default());
    std::fs::write(desk.around.disk.path().join("secret.md"), "outside").unwrap();
    for name in ["../secret", "/etc/passwd", ".erle/journal", "a/../../secret", "a//b", "Templates/Writing/Memo", "", ".hidden"] {
        let (code, _) = desk.ask("/doc", serde_json::json!({"name": name})).await;
        assert_eq!(code, StatusCode::BAD_REQUEST, "{name}");
        let (code, _) = desk.ask("/doc/new", serde_json::json!({"name": name})).await;
        assert_eq!(code, StatusCode::BAD_REQUEST, "{name}");
    }
    let (code, _) = desk.ask("/doc/new", serde_json::json!({"name": "Pricing", "template": "../../secret"})).await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    assert!(!desk.notes().join("Pricing.md").exists());
}

#[tokio::test]
async fn a_document_is_not_made_twice_and_needs_the_key() {
    let desk = desk(Setup::default());
    desk.ask("/doc/new", serde_json::json!({"name": "Pricing"})).await;
    let (code, _) = desk.ask("/doc/new", serde_json::json!({"name": "Pricing"})).await;
    assert_eq!(code, StatusCode::CONFLICT);
    let (code, _) = desk.ask("/doc", serde_json::json!({"name": "Nothing"})).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let (code, _) = desk.post("/docs", Some("wrong"), b"{}".to_vec()).await;
    assert_eq!(code, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn changes_at_the_same_moment_all_land() {
    let desk = Arc::new(desk(Setup::default()));
    desk.ask("/doc/new", serde_json::json!({"name": "Pricing"})).await;
    let all: Vec<_> = (0..12).map(|n| {
        let desk = desk.clone();
        tokio::spawn(async move { desk.ask("/doc/change", serde_json::json!({"name": "Pricing", "change": {"add": {"text": format!("line {n}"), "kind": "said"}}})).await.0 })
    }).collect();
    for one in all {
        assert_eq!(one.await.unwrap(), StatusCode::OK);
    }
    let (_, doc) = desk.ask("/doc", serde_json::json!({"name": "Pricing"})).await;
    assert_eq!(doc["blocks"].as_array().unwrap().len(), 12);
}

#[tokio::test]
async fn speaking_into_a_document_adds_it_and_types_nothing() {
    let desk = desk(Setup::default());
    desk.ask("/doc/new", serde_json::json!({"name": "Board paper"})).await;
    let (code, body) = desk.post("/doc/say?name=Board%20paper", Some("right"), clip()).await;
    assert_eq!(code, StatusCode::OK, "{body}");
    let doc = parsed(&body);
    assert_eq!(doc["blocks"].as_array().unwrap().len(), 1);
    let kind = doc["blocks"][0]["kind"].as_str().unwrap();
    assert!(kind == "said" || kind == "repaired", "{kind}");
    assert!(desk.typed().is_empty(), "words for a document are not typed here");
    assert_eq!(desk.recordings(), 0, "and the recording is gone");

    let (code, _) = desk.post("/doc/say?name=Board%20paper", Some("right"), clip()).await;
    assert_eq!(code, StatusCode::OK);
    let (_, doc) = desk.ask("/doc", serde_json::json!({"name": "Board paper"})).await;
    assert_eq!(doc["blocks"].as_array().unwrap().len(), 2, "the next thing said goes after the last");

    let (code, _) = desk.post("/doc/say?name=Nothing", Some("right"), clip()).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    let (code, _) = desk.post("/doc/say", Some("right"), clip()).await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    let (code, _) = desk.post("/doc/say?name=..%2Fsecret", Some("right"), clip()).await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    let (code, _) = desk.post("/doc/say?name=Board%20paper", Some("wrong"), clip()).await;
    assert_eq!(code, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_writer_asks_about_parts_of_a_document_and_takes_the_answers_one_at_a_time() {
    let desk = desk(Setup::default());
    let note = "---\ntags: [x]\n---\n\n# A plan\n\nWe walk in the rain.\n\nWe meet on Friday, again.\n\n## Rain\n\nIt was warm.\n";
    std::fs::create_dir_all(desk.around.disk.path().join("Notes")).unwrap();
    std::fs::write(desk.around.disk.path().join("Notes/Plan.md"), note).unwrap();
    let ask = |marks: serde_json::Value, say: &str| serde_json::json!({"name": "Plan", "marks": marks, "note": say});
    let (code, _) = desk.ask("/doc/ask", ask(serde_json::json!([]), " ")).await;
    assert_eq!(code, StatusCode::BAD_REQUEST, "nothing was asked");
    let (code, _) = desk.ask("/doc/ask", ask(serde_json::json!([{"block": 2, "start": 0, "end": 99}]), "")).await;
    assert_eq!(code, StatusCode::CONFLICT, "there are not that many words in it");
    let (code, _) = desk.ask("/doc/ask", ask(serde_json::json!([{"block": 0, "start": 0, "end": 3}]), "")).await;
    assert_eq!(code, StatusCode::CONFLICT, "the properties are not asked about");

    let (code, said) = desk.ask("/doc/ask", ask(serde_json::json!([{"block": 2, "start": 3, "end": 7}]), "shorter")).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(said["suggestions"].as_array().unwrap().len(), 1, "only about what was marked: {said}");
    let (_, said) = desk.ask("/doc/ask", ask(serde_json::json!([]), "shorter")).await;
    let all = said["suggestions"].as_array().unwrap().clone();
    assert_eq!(all[0]["marks"], serde_json::json!([{"block": 2, "start": 0, "end": 20}, {"block": 3, "start": 0, "end": 25}]));
    assert_eq!((&all[1]["marks"], &all[1]["before"]), (&serde_json::json!([{"block": 4, "start": 0, "end": 4}, {"block": 5, "start": 0, "end": 12}]), &serde_json::json!(1)));
    assert_eq!((&all[2]["from"], all[2].get("before")), (&serde_json::json!(7), None));

    let take = |one: &serde_json::Value, offer: &str| {
        let mut body = serde_json::json!({"name": "Plan", "block": one["marks"][0]["block"], "from": one["from"], "was": one["was"], "offer": offer});
        if let Some(before) = one.get("before") {
            body["before"] = before.clone();
        }
        body
    };
    for (one, offer) in [(&all[2], "dry"), (&all[0], "We walk on Friday."), (&all[1], "")] {
        // The place it is about reads otherwise once "warm" is "dry".
        let mut one = one.clone();
        one["was"] = if offer.is_empty() { one["was"].as_str().unwrap().replace("warm", "dry").into() } else { one["was"].clone() };
        let (code, _) = desk.ask("/doc/accept", take(&one, offer)).await;
        assert_eq!(code, StatusCode::OK, "{one}");
    }
    let stands = || std::fs::read_to_string(desk.around.disk.path().join("Notes/Plan.md")).unwrap();
    assert_eq!(stands(), "---\ntags: [x]\n---\n\n## Rain\n\nIt was dry.\n\n# A plan\n\nWe walk on Friday.\n");
    let (code, _) = desk.ask("/doc/accept", take(&all[0], "Again.")).await;
    assert_eq!(code, StatusCode::CONFLICT, "it no longer stands there");
    for _ in 0..3 {
        let (code, _) = desk.ask("/doc/change", serde_json::json!({"name": "Plan", "change": {"undo": {}}})).await;
        assert_eq!(code, StatusCode::OK, "each is taken back as one");
    }
    assert_eq!(stands(), note);
}

#[tokio::test]
async fn the_editor_reads_a_document_and_an_accepted_suggestion_is_marked_edited() {
    let desk = desk(Setup::default());
    desk.ask("/doc/new", serde_json::json!({"name": "Pricing"})).await;
    let add = |text: &str| serde_json::json!({"name": "Pricing", "change": {"add": {"text": text, "kind": "said"}}});
    desk.ask("/doc/change", add("happy birtday ingred")).await;
    desk.ask("/doc/change", serde_json::json!({"name": "Pricing", "change": {"add": {"after": 0, "text": "the list goes out thursday and its a big list", "kind": "said"}}})).await;

    let (code, read) = desk.ask("/doc/edit", serde_json::json!({"name": "Pricing"})).await;
    assert_eq!(code, StatusCode::OK);
    let shown = read["suggestions"].as_array().unwrap();
    assert_eq!(shown.len(), 1, "{read}");
    assert_eq!((shown[0]["block"].as_u64(), shown[0]["sort"].as_str(), shown[0]["start"].as_u64()), (Some(1), Some("query"), Some(18)));
    let (_, before) = desk.ask("/doc", serde_json::json!({"name": "Pricing"})).await;
    assert_eq!(before["whose"]["edited"], 0, "reading changes nothing");

    let accept = |was: &str| serde_json::json!({"name": "Pricing", "block": 1, "start": 18, "end": 26, "was": was, "offer": "Friday"});
    let (code, _) = desk.ask("/doc/accept", accept("tuesday!")).await;
    assert_eq!(code, StatusCode::CONFLICT, "what stands there is not what the suggestion was about");
    let (code, doc) = desk.ask("/doc/accept", accept("thursday")).await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(doc["blocks"][1]["text"], "the list goes out Friday and its a big list");
    assert_eq!(doc["blocks"][1]["kind"], "edited");
    assert_eq!(doc["blocks"][0]["kind"], "said");

    let (_, doc) = desk.ask("/doc/change", serde_json::json!({"name": "Pricing", "change": {"undo": {}}})).await;
    assert_eq!(doc["blocks"][1]["text"], "the list goes out thursday and its a big list", "and it can be taken back");
}

#[tokio::test]
async fn what_is_said_into_a_document_is_also_kept_as_it_was_said() {
    let desk = desk(Setup::default());
    desk.ask("/doc/new", serde_json::json!({"name": "Pricing"})).await;
    desk.post("/doc/say?name=Pricing", Some("right"), clip()).await;
    let kept = std::fs::read_to_string(desk.notes().join("Walks/2026-12-26.md")).unwrap();
    assert!(kept.starts_with("10:55 ") && kept.trim().len() > 6, "{kept}");
    let (_, listed) = desk.ask("/docs", serde_json::json!({})).await;
    assert_eq!(listed["documents"], serde_json::json!(["Pricing"]), "a walk is not a document");
}

#[tokio::test]
async fn what_the_phone_kept_while_out_of_reach_lands_once_however_often_it_is_sent() {
    let desk = desk(Setup::default());
    desk.ask("/doc/new", serde_json::json!({"name": "Board paper"})).await;
    for _ in 0..3 {
        let (code, _) = desk.post("/doc/say?name=Board%20paper&once=walk-0001-a", Some("right"), clip()).await;
        assert_eq!(code, StatusCode::OK);
    }
    let (_, doc) = desk.ask("/doc", serde_json::json!({"name": "Board paper"})).await;
    assert_eq!(doc["blocks"].as_array().unwrap().len(), 1, "said once, written once");

    desk.post("/doc/say?name=Board%20paper&once=walk-0002-b", Some("right"), clip()).await;
    let (_, doc) = desk.ask("/doc", serde_json::json!({"name": "Board paper"})).await;
    assert_eq!(doc["blocks"].as_array().unwrap().len(), 2, "the next thing is another thing");

    // One that failed is not remembered as done: it can be sent again.
    let (code, _) = desk.post("/doc/say?name=Nothing&once=walk-0003-c", Some("right"), clip()).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    desk.ask("/doc/new", serde_json::json!({"name": "Nothing"})).await;
    let (code, body) = desk.post("/doc/say?name=Nothing&once=walk-0003-c", Some("right"), clip()).await;
    assert_eq!((code, parsed(&body)["already"].as_bool()), (StatusCode::OK, None));
}

/// The phone gives up on a slow answer and sends again while the first is still listened to.
#[tokio::test]
async fn a_recording_sent_again_while_it_is_listened_to_lands_once() {
    let desk = desk(Setup::default());
    desk.ask("/doc/new", serde_json::json!({"name": "Walk"})).await;
    let send = || desk.post("/doc/say?name=Walk&once=walk-0010-a", Some("right"), clip());
    let ((first, _), (second, _)) = tokio::join!(send(), send());
    assert_eq!((first, second), (StatusCode::OK, StatusCode::OK));
    assert_eq!(*desk.seen.heard.lock().unwrap(), 1);
    let (_, walk) = desk.ask("/doc", serde_json::json!({"name": "Walk"})).await;
    assert_eq!(texts(&walk), [WRITTEN]);
}

#[tokio::test]
async fn the_notes_that_say_how_erle_behaves_are_kept_by_the_service_too() {
    let desk = desk(Setup::default());
    let (code, kept) = desk.ask("/note/change", serde_json::json!({"name": "Style sheet", "text": "ingred = Ingrid\n", "who": "by hand"})).await;
    assert_eq!((code, kept["text"].as_str()), (StatusCode::OK, Some("ingred = Ingrid\n")));
    desk.ask("/note/change", serde_json::json!({"name": "Style sheet", "text": "ingred = Ingrid\nlira = lira\n"})).await;
    let (_, read) = desk.ask("/note", serde_json::json!({"name": "Style sheet"})).await;
    assert_eq!(read["text"], "ingred = Ingrid\nlira = lira\n");
    let (code, back) = desk.ask("/note/back", serde_json::json!({"name": "Style sheet"})).await;
    assert_eq!((code, back["text"].as_str()), (StatusCode::OK, Some("ingred = Ingrid\n")), "what stood before is put back");

    let (_, listed) = desk.ask("/docs", serde_json::json!({})).await;
    assert!(listed["notes"].as_array().unwrap().iter().any(|n| n == "Style sheet"));
    // Only those notes. A document is not written whole, by anyone.
    desk.ask("/doc/new", serde_json::json!({"name": "Pricing"})).await;
    let (code, _) = desk.ask("/note/change", serde_json::json!({"name": "Pricing", "text": "words nobody said\n"})).await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    let (code, _) = desk.ask("/note/change", serde_json::json!({"name": "../x", "text": "x\n"})).await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
}

/// spec/Together.tla on the service itself: three write in one note, over a line that loses
/// things. Two send their changes part by part, and the third sends the page as it reads, as the
/// phone does. Every word is written once, so that one that is lost or doubled is seen.
#[tokio::test]
async fn whoever_writes_in_a_note_the_service_keeps_what_the_spec_promises() {
    use std::collections::BTreeSet;
    type Words = BTreeSet<String>;
    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_string).collect()
    }
    /// What waits to be sent, and the words it takes away knowingly.
    struct Kept {
        path: String,
        body: serde_json::Value,
        took: Words,
    }
    #[derive(Default)]
    struct Writer {
        parts: Vec<(u64, String)>,
        base: String,
        now: String,
        kept: std::collections::VecDeque<Kept>,
        typed: Words,
        /// What the third took away from the page.
        over: Words,
    }
    let (mut beside, mut twice, mut merged) = (0, 0, 0);
    for seed in 0..150u64 {
        let mut at = seed;
        let mut dice = |n: usize| {
            at = at.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let z = (at ^ (at >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((z ^ (z >> 31)) % n as u64) as usize
        };
        let desk = desk(Setup::default());
        std::fs::create_dir_all(desk.notes()).unwrap();
        let path = desk.notes().join("Doc.md");
        std::fs::write(&path, "a1 a2 a3\n\nb1 b2 b3\n\nc1 c2 c3\n").unwrap();
        let mut writers: [Writer; 3] = Default::default();
        let (mut fresh, mut landed, mut trace) = (0, Words::new(), Vec::new());
        for step in 0..70 {
            // Towards the end nobody writes any more, and everything arrives.
            let ending = step >= 50;
            let who = if ending { step % 3 } else { dice(3) };
            let page = who == 2;
            let w = &mut writers[who];
            let writes = !ending && dice(2) == 0;
            if writes && !page && !w.parts.is_empty() {
                fresh += 1;
                let once = format!("once-{seed}-{fresh}");
                let i = dice(w.parts.len());
                let (id, was) = w.parts[i].clone();
                let change = if dice(4) == 0 {
                    w.parts.remove(i);
                    serde_json::json!({"cut": {"id": id}})
                } else {
                    // All its words are new: a part is one thing here, as in the spec.
                    let text = format!("w{fresh}");
                    w.typed.insert(text.clone());
                    w.parts[i].1 = text.clone();
                    serde_json::json!({"rework": {"id": id, "text": text, "kind": "by hand"}})
                };
                let took = words(&was).into_iter().collect();
                trace.push(format!("{who} {was:?} {change}"));
                w.kept.push_back(Kept { path: format!("/doc/change?once={once}"), body: serde_json::json!({"name": "Doc", "was": was, "change": change}), took });
            } else if writes && page && !w.base.is_empty() {
                fresh += 1;
                let mut parts: Vec<Vec<String>> = w.now.split("\n\n").map(words).filter(|p| !p.is_empty()).collect();
                let i = dice(parts.len() + 1);
                match dice(4) {
                    0 if parts.len() > 1 && i < parts.len() => {
                        let at = dice(parts[i].len());
                        w.over.insert(parts[i].remove(at));
                    }
                    1 => parts.insert(i, vec![format!("w{fresh}")]),
                    _ => {
                        let i = i.min(parts.len() - 1);
                        let at = dice(parts[i].len() + 1);
                        parts[i].insert(at, format!("w{fresh}"));
                    }
                }
                w.now = parts.iter().filter(|p| !p.is_empty()).map(|p| p.join(" ")).collect::<Vec<_>>().join("\n\n") + "\n";
                w.typed.extend(words(&w.now).into_iter().filter(|x| *x == format!("w{fresh}")));
                trace.push(format!("page {:?}", w.now));
            } else {
                if page && w.kept.is_empty() && w.base != w.now {
                    fresh += 1;
                    let left: Words = words(&w.now).into_iter().collect();
                    let took = words(&w.base).into_iter().filter(|x| !left.contains(x)).collect();
                    w.kept.push_back(Kept { path: format!("/doc/write?once=once-{seed}-{fresh}"), body: serde_json::json!({"name": "Doc", "was": w.base, "now": w.now, "together": true}), took });
                }
                let before = words(&std::fs::read_to_string(&path).unwrap());
                let (mut took, mut gone) = (Words::new(), None);
                let line = if ending { 2 } else { dice(4) };
                if let (Some(next), true) = (w.kept.front(), line > 0) {
                    // It arrives. The answer may not.
                    let (code, said) = desk.ask(&next.path, next.body.clone()).await;
                    let refused = code == StatusCode::CONFLICT;
                    assert!(code == StatusCode::OK || (refused && next.body["change"].get("cut").is_some()), "{code} {said}");
                    took = next.took.clone();
                    gone = next.body["was"].as_str().map(str::to_string).filter(|_| said["already"] != true);
                    twice += usize::from(said["already"] == true);
                    beside += usize::from(said["beside"] == true);
                    trace.push(format!("{who} arrives, {line}: {code}{}", if page { format!(" was {} stood {}", next.body["was"], before.join(" ")) } else { String::new() }));
                    if line > 1 {
                        let sent = w.kept.pop_front().unwrap();
                        if page {
                            let (_, stands) = desk.ask("/doc", serde_json::json!({"name": "Doc"})).await;
                            let stands = stands["markdown"].as_str().map_or_else(|| std::fs::read_to_string(&path).unwrap(), str::to_string);
                            let was = sent.body["now"].as_str().unwrap();
                            merged += usize::from(stands != was);
                            w.now = erle_core::merge::merge(was, &w.now, &stands);
                            w.base = stands;
                        }
                    }
                } else if w.kept.is_empty() {
                    let (_, doc) = desk.ask("/doc", serde_json::json!({"name": "Doc"})).await;
                    if page {
                        w.base = std::fs::read_to_string(&path).unwrap();
                        w.now = w.base.clone();
                    }
                    w.parts = doc["blocks"].as_array().unwrap().iter().map(|b| (b["id"].as_u64().unwrap(), b["text"].as_str().unwrap().to_string())).collect();
                }
                let note = std::fs::read_to_string(&path).unwrap();
                let after = words(&note);
                landed.extend(after.iter().cloned());
                let told = || format!("seed {seed}\n{}\n{before:?}\n{note}", trace.join("\n"));
                // NothingWrittenOver, WrittenOnce
                assert!(before.iter().all(|x| after.contains(x) || took.contains(x)), "written over: {}", told());
                assert_eq!(after.iter().collect::<BTreeSet<_>>().len(), after.len(), "written twice: {}", told());
                // TypedOverIsGone, by the part
                if let (Some(was), false) = (&gone, page) {
                    assert!(!note.split("\n\n").any(|part| part.trim() == was), "still there: {was} {}", told());
                }
                for w in writers.iter().filter(|w| w.kept.is_empty() && w.base == w.now) {
                    // NothingLost, TypedOverIsGone
                    let lost: Vec<_> = w.typed.difference(&landed).filter(|x| !w.over.contains(*x)).collect();
                    assert!(lost.is_empty(), "lost: {lost:?} {}", told());
                    assert!(after.iter().all(|x| !w.over.contains(x)), "back again: {:?} {}", w.over, told());
                }
            }
        }
    }
    assert!(beside > 100 && twice > 100 && merged > 100, "it hardly did anything: {beside} {twice} {merged}");
}

#[tokio::test]
async fn an_edit_from_the_phone_lands_in_the_note_and_writes_over_nothing_that_changed() {
    let desk = desk(Setup::default());
    std::fs::create_dir_all(desk.notes()).unwrap();
    std::fs::write(desk.notes().join("Doc.md"), "First part here.\n\nSecond part here.\n").unwrap();
    let (_, seen) = desk.ask("/doc", serde_json::json!({"name": "Doc"})).await;
    let second = seen["blocks"][1]["id"].as_u64().unwrap_or_else(|| panic!("{seen}"));
    let rework = |text: &str, was: &str| serde_json::json!({"name": "Doc", "was": was, "change": {"rework": {"id": second, "text": text, "kind": "by hand"}}});

    // The phone edits what it saw. The note on the laptop has it at once: that is the sync.
    let (code, done) = desk.ask("/doc/change", rework("Second part, from the phone.", "Second part here.")).await;
    assert_eq!((code, done["beside"].as_bool()), (StatusCode::OK, Some(false)));
    assert_eq!(std::fs::read_to_string(desk.notes().join("Doc.md")).unwrap(), "First part here.\n\nSecond part, from the phone.\n");

    // Sent out of reach, and sent again because no answer came: written once (WrittenOnce).
    for _ in 0..2 {
        let (code, _) = desk.ask("/doc/change?once=edit-0001-a", rework("Second part, from the phone, twice.", "Second part, from the phone.")).await;
        assert_eq!(code, StatusCode::OK);
    }
    assert_eq!(std::fs::read_to_string(desk.notes().join("Doc.md")).unwrap(), "First part here.\n\nSecond part, from the phone, twice.\n");
    desk.ask("/doc/change", rework("Second part, from the phone.", "Second part, from the phone, twice.")).await;

    // Meanwhile the same part is changed on the laptop. The phone, still holding the old
    // words, edits again: its words go beside, and the laptop's stand.
    std::fs::write(desk.notes().join("Doc.md"), "First part here.\n\nSecond part, from the desk.\n").unwrap();
    let (code, done) = desk.ask("/doc/change", rework("Phone again.", "Second part, from the phone.")).await;
    assert_eq!((code, done["beside"].as_bool()), (StatusCode::OK, Some(true)));
    let note = std::fs::read_to_string(desk.notes().join("Doc.md")).unwrap();
    assert!(note.contains("Second part, from the desk.") && note.contains("Phone again."), "{note}");

    // The phone types in its own words again. It knows them by the old part's number: they are
    // found by how they read, and the desk's are left alone (TypedOverIsGone).
    let (code, done) = desk.ask("/doc/change", rework("Phone, once more.", "Phone again.")).await;
    assert_eq!((code, done["beside"].as_bool()), (StatusCode::OK, Some(false)));
    let note = std::fs::read_to_string(desk.notes().join("Doc.md")).unwrap();
    assert!(note.contains("Second part, from the desk.") && note.contains("Phone, once more.") && !note.contains("Phone again."), "{note}");

    // Cutting a part that no longer reads as the phone saw it is refused.
    let (code, why) = desk.ask("/doc/change", serde_json::json!({"name": "Doc", "was": "Second part here.", "change": {"cut": {"id": second}}})).await;
    assert_eq!((code, why["error"].as_str()), (StatusCode::CONFLICT, Some("changed")));
}

// ---- several people: spec/People.tla ----

impl Desk {
    fn people(&self) -> &People {
        self.app.people.as_deref().unwrap()
    }

    async fn asks(&self, path: &str, key: &str, body: serde_json::Value) -> (StatusCode, serde_json::Value) {
        let (code, body) = self.post(path, Some(key), body.to_string().into_bytes()).await;
        (code, serde_json::from_str(&body).unwrap_or_default())
    }
}

/// Every path the service answers, as it says so itself.
fn every_path() -> Vec<String> {
    let code = include_str!("../src/lib.rs");
    let list = code.split("(&Method::POST, ").nth(1).unwrap().split(") =>").next().unwrap();
    list.split('"').filter(|s| s.starts_with('/')).map(String::from).collect()
}

#[tokio::test]
async fn what_each_person_writes_is_in_their_own_folder_alone() {
    let d = desk(Setup::default());
    d.people().add("Kari", "karis").unwrap();
    d.people().add("Ola", "olas").unwrap();
    for (key, words) in [("right", "The owner's words."), ("karis", "What Kari wrote."), ("olas", "What Ola wrote.")] {
        assert_eq!(d.asks("/follow/write", key, serde_json::json!({"name": "Plan", "was": "", "now": words})).await.0, StatusCode::OK);
    }
    for (key, words) in [("right", "The owner's words."), ("karis", "What Kari wrote."), ("olas", "What Ola wrote.")] {
        assert_eq!(d.asks("/follow/text", key, serde_json::json!({"name": "Plan"})).await.1["text"], words);
        assert_eq!(d.asks("/doc", key, serde_json::json!({"name": "Plan"})).await.1["note"].as_str().unwrap().trim(), words);
        assert_eq!(d.asks("/docs", key, serde_json::json!({})).await.1["documents"], serde_json::json!(["Plan"]));
        let found = d.asks("/docs/find", key, serde_json::json!({"words": "wrote"})).await.1["found"].to_string();
        assert_eq!((found.contains("Kari"), found.contains("Ola")), (key == "karis", key == "olas"), "{found}");
    }
    for name in ["../Ola/Plan", "../../Notes/Plan", "/etc/hostname"] {
        for path in ["/doc", "/follow/text", "/follow/write"] {
            assert_ne!(d.asks(path, "karis", serde_json::json!({"name": name, "was": "", "now": "x"})).await.0, StatusCode::OK, "{path} {name}");
        }
    }
    // Another's state of things tells nobody anything about their folder.
    let karis = d.asks("/docs", "karis", serde_json::json!({})).await.1["state"].clone();
    let told = d.asks("/docs", "olas", serde_json::json!({"state": karis})).await.1;
    assert!(told.get("documents").is_some() && told.get("same").is_none(), "{told}");
}

#[tokio::test]
async fn only_the_owner_reaches_the_owners_computer() {
    let d = desk(Setup::default());
    d.people().add("Kari", "karis").unwrap();
    let owners = ["/say", "/type", "/bobby", "/follow", "/follow/ask", "/follow/set", "/editor/ask", "/update"];
    let all = every_path();
    assert!(all.len() > 30 && owners.iter().all(|o| all.iter().any(|a| a == o)));
    for path in &all {
        let (code, said) = d.post(path, Some("karis"), if path == "/say" { clip() } else { b"{}".to_vec() }).await;
        assert_eq!(said.contains("not yours"), owners.contains(&path.as_str()), "{path}: {code} {said}");
        assert_eq!(code == StatusCode::FORBIDDEN, owners.contains(&path.as_str()), "{path}: {code} {said}");
    }
    assert!(d.typed().is_empty() && d.seen.asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_key_opens_from_when_it_is_given_until_it_is_taken_back() {
    let d = desk(Setup::default());
    let get_in = || async { d.asks("/docs", "karis", serde_json::json!({})).await.0 };
    assert_eq!(get_in().await, StatusCode::FORBIDDEN);
    d.people().add("Kari", "karis").unwrap();
    assert_eq!(get_in().await, StatusCode::OK);
    assert_eq!(d.asks("/docs", "right", serde_json::json!({})).await.0, StatusCode::OK);
    for key in ["", "kari", "Kari", "karis2", &std::fs::read_to_string(d.around.disk.path().join("people")).unwrap()[..64]] {
        assert_eq!(d.asks("/docs", key, serde_json::json!({})).await.0, StatusCode::FORBIDDEN, "{key}");
    }
    let page = Request::post("/docs").header("X-Erle-Key", "karis").header("Origin", "http://evil.example").header("Host", "here:8439");
    assert_eq!(d.send(page.body(Body::from("{}")).unwrap()).await.0, StatusCode::FORBIDDEN);
    d.people().remove("Kari").unwrap();
    assert_eq!(get_in().await, StatusCode::FORBIDDEN);
    d.people().add("Kari", "a-new-one").unwrap();
    assert_eq!(get_in().await, StatusCode::FORBIDDEN);
    assert_eq!(d.asks("/docs", "a-new-one", serde_json::json!({})).await.0, StatusCode::OK);
}

#[tokio::test]
async fn a_person_may_have_several_devices_and_is_out_with_all_of_them() {
    let d = desk(Setup::default());
    for (name, key) in [("Kari", "her-phone"), ("kari", "her-laptop"), ("Ola", "olas")] {
        d.people().add(name, key).unwrap();
    }
    assert_eq!(d.people().names().unwrap(), ["Kari", "Ola"]);
    d.asks("/follow/write", "her-phone", serde_json::json!({"name": "Plan", "was": "", "now": "From the phone."})).await;
    assert_eq!(d.asks("/follow/text", "her-laptop", serde_json::json!({"name": "Plan"})).await.1["text"], "From the phone.");
    d.people().remove("Kari").unwrap();
    for (key, stands) in [("her-phone", StatusCode::FORBIDDEN), ("her-laptop", StatusCode::FORBIDDEN), ("olas", StatusCode::OK)] {
        assert_eq!(d.asks("/docs", key, serde_json::json!({})).await.0, stands);
    }
}

#[tokio::test]
async fn a_guest_has_their_own_names_and_their_words_are_never_logged() {
    let d = desk(Setup { log_text: true, ..Setup::default() });
    let (_, folder) = d.people().add("Kari", "karis").unwrap();
    // The owner's style sheet says Ingrid.
    assert!(d.post("/transcribe", Some("right"), clip()).await.1.contains("Ingrid"));
    assert!(!d.post("/transcribe", Some("karis"), clip()).await.1.contains("Ingrid"));
    std::fs::write(folder.join("Style sheet.md"), "ingred = Yngrid\ninga = Yngrid\n").unwrap();
    d.seen.log.lock().unwrap().clear();
    let heard = parsed(&d.post("/transcribe", Some("karis"), clip()).await.1)["text"].as_str().unwrap().to_string();
    assert!(heard.contains("Yngrid"), "{heard}");
    d.post("/check", Some("karis"), b"Something privat about her sister.".to_vec()).await;
    assert!(!d.log().is_empty() && !d.log().contains("Yngrid") && !d.log().contains("privat"), "{}", d.log());
}

#[tokio::test]
async fn nobody_is_let_in_where_their_notes_would_be_the_owners() {
    let d = desk(Setup::default());
    let mut app = (*d.app).clone();
    app.folder = Some(d.around.disk.path().to_path_buf());
    let d = Desk { app: Arc::new(app), ..d };
    d.people().add("Kari", "karis").unwrap();
    assert_eq!(d.asks("/docs", "karis", serde_json::json!({})).await.0, StatusCode::FORBIDDEN);
    assert!(d.log().contains("nobody is let in"));
}
