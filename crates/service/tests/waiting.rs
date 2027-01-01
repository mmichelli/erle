//! What nothing could hear yet is on the disk until it is text, and is still there when the
//! service starts again. Tried on the program itself, which is killed, in a home of its own.

use axum::body::Bytes;
use axum::http::StatusCode;
use axum::routing::post;
use axum::Router;
use erle_core::wav;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

struct Home {
    dir: tempfile::TempDir,
    /// Whether anything can hear, and where that is.
    can: Arc<AtomicBool>,
    ears: String,
}

struct Running(Child, String);
impl Drop for Running {
    /// Killed, with no time to put anything away.
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A recording of number `n`.
fn voice(n: u8) -> Vec<u8> {
    wav::file(&vec![n; 4000])
}

impl Home {
    async fn new() -> Home {
        let can = Arc::new(AtomicBool::new(false));
        let hears = can.clone();
        let listens = post(move |body: Bytes| async move {
            let n = body.windows(400).find(|w| w[0] != 0 && w.iter().all(|b| *b == w[0])).map_or(0, |w| w[0]);
            // Number 9 is silence.
            let said = if n == 9 { String::new() } else { format!("Said number {n}.") };
            if hears.load(Ordering::SeqCst) { (StatusCode::OK, json!({"text": said}).to_string()) } else { (StatusCode::INTERNAL_SERVER_ERROR, String::new()) }
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let ears = format!("http://{}/hear", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, Router::new().route("/hear", listens)).await.unwrap() });
        let home = Home { dir: tempfile::tempdir().unwrap(), can, ears };
        std::fs::create_dir_all(home.at("notes")).unwrap();
        std::fs::create_dir_all(home.at("tmp")).unwrap();
        std::fs::write(home.at("notes/Plan.md"), "First.\n\nLast.\n").unwrap();
        // Models that are there and do not work, so that none is fetched.
        for (name, files) in [("cleaner-1", &erle_tidy::FILES[..]), ("typing-2", &erle_tidy::typing::FILES[..])] {
            let model = home.at("cache/erle").join(name);
            std::fs::create_dir_all(&model).unwrap();
            files.iter().for_each(|f| std::fs::write(model.join(f), "").unwrap());
        }
        home
    }

    fn at(&self, path: &str) -> PathBuf {
        self.dir.path().join(path)
    }

    fn erle(&self) -> Command {
        let mut run = Command::new(env!("CARGO_BIN_EXE_erle"));
        for (name, place) in [("HOME", ""), ("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_CACHE_HOME", "cache"), ("TMPDIR", "tmp"), ("TMP", "tmp"), ("TEMP", "tmp"), ("ERLE_FOLDER", "notes")] {
            run.env(name, self.at(place));
        }
        run.envs([("ERLE_KEY", "the-right-key"), ("ERLE_ASR", &self.ears), ("ERLE_SERVER", "nobody")]).env_remove("ERLE_SERVER_KEY");
        run
    }

    async fn start(&self) -> Running {
        // Another program may take the port that was free a moment ago, and then this one ends.
        for _ in 0..5 {
            let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
            let mut child = self.erle().env("ERLE_PORT", free.port().to_string()).stdin(Stdio::null()).stdout(Stdio::piped()).spawn().unwrap();
            let mut says = BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok);
            let running = Running(child, free.to_string());
            let listens = tokio::task::spawn_blocking(move || {
                let listens = says.any(|line| line.starts_with("erle on "));
                // The rest is read too, or it would have nowhere to write.
                std::thread::spawn(move || says.for_each(drop));
                // It answers once it has taken up what waited.
                listens && !matches!(ureq::get(format!("http://{free}/")).call(), Err(ureq::Error::Io(_)))
            });
            if listens.await.unwrap() {
                return running;
            }
        }
        panic!("it does not start");
    }

    fn note(&self, name: &str) -> String {
        std::fs::read_to_string(self.at(name)).unwrap_or_default()
    }

    async fn reads(&self, name: &str, wanted: &str) {
        for _ in 0..80 {
            if self.note(name) == wanted && self.recordings().is_empty() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        assert_eq!(self.note(name), wanted);
        assert_eq!(self.recordings(), Vec::<PathBuf>::new());
    }

    /// Every file with a voice in it, wherever it is.
    fn recordings(&self) -> Vec<PathBuf> {
        let mut all: Vec<PathBuf> = files(self.dir.path()).into_iter().filter(|f| std::fs::read(f).is_ok_and(|raw| raw.windows(400).any(|w| w[0] != 0 && w[0] < 32 && w.iter().all(|b| *b == w[0])))).collect();
        all.sort();
        all
    }
}

fn files(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().flat_map(|f| if f.path().is_dir() { files(&f.path()) } else { vec![f.path()] }).collect()
}

async fn say(at: &Running, key: &str, query: &str, n: u8) -> (u16, Value) {
    let (url, key) = (format!("http://{}/doc/say?{query}", at.1), key.to_string());
    tokio::task::spawn_blocking(move || {
        let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
        let mut answer = agent.post(url).header("X-Erle-Key", key).send(&voice(n)[..]).unwrap();
        (answer.status().as_u16(), answer.body_mut().read_json().unwrap())
    })
    .await
    .unwrap()
}

const KEY: &str = "the-right-key";

fn later() -> (u16, Value) {
    (200, json!({"later": true}))
}

#[tokio::test(flavor = "multi_thread")]
async fn what_waits_when_it_is_killed_lands_once_and_in_its_place_when_it_starts_again() {
    let home = Home::new().await;
    let erle = home.start().await;
    // A key has no place in what is asked. If somebody puts one there, it is not written down.
    for (query, n) in [("name=Plan&after=0&later=1&key=the-right-key", 1), ("name=Plan&after=0&later=1", 2), ("name=Plan&later=1&once=said-once", 3), ("name=Plan&later=1", 9)] {
        assert_eq!(say(&erle, KEY, query, n).await, later());
    }
    let there = home.recordings();
    assert_eq!(there.len(), 4, "{there:?}");
    for file in &there {
        assert!(file.starts_with(home.at("data/erle/held")), "{file:?}");
        assert!(!String::from_utf8_lossy(&std::fs::read(file).unwrap()).contains(KEY));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
            assert_eq!((mode(file), mode(file.parent().unwrap()), mode(&home.at("data/erle/held"))), (0o600, 0o700, 0o700));
        }
    }
    drop(erle);
    assert_eq!(home.recordings(), there);

    // Killed before it wrote down that it had taken this one: it is sent again.
    std::fs::remove_file(home.at("notes/.erle/once.txt")).unwrap();
    let erle = home.start().await;
    assert_eq!(say(&erle, KEY, "name=Plan&later=1&once=said-once", 3).await, (200, json!({"already": true})));
    assert_eq!(home.recordings(), there);
    drop(erle);

    home.can.store(true, Ordering::SeqCst);
    let erle = home.start().await;
    home.reads("notes/Plan.md", "First.\n\nSaid number 1.\n\nSaid number 2.\n\nLast.\n\nSaid number 3.\n").await;
    drop(erle);
    // The caret is where it was, and what is said there goes after what landed there.
    let erle = home.start().await;
    assert_eq!(say(&erle, KEY, "name=Plan&after=0&later=1", 4).await.0, 200);
    home.reads("notes/Plan.md", "First.\n\nSaid number 1.\n\nSaid number 2.\n\nSaid number 4.\n\nLast.\n\nSaid number 3.\n").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn killed_after_the_words_are_written_and_before_the_recording_is_deleted_they_are_there_once() {
    let home = Home::new().await;
    let erle = home.start().await;
    for n in [1, 2] {
        assert_eq!(say(&erle, KEY, "name=Plan&after=0&later=1", n).await, later());
    }
    drop(erle);
    let first = home.recordings().remove(0);
    let (raw, beside) = (std::fs::read(&first).unwrap(), std::fs::read(home.at("notes/.erle/Plan.json")).ok());
    home.can.store(true, Ordering::SeqCst);
    let wanted = "First.\n\nSaid number 1.\n\nSaid number 2.\n\nLast.\n";
    let erle = home.start().await;
    home.reads("notes/Plan.md", wanted).await;
    drop(erle);

    // As if it had been killed just before it deleted the first.
    let id = first.file_name().unwrap().to_str().unwrap();
    let about = |known: Value| std::fs::write(first.with_file_name("about"), known.to_string()).unwrap();
    std::fs::write(&first, &raw).unwrap();
    about(json!([id, "", 0, true]));
    let erle = home.start().await;
    home.reads("notes/Plan.md", wanted).await;
    drop(erle);

    // As if just after the note was written, and before anything else was.
    std::fs::write(&first, &raw).unwrap();
    let mark: String = Sha256::digest("Said number 1.").iter().map(|b| format!("{b:02x}")).collect();
    about(json!([id, mark, 0, false]));
    std::fs::remove_file(first.with_file_name("landed")).unwrap();
    match beside {
        Some(beside) => std::fs::write(home.at("notes/.erle/Plan.json"), beside).unwrap(),
        None => std::fs::remove_file(home.at("notes/.erle/Plan.json")).unwrap(),
    }
    std::fs::write(home.at("notes/Plan.md"), "First.\n\nSaid number 1.\n\nLast.\n").unwrap();
    let erle = home.start().await;
    assert_eq!(home.recordings(), Vec::<PathBuf>::new(), "seen before anything new is said");
    assert_eq!(say(&erle, KEY, "name=Plan&after=0&later=1", 2).await.0, 200);
    home.reads("notes/Plan.md", wanted).await;
}

/// An app that lost the answer sends the same again, also when the list of what was done has been
/// shortened meanwhile.
#[tokio::test(flavor = "multi_thread")]
async fn sent_again_while_it_waits_it_is_held_once_and_lands_once() {
    let home = Home::new().await;
    let sent = "name=Plan&later=1&once=said-once";
    let forget = || std::fs::write(home.at("notes/.erle/once.txt"), "").unwrap();
    let erle = home.start().await;
    assert_eq!(say(&erle, KEY, sent, 1).await, later());
    assert_eq!(say(&erle, KEY, sent, 1).await, (200, json!({"already": true})));
    forget();
    assert_eq!(say(&erle, KEY, sent, 1).await, later());
    assert_eq!(home.recordings().len(), 1);
    drop(erle);
    let erle = home.start().await;
    forget();
    assert_eq!(say(&erle, KEY, sent, 1).await, later());
    assert_eq!(home.recordings().len(), 1);
    forget();
    // Something can hear now, and it comes again before the one that waits was tried.
    home.can.store(true, Ordering::SeqCst);
    say(&erle, KEY, sent, 1).await;
    home.reads("notes/Plan.md", "First.\n\nLast.\n\nSaid number 1.\n").await;
    assert_eq!(say(&erle, KEY, sent, 1).await, (200, json!({"already": true})));
    assert_eq!(home.note("notes/Plan.md"), "First.\n\nLast.\n\nSaid number 1.\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn two_services_with_one_folder_do_not_both_write_it() {
    let home = Home::new().await;
    let one = home.start().await;
    assert_eq!(say(&one, KEY, "name=Plan&later=1", 1).await, later());
    let other = home.start().await;
    // It is not the other's to keep, so that does not say it is saved.
    assert_eq!(say(&other, KEY, "name=Plan&later=1", 2).await.0, 503);
    assert_eq!(home.recordings().len(), 1);
    drop(one);
    // Now it is, with what the first had kept.
    assert_eq!(say(&other, KEY, "name=Plan&later=1", 3).await, later());
    assert_eq!(home.recordings().len(), 2);
    home.can.store(true, Ordering::SeqCst);
    home.reads("notes/Plan.md", "First.\n\nLast.\n\nSaid number 1.\n\nSaid number 3.\n").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_guest_said_goes_to_their_folder_or_nowhere() {
    let home = Home::new().await;
    let add = || {
        let out = home.erle().args(["add", "Kari"]).env("ERLE_BIND", "100.64.0.12").output().unwrap();
        let said = String::from_utf8(out.stdout).unwrap();
        said.lines().next().unwrap().rsplit('/').next().unwrap().to_string()
    };
    let key = add();
    let hers = "data/erle/people/Kari/Plan.md";
    std::fs::write(home.at(hers), "Hers.\n").unwrap();
    let erle = home.start().await;
    assert_eq!(say(&erle, &key, "name=Plan&later=1", 1).await, later());
    drop(erle);
    assert!(home.erle().args(["remove", "Kari"]).stdout(Stdio::null()).status().unwrap().success());
    home.can.store(true, Ordering::SeqCst);
    // Nobody is there to hear it for. It is not the owner's, and it is not thrown away.
    let erle = home.start().await;
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert_eq!((home.note(hers).as_str(), home.note("notes/Plan.md").as_str(), home.recordings().len()), ("Hers.\n", "First.\n\nLast.\n", 1));
    drop(erle);
    add();
    let _erle = home.start().await;
    home.reads(hers, "Hers.\n\nSaid number 1.\n").await;
    assert_eq!(home.note("notes/Plan.md"), "First.\n\nLast.\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_cannot_be_kept_is_not_said_to_be() {
    let home = Home::new().await;
    std::fs::create_dir_all(home.at("data")).unwrap();
    std::fs::write(home.at("data/erle"), "a file where the folder goes").unwrap();
    let erle = home.start().await;
    let (code, why) = say(&erle, KEY, "name=Plan&later=1", 1).await;
    assert_eq!((code, &why["error"]), (503, &json!("not heard")));
    home.can.store(true, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert_eq!(home.note("notes/Plan.md"), "First.\n\nLast.\n", "it was not saved, so it does not come later");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_heard_at_once_is_never_kept_and_half_a_recording_is_not_taken_for_one() {
    let home = Home::new().await;
    home.can.store(true, Ordering::SeqCst);
    let erle = home.start().await;
    assert_eq!(say(&erle, KEY, "name=Plan&later=1", 1).await.0, 200);
    assert!(!home.at("data/erle/held").exists());
    assert_eq!(home.recordings(), Vec::<PathBuf>::new());
    home.can.store(false, Ordering::SeqCst);
    assert_eq!(say(&erle, KEY, "name=Plan&later=1", 2).await, later());
    drop(erle);
    // Killed while it wrote one down, and another that is not what this writes.
    let place = home.recordings()[0].parent().unwrap().to_path_buf();
    std::fs::write(place.join(".tmpHalf"), vec![5; 3000]).unwrap();
    std::fs::write(place.join("00000000-odd"), "not a recording").unwrap();
    home.can.store(true, Ordering::SeqCst);
    let _erle = home.start().await;
    home.reads("notes/Plan.md", "First.\n\nLast.\n\nSaid number 1.\n\nSaid number 2.\n").await;
}
