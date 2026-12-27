//! `erle` starts the service. The rest is in `HELP`: who else may use it, said on the computer it
//! runs on and nowhere else.

use erle_service::editors::{Chat, SignedIn};
use erle_service::people::{self, key, Finds, People};
use erle_service::{install, near, real, renewed, tidier, App, Editor, Log};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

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

const HELP: &str = "\
erle                    start the service
erle add                show a code for another of your own devices
erle add Kari           show a code for Kari, who gets a folder of their own here
erle add Kari --svg     the same, but print the code as an SVG picture
erle people             list who you've added
erle remove Kari        lock out all of Kari's devices, but keep their notes
erle key                make a new key for ERLE_KEY
erle mcp                let an assistant like Claude read and write your documents

Scan the code with a phone, or paste the link under it where Erle asks for a web address.
Run it again for each device. You don't need to restart anything.";

/// A setting, from the service's own settings file when nothing else says it: whoever adds
/// somebody is at a prompt, where the service's settings are not.
fn of_the_service(name: &str) -> Option<String> {
    let file = || std::fs::read_to_string(people::settings()?.join("env")).ok();
    setting(name).or_else(|| {
        let line = format!("ERLE_{name}=");
        file()?.lines().find_map(|l| l.trim().strip_prefix(&line)).map(|v| v.trim_matches(['"', '\'']).to_string()).filter(|v| !v.is_empty())
    })
}

/// Where another device reaches the service, or what to do about it.
fn reached() -> Result<String, String> {
    if let Some(url) = of_the_service("URL") {
        return people::named_at(&url).ok_or_else(|| format!("ERLE_URL is {url}. It has to look like https://erle.example, with nothing after the name."));
    }
    let bind = of_the_service("BIND").unwrap_or_else(|| "127.0.0.1".into());
    let port = of_the_service("PORT").unwrap_or_else(|| "8439".into());
    people::reached(&format!("{bind}:{port}")).ok_or_else(|| {
        let file = people::settings().map_or("the settings".into(), |dir| dir.join("env").display().to_string());
        match people::on_a_vpn() {
            Some(ip) => format!("Other devices can't reach Erle yet. Put ERLE_BIND={ip} in {file} and restart it."),
            None => "Other devices can't reach Erle yet, and this computer isn't on a VPN. Tailscale is one you could use.".into(),
        }
    })
}

/// The code as a picture.
fn pictured(code: &[String]) -> String {
    let wide = code.len() + 8;
    let dark: String = code.iter().enumerate().flat_map(|(y, row)| row.bytes().enumerate().filter(|(_, b)| *b == b'#').map(move |(x, _)| format!("M{} {}h1v1h-1z", x + 4, y + 4))).collect();
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0}\" height=\"{0}\" viewBox=\"0 0 {wide} {wide}\" shape-rendering=\"crispEdges\"><path fill=\"#fff\" d=\"M0 0h{wide}v{wide}H0z\"/><path d=\"{dark}\"/></svg>\n", wide * 8)
}

/// The code, two rows to a line, dark on light whatever the terminal's colours are.
fn drawn(code: &[String]) -> String {
    let wide = code.len() + 4;
    let dark = |y: usize, x: usize| (y >= 2 && x >= 2).then(|| code.get(y - 2)?.as_bytes().get(x - 2)).flatten() == Some(&b'#');
    (0..wide).step_by(2).map(|y| {
        let row: String = (0..wide).map(|x| match (dark(y, x), dark(y + 1, x)) { (true, true) => '█', (true, false) => '▀', (false, true) => '▄', _ => ' ' }).collect();
        format!("\x1b[30;107m{row}\x1b[0m\n")
    }).collect()
}

/// `erle add`, `erle remove` and `erle people`.
fn guests(what: &str, mut said: Vec<String>) -> Result<(), String> {
    let people = People::of_this_computer(None).ok_or("Couldn't find your home folder.")?;
    let picture = said.iter().any(|word| word == "--svg");
    said.retain(|word| word != "--svg");
    if let Some(odd) = said.iter().find(|word| word.starts_with('-')) {
        return Err(format!("Erle doesn't know {odd}.\n\n{HELP}"));
    }
    let name = said.join(" ");
    match what {
        "add" => {
            // Before anybody is given a key that leads nowhere.
            let address = reached()?;
            let (key, whose) = if name.is_empty() {
                (of_the_service("KEY").ok_or("There's no key yet. Set ERLE_KEY first.")?, "This is for one of your own devices.".to_string())
            } else {
                let key = key();
                let (name, folder) = people.add(&name, &key)?;
                (key, format!("This is for one of {name}'s devices, and you won't see it again.\nTheir notes: {}", folder.display()))
            };
            let invitation = people::invitation(&address, &key);
            let code = people::code(&invitation);
            if picture {
                print!("{}", pictured(&code));
                eprintln!("{whose}");
            } else {
                // Drawn for somebody at a terminal. A program that asked gets the words.
                if std::io::stdout().is_terminal() {
                    println!("{}", drawn(&code));
                }
                println!("{invitation}\n\n{whose}");
            }
        }
        "remove" => {
            let (name, folder) = people.remove(&name)?;
            println!("{name} is locked out on all their devices.\nTheir notes are still here: {}", folder.display());
        }
        _ => people.names()?.iter().for_each(|name| println!("{name}")),
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let said: Vec<String> = std::env::args().skip(1).collect();
    let done = match said.first().map(String::as_str) {
        None => None,
        Some("key") => {
            println!("{}", key());
            Some(Ok(()))
        }
        // For an assistant, which starts it and speaks to it. It opens no port and needs no key.
        Some("mcp") => Some(erle_mcp::folder(&said[1..], of_the_service("FOLDER")).map(erle_mcp::serve)),
        Some(what @ ("add" | "remove" | "people")) => Some(guests(what, said[1..].to_vec())),
        // An Erle that is here asks this of a new one, before it puts it in.
        Some("try") => Some(install::trial(said.get(1).map_or("", String::as_str))),
        Some("help" | "--help" | "-h") => {
            println!("{HELP}");
            Some(Ok(()))
        }
        // Not taken for a wish to start it.
        Some(other) => Some(Err(format!("{other} means nothing here.\n\n{HELP}"))),
    };
    match done {
        Some(Ok(())) => return Ok(()),
        Some(Err(why)) => {
            eprintln!("{why}");
            std::process::exit(1);
        }
        None => {}
    }
    let Some(secret) = setting("KEY") else {
        eprintln!("ERLE_KEY is not set.\nThis types into your focused window, so it will not start without one.\n  export ERLE_KEY=$(erle key)");
        std::process::exit(NOT_SET_UP);
    };
    let log: Log = Arc::new(|line| println!("{line}"));
    // Whether this only shows that it works: then nothing is fetched.
    let trial = on("TRIAL");
    let updates = std::env::current_exe().ok().filter(|_| !trial).and_then(|program| install::Updates::of_this_computer(&program, on("ATTENDED"), setting, log.clone())).map(Arc::new);
    // The app starts its own service, and a new one with the new app.
    let started = renewed::Started::now().filter(|_| !on("ATTENDED")).map(Arc::new);
    // Started by the laptop app, which holds the other end: it ends when the app does.
    if on("ATTENDED") {
        let updates = updates.clone();
        std::thread::spawn(move || {
            let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
            if let Some(updates) = updates {
                updates.closed();
            }
            std::process::exit(0);
        });
    }
    // Localhost unless told otherwise: reaching it from a phone is a deliberate act.
    let bind = setting("BIND").unwrap_or_else(|| "127.0.0.1".to_string());
    let port: u16 = setting("PORT").and_then(|p| p.parse().ok()).unwrap_or(8439);
    let home = PathBuf::from(std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_else(|_| ".".to_string()));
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
    let cache = near::cache().unwrap_or_else(std::env::temp_dir);
    let cleaner = tidier::Tidier::new(&cache, log.clone());
    // What is typed on this computer is checked on it, also when it follows another.
    let typist = tidier::Model::typing(&cache, log.clone());
    if !trial {
        typist.begin();
    }
    if setting("SERVER").is_none() && !trial {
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
        typist: if trial { None } else { Some(Arc::new(typist)) },
        #[cfg(any(windows, target_os = "macos"))]
        keys: Arc::new(erle_service::native::NativeKeys { log: log.clone() }),
        #[cfg(not(any(windows, target_os = "macos")))]
        keys: Arc::new(real::ProcessKeys {
            typers: setting("TYPERS").unwrap_or_else(|| "wtype,xdotool".to_string()).split(',').map(String::from).collect(),
            log: log.clone(),
        }),
        editor,
        folder: setting("FOLDER").map(PathBuf::from),
        held: people::held(),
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
    let follows = setting("SERVER").filter(|_| app.folder.is_some() && setting("SERVER_KEY").is_some());
    match (&follows, setting("SERVER")) {
        (Some(server), _) => println!("  follows  {server}"),
        (None, Some(_)) => println!("  follows  nobody (ERLE_SERVER needs ERLE_SERVER_KEY and ERLE_FOLDER too)"),
        (None, None) => {}
    }
    match app.editor.as_ref().and_then(|e| e.about().ok()) {
        _ if follows.is_some() => println!("  editor   the server's"),
        Some(about) => println!("  editor   {}. What it is asked to read goes to {}", about.model, about.at),
        None => println!("  editor   off (ERLE_EDITOR_URL and ERLE_EDITOR_MODEL say which)"),
    }
    println!("  keeping  no recording once it is text{}", if app.log_text { " EXCEPT a log of every word (ERLE_LOG_TEXT)" } else { "" });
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
    // Not before it listens: one that cannot start leaves them to the one that is there.
    erle_service::go_on(app.clone());
    if let Some(updates) = updates {
        updates.begin();
    }
    // What is being asked is answered before it ends.
    let is_new = Arc::new(AtomicBool::new(false));
    let (new, tell) = (started.clone(), is_new.clone());
    let ends = async move {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            () = renewed::replaced(new) => tell.store(true, Ordering::SeqCst),
        }
    };
    // A phone that went out of reach in the middle does not hold a new version back: what it was
    // saying is kept there, and sent again.
    let held_up = async {
        while !is_new.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
    };
    tokio::select! {
        served = async { axum::serve(listener, erle_service::router(app)).with_graceful_shutdown(ends).await } => served?,
        () = held_up => {}
    }
    if let Some(started) = started.filter(|_| is_new.load(Ordering::SeqCst)) {
        println!("a new version is here, and takes over");
        return Err(format!("it could not be started: {}", started.take_over()).into());
    }
    println!("\nstopped");
    Ok(())
}
