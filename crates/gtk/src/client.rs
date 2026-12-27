//! The laptop app speaking to Erle's service on the same machine, for the two things that need
//! it: the editor, and turning a recording into words. Everything else the app does itself.
use erle_core::check::{self, Found};
use erle_core::words;
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

/// Where the service is and the key it wants, as its own settings file says.
#[derive(Debug, Clone, PartialEq)]
pub struct Service {
    /// Where it listens: this laptop, unless `ERLE_BIND` names another address.
    pub host: String,
    pub port: u16,
    pub key: String,
}

/// Read the service's settings file: lines of `ERLE_KEY=…` and `ERLE_PORT=…`. No key, no service.
pub fn service(env: &str) -> Option<Service> {
    let value = |name: &str| setting(env, name);
    let key = value("ERLE_KEY").or_else(|| value("SAYDESK_KEY")).filter(|k| !k.is_empty())?;
    // An address that means "every address" is reached on this laptop itself.
    let host = value("ERLE_BIND").or_else(|| value("SAYDESK_BIND")).filter(|h| !h.is_empty() && h != "0.0.0.0" && h != "::").unwrap_or_else(|| "127.0.0.1".into());
    let host = if host.contains(':') { format!("[{host}]") } else { host };
    Some(Service { host, port: value("ERLE_PORT").and_then(|p| p.parse().ok()).unwrap_or(8439), key })
}

/// One setting in the service's file, as it stands: `ERLE_EDITOR`, `ERLE_FOLDER`.
pub fn setting(env: &str, name: &str) -> Option<String> {
    env.lines()
        .filter_map(|l| l.trim_start().strip_prefix("export ").unwrap_or(l.trim_start()).split_once('='))
        .find(|(k, _)| k.trim() == name)
        .map(|(_, v)| unquoted(v))
}

/// Every setting in the service's file, for the service to be started with.
pub fn settings(env: &str) -> Vec<(String, String)> {
    env.lines()
        .map(|l| l.trim_start().strip_prefix("export ").unwrap_or(l.trim_start()))
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(name, value)| (name.trim().to_string(), unquoted(value)))
        .filter(|(name, _)| !name.is_empty())
        .collect()
}

/// A value as systemd reads it: quotes taken off, and inside double quotes a backslash
/// stands for the character after it.
fn unquoted(value: &str) -> String {
    let trimmed = value.trim();
    if let Some(inner) = trimmed.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        let mut out = String::new();
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            out.push(if c == '\\' { chars.next().unwrap_or('\\') } else { c });
        }
        return out;
    }
    trimmed.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')).unwrap_or(trimmed).to_string()
}

/// A value written so that systemd reads back exactly it: quoted unless it is plainly safe.
fn quoted(value: &str) -> String {
    if !value.is_empty() && value.chars().all(|c| c.is_ascii_alphanumeric() || "/_-.".contains(c)) {
        return value.to_string();
    }
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The service's file with one setting changed, or taken out. Every other line is left as it is.
pub fn set(env: &str, name: &str, value: Option<&str>) -> String {
    let is = |l: &str| l.trim_start().strip_prefix("export ").unwrap_or(l.trim_start()).split_once('=').is_some_and(|(k, _)| k.trim() == name);
    let mut lines: Vec<String> = env.lines().filter(|l| !is(l)).map(String::from).collect();
    if let Some(value) = value {
        lines.push(format!("{name}={}", quoted(value)));
    }
    lines.join("\n") + "\n"
}

/// What went wrong, in words for the writer. A service from before it said so sends only the code.
fn trouble(status: u16, body: &Value) -> String {
    match (body["say"].as_str(), body["error"].as_str()) {
        (Some(say), _) => say.into(),
        (None, Some(error)) => words::say(error),
        (None, None) => format!("Something went wrong ({status})"),
    }
}

/// A little longer than the service waits for a model that reads.
const PATIENCE: u64 = 260;

impl Service {
    fn send(&self, path: &str, kind: &str, body: &[u8], seconds: u64) -> Result<Value, String> {
        let (status, body) = self.answer(path, kind, body, seconds).map_err(|_| "Erle isn't running on this computer".to_string())?;
        if status == 200 { Ok(body) } else { Err(trouble(status, &body)) }
    }

    /// Its status and what it said, or why it could not be asked.
    fn answer(&self, path: &str, kind: &str, body: &[u8], seconds: u64) -> Result<(u16, Value), ureq::Error> {
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(seconds))).http_status_as_error(false).build().into();
        let mut answer = agent
            .post(&format!("http://{}:{}{path}", self.host, self.port))
            .header("X-Erle-Key", &self.key)
            .header("Content-Type", kind)
            .send(body)?;
        let status = answer.status().as_u16();
        Ok((status, answer.body_mut().read_json().unwrap_or(Value::Null)))
    }

    /// Ask it to write in the folder it keeps. Nothing if it is not there: then nobody else
    /// writes in the folder, and the window may. The window waits for this, so not for long.
    pub fn change(&self, path: &str, body: &Value) -> Option<Result<Value, String>> {
        match self.answer(path, "application/json", body.to_string().as_bytes(), 3) {
            Ok((200, body)) => Some(Ok(body)),
            Ok((status, body)) => Some(Err(trouble(status, &body))),
            Err(ureq::Error::Timeout(_)) => Some(Err("Erle isn't answering".into())),
            Err(_) => None,
        }
    }

    /// Ask it to write down what was typed in a note that read `was`. It gives back how the note
    /// reads if somebody else has written in it since. Nothing if it is not there, or is from
    /// before it could be asked this.
    pub fn write(&self, name: &str, was: &str, now: &str) -> Option<Result<Option<String>, String>> {
        let body = serde_json::json!({"name": name, "was": was, "now": now});
        match self.answer("/doc/write", "application/json", body.to_string().as_bytes(), 3) {
            Ok((200, body)) => Some(Ok(body["changed"].as_str().map(String::from))),
            Ok((404, _)) => None,
            Ok((status, body)) => Some(Err(trouble(status, &body))),
            Err(ureq::Error::Timeout(_)) => Some(Err("Erle isn't answering".into())),
            Err(_) => None,
        }
    }

    /// The documents that are about this, whatever words they say it in, each with the line that
    /// says so. None from a service that cannot tell.
    pub fn near(&self, words: &str) -> Vec<(String, String)> {
        let body = serde_json::json!({"words": words, "near": true}).to_string();
        let Ok((200, answer)) = self.answer("/docs/find", "application/json", body.as_bytes(), 10) else { return Vec::new() };
        let text = |f: &Value, what: &str| f[what].as_str().map(String::from);
        answer["found"].as_array().into_iter().flatten().filter_map(|f| Some((text(f, "name")?, text(f, "line")?))).collect()
    }

    /// What it finds wrong in these words, with the model that knows which word was meant. Nothing
    /// if it is not there, or has no such model yet.
    pub fn check(&self, words: &str) -> Option<Vec<Found>> {
        let Ok((200, answer)) = self.answer("/check", "text/plain", words.as_bytes(), 10) else { return None };
        answer["typed"].as_bool()?.then(|| check::heard(&answer["found"]))
    }

    /// Ask with a JSON body. The editor, or another computer, can take a while.
    pub fn ask(&self, path: &str, body: &Value) -> Result<Value, String> {
        self.send(path, "application/json", body.to_string().as_bytes(), PATIENCE)
    }

    /// Whether anything is listening where the service should be. Quick: it is asked before
    /// every change.
    pub fn up(&self) -> bool {
        use std::net::ToSocketAddrs;
        (self.host.trim_matches(['[', ']']), self.port)
            .to_socket_addrs()
            .ok()
            .and_then(|mut found| found.next())
            .is_some_and(|at| std::net::TcpStream::connect_timeout(&at, Duration::from_millis(300)).is_ok())
    }

    /// Send a recording to be typed where the cursor is, in whatever program has it.
    pub fn type_it(&self, recording: &Path) -> Result<Value, String> {
        let bytes = std::fs::read(recording).map_err(|_| "That didn't record. Try again".to_string())?;
        self.send("/say", "audio/wav", &bytes, 120)
    }

    /// The words in a recording, and nothing done with them.
    pub fn words(&self, recording: &Path) -> Result<String, String> {
        let bytes = std::fs::read(recording).map_err(|_| "That didn't record. Try again".to_string())?;
        self.send("/transcribe", "audio/wav", &bytes, 120).map(|said| said["text"].as_str().unwrap_or_default().to_string())
    }

    /// Send a recording to be added to a document, after a block or at the end. Nothing if no
    /// answer came: then it may be sent again.
    pub fn say(&self, said: &Said) -> Option<Result<Value, String>> {
        let after = said.after.map_or(String::new(), |id| format!("&after={id}"));
        let path = format!("/doc/say?name={}{after}&later=1&once={}", percent(&said.name), said.once);
        match self.answer(&path, "audio/wav", &said.wav, 120) {
            Ok((200, body)) => Some(Ok(body)),
            Ok((status, body)) => Some(Err(trouble(status, &body))),
            Err(_) => None,
        }
    }
}

/// What was said into a document, until the service has answered for it. It is held in memory: the
/// file it was recorded in is gone by then.
#[derive(Clone)]
pub struct Said {
    pub name: String,
    pub after: Option<u32>,
    /// Made up once, so that one that is sent again is written once.
    once: String,
    wav: std::sync::Arc<Vec<u8>>,
}

impl Said {
    pub fn new(name: &str, after: Option<u32>, recording: &Path) -> Result<Said, String> {
        let wav = std::fs::read(recording).map_err(|_| "That didn't record. Try again".to_string())?;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        Ok(Said { name: name.into(), after, once: format!("said-{:x}", now.as_nanos()), wav: wav.into() })
    }
}

/// Where one goes that was still being read in while others landed: after what landed at its place.
pub fn follows(landed: &[(String, Option<u32>, u32)], name: &str, after: Option<u32>) -> Option<u32> {
    landed.iter().filter(|(of, _, _)| of == name).fold(after, |after, (_, at, new)| if *at == after { Some(*new) } else { after })
}

/// The oldest is answered for. What was said after it, at the same place, goes after its words.
/// Gives back which part its words became.
pub fn answered(waiting: &mut Vec<Said>, answer: &Result<Value, String>) -> Option<u32> {
    let done = waiting.remove(0);
    let blocks = answer.as_ref().ok().and_then(|doc| doc["blocks"].as_array());
    // The newest has the highest number.
    let new = blocks.into_iter().flatten().filter_map(|b| u32::try_from(b["id"].as_u64()?).ok()).max();
    for next in waiting.iter_mut().filter(|w| new.is_some() && w.name == done.name && w.after == done.after) {
        next.after = new;
    }
    new
}

/// A name made safe to put after the `?`.
pub fn percent(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// One suggestion of the editor's, as the service sends it.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    pub block: u32,
    pub start: usize,
    pub end: usize,
    pub sort: String,
    pub why: String,
    pub offers: Vec<String>,
}

pub fn suggestions(answer: &Value) -> Vec<Suggestion> {
    said(answer, |v| suggestion(v, u32::try_from(v["block"].as_u64()?).ok()?))
}

/// The answers to what the writer asked, about the page they were asked about, and where the
/// words would go to if it is that.
pub fn answers(answer: &Value) -> Vec<(Suggestion, Option<usize>)> {
    said(answer, |v| Some((suggestion(v, 0)?, v["to"].as_u64().and_then(|to| usize::try_from(to).ok()))))
}

fn said<T>(answer: &Value, one: impl Fn(&Value) -> Option<T>) -> Vec<T> {
    answer["suggestions"].as_array().map(|all| all.iter().filter_map(one).collect()).unwrap_or_default()
}

fn suggestion(v: &Value, block: u32) -> Option<Suggestion> {
        Some(Suggestion {
            block,
            start: usize::try_from(v["start"].as_u64()?).ok()?,
            end: usize::try_from(v["end"].as_u64()?).ok()?,
            sort: v["sort"].as_str()?.to_string(),
            why: v["why"].as_str().unwrap_or("").to_string(),
            offers: v["offers"].as_array().map(|o| o.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default(),
        })
}

/// The program that records from the microphone, and how it is asked to write a file.
pub fn recorder(have: impl Fn(&str) -> bool, to: &Path) -> Option<(String, Vec<String>)> {
    let to = to.display().to_string();
    let text = |args: &[&str]| args.iter().map(|a| (*a).to_string()).collect::<Vec<_>>();
    [
        ("pw-record", text(&["--rate", "16000", "--channels", "1", &to])),
        ("arecord", text(&["-q", "-f", "S16_LE", "-r", "16000", "-c", "1", &to])),
        ("ffmpeg", text(&["-loglevel", "quiet", "-y", "-f", "pulse", "-i", "default", "-ar", "16000", "-ac", "1", &to])),
    ]
    .into_iter()
    .find(|(program, _)| have(program))
    .map(|(program, args)| (program.to_string(), args))
}

/// Whether a program of that name can be run.
pub fn have(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// A service that answers once with `status` and `body`, and hands back what it was asked.
    pub fn fake(status: u16, body: &'static str) -> (Service, std::thread::JoinHandle<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut asked = Vec::new();
            let mut buffer = [0u8; 4096];
            loop {
                let n = stream.read(&mut buffer).unwrap();
                asked.extend_from_slice(&buffer[..n]);
                let text = String::from_utf8_lossy(&asked).to_string();
                let Some((head, rest)) = text.split_once("\r\n\r\n") else { continue };
                let length: usize = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|n| n.trim().parse().unwrap())).unwrap_or(0);
                if rest.len() >= length || n == 0 {
                    break;
                }
            }
            write!(stream, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            String::from_utf8_lossy(&asked).to_string()
        });
        (Service { host: "127.0.0.1".into(), port, key: "right".into() }, seen)
    }

    #[test]
    fn the_service_is_started_with_every_setting_as_it_was_written() {
        let env = set(&set("# mine\nexport ERLE_KEY='k'\n", "ERLE_FOLDER", Some(r"C:\Users\Ada\My notes")), "ERLE_PORT", Some("8439"));
        let all: Vec<(String, String)> = [("ERLE_KEY", "k"), ("ERLE_FOLDER", r"C:\Users\Ada\My notes"), ("ERLE_PORT", "8439")].map(|(n, v)| (n.into(), v.into())).into();
        assert_eq!(settings(&env), all);
    }

    #[test]
    fn the_service_is_found_from_its_own_settings() {
        assert_eq!(service("# Erle\nERLE_KEY=abc\nERLE_PORT=9000\n"), Some(Service { host: "127.0.0.1".into(), port: 9000, key: "abc".into() }));
        assert_eq!(service("export ERLE_KEY=\"abc\"\n"), Some(Service { host: "127.0.0.1".into(), port: 8439, key: "abc".into() }));
        assert_eq!(service("SAYDESK_KEY=old\n").map(|s| s.key), Some("old".into()));
        assert_eq!(service("ERLE_PORT=9000\nERLE_KEY=\n"), None);
        assert_eq!(service(""), None);
    }

    #[test]
    fn a_folder_with_any_name_is_read_back_as_it_was_written() {
        for folder in ["/home/me/Notes", "/home/me/My notes ", "/home/me/a\\b", "/home/me/say \"hi\" #1 $x", "/home/me/blåbær"] {
            let env = set("ERLE_KEY=abc\n", "ERLE_FOLDER", Some(folder));
            assert_eq!(setting(&env, "ERLE_FOLDER").as_deref(), Some(folder), "{env}");
        }
        assert_eq!(set("", "ERLE_FOLDER", Some("/home/me/Notes")), "ERLE_FOLDER=/home/me/Notes\n", "a plain name is left plain");
    }

    #[test]
    fn a_service_that_is_not_there_is_known_at_once() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let service = Service { host: "127.0.0.1".into(), port, key: "k".into() };
        assert!(service.up());
        drop(listener);
        assert!(!service.up());
    }

    #[test]
    fn the_service_is_asked_where_it_listens() {
        assert_eq!(service("ERLE_KEY=k\n").unwrap().host, "127.0.0.1");
        assert_eq!(service("ERLE_KEY=k\nERLE_BIND=172.17.0.1\n").unwrap().host, "172.17.0.1");
        assert_eq!(service("ERLE_KEY=k\nERLE_BIND=0.0.0.0\n").unwrap().host, "127.0.0.1");
        assert_eq!(service("ERLE_KEY=k\nERLE_BIND=::1\n").unwrap().host, "[::1]");
    }

    #[test]
    fn one_setting_is_changed_and_every_other_line_is_left() {
        let env = "# Erle\nERLE_KEY=abc\nexport ERLE_EDITOR=1\nERLE_PORT=9000\n";
        assert_eq!(setting(env, "ERLE_EDITOR").as_deref(), Some("1"));
        assert_eq!(set(env, "ERLE_EDITOR", None), "# Erle\nERLE_KEY=abc\nERLE_PORT=9000\n");
        assert_eq!(set(env, "ERLE_FOLDER", Some("/home/me/Notes")), format!("{env}ERLE_FOLDER=/home/me/Notes\n"));
        assert_eq!(set(&set(env, "ERLE_EDITOR", None), "ERLE_EDITOR", Some("1")), "# Erle\nERLE_KEY=abc\nERLE_PORT=9000\nERLE_EDITOR=1\n");
        assert_eq!(setting(&set("", "ERLE_EDITOR", Some("1")), "ERLE_EDITOR").as_deref(), Some("1"));
        assert_eq!(service(&set(env, "ERLE_EDITOR", None)).map(|s| s.key), Some("abc".into()), "the key is never touched");
    }

    #[test]
    fn it_asks_with_the_key_and_reads_what_the_editor_suggests() {
        let (service, seen) = fake(200, r#"{"name":"Pricing","suggestions":[{"block":3,"sort":"query","start":18,"end":26,"why":"Which day?","offers":["Friday"]},{"sort":"broken"}]}"#);
        let answer = service.ask("/doc/edit", &serde_json::json!({"name": "Pricing"})).unwrap();
        assert_eq!(suggestions(&answer), [Suggestion { block: 3, start: 18, end: 26, sort: "query".into(), why: "Which day?".into(), offers: vec!["Friday".into()] }]);
        let asked = seen.join().unwrap();
        assert!(asked.starts_with("POST /doc/edit HTTP/1.1"), "{asked}");
        assert!(asked.to_lowercase().contains("x-erle-key: right") && asked.ends_with(r#"{"name":"Pricing"}"#), "{asked}");
    }

    #[test]
    fn a_recording_is_sent_whole_with_the_document_named() {
        let disk = tempfile::tempdir().unwrap();
        let wav = disk.path().join("said.wav");
        std::fs::write(&wav, b"RIFF-some-sound").unwrap();
        let (service, seen) = fake(200, r#"{"name":"Board paper","blocks":[]}"#);
        let said = Said::new("Board paper & more", Some(4), &wav).unwrap();
        assert!(service.say(&said).unwrap().is_ok());
        let asked = seen.join().unwrap();
        assert!(asked.starts_with(&format!("POST /doc/say?name=Board%20paper%20%26%20more&after=4&later=1&once={} HTTP/1.1", said.once)), "{asked}");
        assert!(asked.ends_with("RIFF-some-sound"));
        assert_eq!(Said::new("x", None, &disk.path().join("none.wav")).err(), Some("That didn't record. Try again".into()));
    }

    #[test]
    fn a_recording_nobody_answered_for_can_be_sent_again_and_a_refused_one_not() {
        let disk = tempfile::tempdir().unwrap();
        let wav = disk.path().join("said.wav");
        std::fs::write(&wav, b"RIFF-some-sound").unwrap();
        let said = Said::new("Walk", None, &wav).unwrap();
        std::fs::remove_file(&wav).unwrap();
        // As the service takes it: 8 to 64 letters, digits or dashes.
        assert!((8..=64).contains(&said.once.len()) && said.once.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'), "{}", said.once);
        let nobody = Service { host: "127.0.0.1".into(), port: 1, key: "k".into() };
        assert_eq!(nobody.say(&said), None);
        let (service, seen) = fake(200, r#"{"later":true}"#);
        assert!(service.say(&said).unwrap().is_ok());
        assert!(seen.join().unwrap().ends_with("RIFF-some-sound"), "it is still whole");
        let (service, seen) = fake(404, r#"{"error":"not there"}"#);
        assert_eq!(service.say(&said), Some(Err("It's no longer there".into())));
        seen.join().unwrap();
    }

    #[test]
    fn what_was_said_in_one_place_while_the_service_was_away_stands_in_the_order_it_was_said() {
        let one = |name: &str, after| Said { name: name.into(), after, once: String::new(), wav: Vec::new().into() };
        let mut waiting = vec![one("A", Some(1)), one("A", Some(1)), one("A", Some(2)), one("B", Some(1))];
        answered(&mut waiting, &Ok(serde_json::json!({"blocks": [{"id": 1}, {"id": 7}, {"id": 2}]})));
        assert_eq!(waiting.iter().map(|w| w.after).collect::<Vec<_>>(), [Some(7), Some(2), Some(1)]);
        // Held by the service, which keeps the order itself, or refused.
        answered(&mut waiting, &Ok(serde_json::json!({"later": true})));
        answered(&mut waiting, &Err("no".into()));
        assert_eq!(waiting.iter().map(|w| w.after).collect::<Vec<_>>(), [Some(1)]);
    }

    #[test]
    fn what_landed_while_the_next_was_read_in_stands_before_it() {
        let landed = [("A".to_string(), Some(1), 7), ("B".to_string(), Some(7), 3), ("A".to_string(), Some(7), 8)];
        assert_eq!(follows(&landed, "A", Some(1)), Some(8));
        assert_eq!(follows(&landed, "A", Some(2)), Some(2));
        assert_eq!(follows(&landed, "B", Some(1)), Some(1));
        assert_eq!(follows(&[], "A", None), None);
    }

    #[test]
    fn what_goes_wrong_is_said_in_words() {
        for (status, body, says) in [
            (503, r#"{"error":"no editor","say":"As the service puts it"}"#, "As the service puts it"),
            (503, r#"{"error":"no editor"}"#, "The AI editor is off"),
            (502, r#"{"error":"out of reach"}"#, "Couldn't connect"),
            (409, r#"{"error":"you changed that by hand"}"#, "You changed that by hand"),
            (403, "{}", "Something went wrong (403)"),
            (400, r#"{"error":"nothing said"}"#, "Didn't catch that. Try again"),
            (500, "not json", "Something went wrong (500)"),
        ] {
            let (service, seen) = fake(status, body);
            assert_eq!(service.ask("/doc/edit", &serde_json::json!({})), Err(says.to_string()));
            seen.join().unwrap();
        }
        let nobody = Service { host: "127.0.0.1".into(), port: 1, key: "k".into() };
        assert_eq!(nobody.ask("/doc/edit", &serde_json::json!({})), Err("Erle isn't running on this computer".into()));
    }

    #[test]
    fn the_first_recorder_there_is_used() {
        let to = Path::new("/tmp/said.wav");
        assert_eq!(recorder(|_| false, to), None);
        assert_eq!(recorder(|p| p != "pw-record", to).unwrap().0, "arecord");
        let (program, args) = recorder(|_| true, to).unwrap();
        assert_eq!((program.as_str(), args.last().map(String::as_str)), ("pw-record", Some("/tmp/said.wav")));
        assert!(have("sh") && !have("no-such-program-erle"));
    }
}
