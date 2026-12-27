//! `erle` starts the laptop end. `erle key` prints a key to give it. `erle add Kari` gives Kari a
//! key and a folder on it, `erle remove Kari` takes the key back, and `erle people` says who has one.

use base64::Engine;
use erle_service::editors::{Chat, SignedIn};
use erle_service::people::{Finds, People};
use erle_service::{near, real, tidier, App, Editor, Log};
use std::path::PathBuf;
use std::sync::Arc;

/// What it leaves with when it is not set up (no key, no sign-in for the editor): the code for a
/// configuration error, so that whatever started it knows that starting it again will not help.
const NOT_SET_UP: i32 = 78;

/// A setting, under its name from before the rename as well.
fn setting(name: &str) -> Option<String> {
    ["ERLE_", "SAYDESK_"].iter().find_map(|p| std::env::var(format!("{p}{name}")).ok()).filter(|v| !v.is_empty())
}

fn on(name: &str) -> bool {
    setting(name).is_some_and(|v| !matches!(v.as_str(), "0" | "false" | "no"))
}

fn key() -> String {
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).expect("the system has random numbers");
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// Whichever model was chosen to read as the editor. Off unless one was: it is sent the words.
fn editor() -> Result<Option<Arc<dyn Editor>>, String> {
    if setting("EDITOR").is_some() && !on("EDITOR") {
        return Ok(None);
    }
    let model = setting("EDITOR_MODEL");
    if let Some(address) = setting("EDITOR_URL") {
        let model = model.ok_or("ERLE_EDITOR_URL is set, but not which model: ERLE_EDITOR_MODEL")?;
        let chat = Chat::new(&address, &model, setting("EDITOR_KEY").as_deref()).map_err(|why| format!("ERLE_EDITOR_URL: {why}"))?;
        return Ok(Some(Arc::new(chat)));
    }
    if !on("EDITOR") {
        return Ok(None);
    }
    let client = anthropic::Client::from_env()
        .map_err(|why| format!("ERLE_EDITOR is on, but which model it is was not said: ERLE_EDITOR_URL and ERLE_EDITOR_MODEL.\nNor is this machine signed in to the Claude API: {why}"))?;
    let model = model.unwrap_or_else(|| "claude-sonnet-5-6".to_string());
    Ok(Some(Arc::new(SignedIn { client, model, runtime: tokio::runtime::Handle::current() })))
}

/// `erle add`, `erle remove` and `erle people`. The service need not be stopped for any of them.
fn people(what: &str, name: &str) -> Result<(), String> {
    let people = People::of_this_computer(None).ok_or("There is no home folder to keep them in.")?;
    match what {
        "add" => {
            let key = key();
            let (name, folder) = people.add(name, &key)?;
            println!("{key}\n\nThat is {name}'s key. It is not shown again.\nTheir notes: {}", folder.display());
        }
        "remove" => {
            let (name, folder) = people.remove(name)?;
            println!("{name}'s key opens nothing now.\nTheir notes are still here: {}", folder.display());
        }
        _ => people.names()?.iter().for_each(|name| println!("{name}")),
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().nth(1).as_deref() == Some("key") {
        println!("{}", key());
        return Ok(());
    }
    if let Some(what) = std::env::args().nth(1).filter(|what| ["add", "remove", "people"].contains(&what.as_str())) {
        if let Err(why) = people(&what, &std::env::args().skip(2).collect::<Vec<_>>().join(" ")) {
            eprintln!("{why}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let Some(secret) = setting("KEY") else {
        eprintln!("ERLE_KEY is not set.\nThis types into your focused window, so it will not start without one.\n  export ERLE_KEY=$(erle key)");
        std::process::exit(NOT_SET_UP);
    };
    // Started by the laptop app, which holds the other end: it ends when the app does.
    if on("ATTENDED") {
        std::thread::spawn(|| {
            let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
            std::process::exit(0);
        });
    }
    // Localhost unless told otherwise: reaching it from a phone is a deliberate act.
    let bind = setting("BIND").unwrap_or_else(|| "127.0.0.1".to_string());
    let port: u16 = setting("PORT").and_then(|p| p.parse().ok()).unwrap_or(8439);
    let home = PathBuf::from(std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_else(|_| ".".to_string()));
    let log: Log = Arc::new(|line| println!("{line}"));
    let asr = setting("ASR").unwrap_or_else(|| "http://127.0.0.1:8732/v1/audio/transcriptions".to_string());
    let ollama = setting("OLLAMA").unwrap_or_else(|| "http://127.0.0.1:11434/api/generate".to_string());
    let find_model = setting("FIND_MODEL").unwrap_or_else(|| "bge-m3".to_string());
    let finds = near::cache().map(|cache| {
        let (model, log) = (find_model.clone(), log.clone());
        Arc::new(move |folder: PathBuf| {
            let meaning = Box::new(real::OllamaMeaning { url: ollama.clone(), model: model.clone() });
            near::start(near::Near::new(folder, meaning, &model, &cache, log.clone()))
        }) as Finds
    });
    let near = setting("FOLDER").zip(finds.as_ref()).map(|(folder, finds)| finds(folder.into()));
    let assistant = setting("ASSISTANT");
    let editor = editor().unwrap_or_else(|why| {
        eprintln!("{why}");
        std::process::exit(NOT_SET_UP);
    });
    // The ums are taken out here. A computer that follows a server cleans there, and needs its own
    // only if that is out of reach.
    let cleaner = tidier::Tidier::new(&near::cache().unwrap_or_else(std::env::temp_dir), log.clone());
    if setting("SERVER").is_none() {
        cleaner.begin();
    }
    let app = Arc::new(App {
        key: secret,
        max_upload: setting("MAX_UPLOAD").and_then(|n| n.parse().ok()).unwrap_or(8 * 1024 * 1024),
        log_text: on("LOG_TEXT"),
        // The style sheet is a note in the folder when there is a folder, so it can be changed by hand.
        names: setting("NAMES").map(PathBuf::from).unwrap_or_else(|| match setting("FOLDER") {
            Some(folder) => PathBuf::from(folder).join("Style sheet.md"),
            None => home.join(".config/erle/names.txt"),
        }),
        apk: setting("APK").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("apps/android/app/build/outputs/apk/debug/app-debug.apk")),
        here: format!("{bind}:{port}"),
        decoder: Arc::new(real::Ffmpeg),
        ears: Arc::new(real::HttpEars { url: asr.clone(), log: log.clone() }),
        cleaner: Arc::new(cleaner),
        #[cfg(any(windows, target_os = "macos"))]
        keys: Arc::new(erle_service::native::NativeKeys { log: log.clone() }),
        #[cfg(not(any(windows, target_os = "macos")))]
        keys: Arc::new(real::ProcessKeys {
            typers: setting("TYPERS").unwrap_or_else(|| "wtype,xdotool".to_string()).split(',').map(String::from).collect(),
            log: log.clone(),
        }),
        editor,
        folder: setting("FOLDER").map(PathBuf::from),
        near,
        now: Arc::new(erle_service::vault::clock),
        house: setting("EDITOR_BRIEF").map(PathBuf::from).unwrap_or_else(|| match setting("FOLDER") {
            Some(folder) => PathBuf::from(folder).join("Erle/Editor.md"),
            None => home.join(".config/erle/editor.md"),
        }),
        assistant: assistant.clone().map(|url| Arc::new(real::HttpAssistant { url, log: log.clone() }) as Arc<dyn erle_service::Assistant>),
        log,
        people: People::of_this_computer(finds).map(Arc::new),
    });
    // A computer that is not the server keeps its folder the same as the server's.
    if let Some(root) = app.folder.clone() {
        erle_service::follow::set(setting("SERVER").zip(setting("SERVER_KEY")));
        let log = app.log.clone();
        std::thread::spawn(move || erle_service::follow::run(root, log));
    }
    // The first check loads the dictionary and the rules, which takes far longer than any check
    // after it. Do that now, so that it is not the first person to type who waits.
    tokio::task::spawn_blocking(|| erle_core::check::check("Warm.", &erle_core::names::Table::parse("")));
    let listener = tokio::net::TcpListener::bind((bind.as_str(), port)).await.map_err(|e| format!("{bind}:{port} can't be listened on: {e}"))?;
    println!("erle on http://{bind}:{port}");
    println!("  asr      {asr}");
    println!("  find     {find_model}. It keeps numbers about your documents, not words, among your caches");
    match &app.folder {
        Some(folder) => println!("  folder   {}", folder.display()),
        None => println!("  folder   none (ERLE_FOLDER is where your documents are notes)"),
    }
    if let Some(server) = setting("SERVER") {
        println!("  follows  {server}");
    }
    match app.editor.as_ref().and_then(|e| e.about().ok()) {
        _ if setting("SERVER").is_some() => println!("  editor   the server's"),
        Some(about) => println!("  editor   {}. What it is asked to read goes to {}", about.model, about.at),
        None => println!("  editor   off (ERLE_EDITOR_URL and ERLE_EDITOR_MODEL say which)"),
    }
    println!("  keeping  nothing{}", if app.log_text { " EXCEPT a log of every word (ERLE_LOG_TEXT)" } else { "" });
    if bind == "0.0.0.0" || bind == "::" {
        println!("  warning  bound to every interface");
    }
    if bind != "127.0.0.1" && bind != "localhost" {
        println!("  warning  no TLS. Fine inside a VPN, which encrypts it anyway.");
        println!("           Anywhere else this sends your key and your voice in clear.");
    }
    if assistant.is_some_and(|a| a.starts_with("https://")) {
        println!("  warning  the assistant is asked over plain HTTP only; an https address will not answer");
    }
    axum::serve(listener, erle_service::router(app)).with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; }).await?;
    println!("\nstopped");
    Ok(())
}
