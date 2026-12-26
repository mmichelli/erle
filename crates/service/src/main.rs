//! `erle` starts the laptop end. `erle key` prints a key to give it.

use base64::Engine;
use erle_service::{real, App, Log};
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

/// The time for a journal line, in UTC: "2026-12-26 10:55".
fn now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = (secs / 86400, secs % 86400);
    // Days since 1970 to a date: Howard Hinnant's civil_from_days.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", rest / 3600, rest % 3600 / 60)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().nth(1).as_deref() == Some("key") {
        println!("{}", key());
        return Ok(());
    }
    let Some(secret) = setting("KEY") else {
        eprintln!("ERLE_KEY is not set.\nThis types into your focused window, so it will not start without one.\n  export ERLE_KEY=$(erle key)");
        std::process::exit(NOT_SET_UP);
    };
    // Localhost unless told otherwise: reaching it from a phone is a deliberate act.
    let bind = setting("BIND").unwrap_or_else(|| "127.0.0.1".to_string());
    let port: u16 = setting("PORT").and_then(|p| p.parse().ok()).unwrap_or(8439);
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".to_string()));
    let log: Log = Arc::new(|line| println!("{line}"));
    let asr = setting("ASR").unwrap_or_else(|| "http://127.0.0.1:8732/v1/audio/transcriptions".to_string());
    let model = setting("CLEAN_MODEL").unwrap_or_else(|| "hf.co/superwhisper/s1-mini-GGUF:latest".to_string());
    let assistant = setting("ASSISTANT");
    // The editor sends the text it is given to Anthropic. It is off unless it is turned on.
    let editor_model = setting("EDITOR_MODEL").unwrap_or_else(|| "claude-sonnet-5-6".to_string());
    let editor = if on("EDITOR") {
        match anthropic::Client::from_env() {
            Ok(client) => Some(Arc::new(real::ClaudeEditor { client, model: editor_model.clone(), runtime: tokio::runtime::Handle::current() }) as Arc<dyn erle_service::Editor>),
            Err(why) => {
                eprintln!("ERLE_EDITOR is on, but there is no way to sign in to the Claude API: {why}\n  ant auth login   # or set ANTHROPIC_API_KEY");
                std::process::exit(NOT_SET_UP);
            }
        }
    } else {
        None
    };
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
        cleaner: Arc::new(real::Ollama {
            url: setting("OLLAMA").unwrap_or_else(|| "http://127.0.0.1:11434/api/generate".to_string()),
            model: model.clone(),
            style: setting("STYLE").unwrap_or_else(|| "semi-formal".to_string()),
            log: log.clone(),
        }),
        keys: Arc::new(real::ProcessKeys {
            typers: setting("TYPERS").unwrap_or_else(|| "wtype,xdotool".to_string()).split(',').map(String::from).collect(),
            log: log.clone(),
        }),
        editor,
        folder: setting("FOLDER").map(PathBuf::from),
        now: Arc::new(now),
        house: setting("EDITOR_BRIEF").map(PathBuf::from).unwrap_or_else(|| home.join(".config/erle/editor.md")),
        assistant: assistant.clone().map(|url| Arc::new(real::HttpAssistant { url, log: log.clone() }) as Arc<dyn erle_service::Assistant>),
        log,
    });
    // The first check loads the dictionary and the rules, which takes far longer than any check
    // after it. Do that now, so that it is not the first person to type who waits.
    tokio::task::spawn_blocking(|| erle_core::check::check("Warm.", &erle_core::names::Table::parse("")));
    let listener = tokio::net::TcpListener::bind((bind.as_str(), port)).await.map_err(|e| format!("{bind}:{port} can't be listened on: {e}"))?;
    println!("erle on http://{bind}:{port}");
    println!("  asr      {asr}");
    println!("  clean    {model}");
    match &app.folder {
        Some(folder) => println!("  folder   {}", folder.display()),
        None => println!("  folder   none (ERLE_FOLDER is where your documents are notes)"),
    }
    match &app.editor {
        Some(_) => println!("  editor   {editor_model}. Text sent to /edit goes to Anthropic, and nothing else does."),
        None => println!("  editor   off (ERLE_EDITOR=1 turns it on)"),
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
