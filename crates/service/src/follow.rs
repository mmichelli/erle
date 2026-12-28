//! A computer that is not the server keeps its folder the same as the server's, both ways.
//!
//! The server is the truth. This folder can still be written in at any time, in Erle or in any
//! other program, with the server in reach or not. Each note is brought together with the
//! server's when either changed: what each side changed since they last agreed is kept, and
//! where both changed the same words both stand. Nothing is written over. A note taken away on
//! one side is moved to `.trash` on the other, unless it was written in there since: then it
//! comes back.

use erle_core::merge;
use erle_core::spine::Spine;
use erle_vault::Vault;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// What a write to the server came to.
pub enum Wrote {
    Down,
    /// Not written: the note reads like this there now.
    Changed(String),
}

/// What is in the server's folder.
#[derive(Clone, Default)]
pub struct Listing {
    /// Which folder it is. An older Erle does not say.
    pub folder: Option<String>,
    /// Every note, and when it last changed.
    pub notes: BTreeMap<String, u64>,
}

/// A note on the server, and whose its parts are if it is a document. An older Erle does not say.
pub struct Note {
    pub text: String,
    pub marks: Option<Spine>,
}

/// The server, as far as following needs it.
pub trait Server {
    fn docs(&self) -> Result<Listing, String>;
    fn text(&self, name: &str) -> Result<Option<Note>, String>;
    /// Write `now`, if the note still reads `was` there ("" for a note that is not there).
    fn write(&self, name: &str, was: &str, now: &str, marks: Option<&Spine>) -> Result<Wrote, String>;
    /// Take the note away, if it still reads `was` there.
    fn put_away(&self, name: &str, was: &str) -> Result<Wrote, String>;
}

/// What one look at both folders did.
#[derive(Debug, Default, PartialEq)]
pub struct Round {
    pub up: usize,
    pub down: usize,
    pub together: usize,
    pub away: usize,
    /// The notes that could not be brought together, and why, for those that could the last time.
    pub stuck: Vec<String>,
    pub why: Vec<String>,
}

/// What a server that does not answer is called. Then there is no use in asking about more notes.
const AWAY: &str = "out of reach";

/// How long a note that was refused is left alone.
const REST: Duration = Duration::from_secs(60);

/// When a note last changed there and here, if it is there and here.
type Stamps = (Option<u64>, Option<u64>);

pub struct Follow {
    pub here: Vault,
    /// For each note, when it last changed on each side as of the last time they agreed.
    settled: BTreeMap<String, Stamps>,
    /// The notes that were refused, as they were and when.
    refused: BTreeMap<String, (Stamps, Instant)>,
    /// What is kept here for notes that were renamed, looked for once in a round.
    left: OnceCell<erle_vault::Left>,
}

/// What two texts have in common, for when nobody remembers what they both were: bringing them
/// together from that keeps what is the same once and what differs from both.
fn common(mine: &str, other: &str) -> String {
    let all: Vec<char> = mine.chars().collect();
    let (mut out, mut at) = (String::new(), 0);
    for edit in merge::edits(mine, other) {
        out.extend(&all[at..edit.start.min(all.len())]);
        at = edit.end.min(all.len());
    }
    out.extend(&all[at..]);
    out
}

fn remember(path: &Path, text: &str) {
    if std::fs::read_to_string(path).is_ok_and(|was| was == text) {
        return;
    }
    let _ = path.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(path, text);
}

/// A name of its own for this folder, made the first time it is asked for. What two folders
/// agreed on is worth nothing against a third: a note that is not in it was not taken away.
fn name_of(root: &Path) -> Option<String> {
    let path = root.join(".erle").join("id");
    let there = || std::fs::read_to_string(&path).ok().map(|id| id.trim().to_string()).filter(|id| !id.is_empty());
    there().or_else(|| {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).ok()?;
        let id: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        std::fs::create_dir_all(path.parent()?).ok()?;
        std::fs::write(&path, &id).ok()?;
        Some(id)
    })
}

/// Whether the notes that are no longer on `side` were taken away by somebody. More than half of
/// them gone at once, and not there under other names, is a disk that is not there.
fn believed(side: &BTreeMap<String, u64>, other: &BTreeMap<String, u64>, known: &BTreeSet<String>) -> bool {
    let gone = other.keys().filter(|n| !side.contains_key(*n) && known.contains(*n)).count();
    let new = side.keys().filter(|n| !other.contains_key(*n) && !known.contains(*n)).count();
    let both = side.keys().filter(|n| other.contains_key(*n)).count();
    gone.saturating_sub(new) <= both.max(10)
}

impl Follow {
    pub fn new(root: PathBuf) -> Self {
        Self { here: Vault { root }, settled: BTreeMap::new(), refused: BTreeMap::new(), left: OnceCell::new() }
    }

    fn base(&self, name: &str) -> PathBuf {
        self.here.root.join(".erle").join("base").join(format!("{name}.md"))
    }

    /// What was last sent to the server for this note without an answer. If it reads so there the
    /// next time, it arrived, and that is what the two agreed on.
    fn sent(&self, name: &str) -> PathBuf {
        self.here.root.join(".erle").join("sent").join(format!("{name}.md"))
    }

    /// Whose the parts of a note here are.
    fn marks(&self, name: &str, text: &str) -> Option<Spine> {
        self.here.marks_with(name, text, || self.left.get_or_init(|| self.here.left()))
    }

    fn agreed(&self, name: &str, text: &str) {
        remember(&self.base(name), text);
        let _ = std::fs::remove_file(self.sent(name));
    }

    /// Write to the server, and what came of it. If no answer comes, what was sent is remembered.
    fn send(&self, server: &dyn Server, name: &str, was: &str, now: &str) -> Result<bool, String> {
        remember(&self.sent(name), now);
        match server.write(name, was, now, self.marks(name, now).as_ref())? {
            Wrote::Down => {
                self.agreed(name, now);
                Ok(true)
            }
            Wrote::Changed(_) => {
                let _ = std::fs::remove_file(self.sent(name));
                Ok(false)
            }
        }
    }

    /// The notes the two folders agreed on. If it was with another folder than this one, none:
    /// what was agreed with that one is forgotten.
    fn known(&mut self, folder: Option<&str>) -> Result<BTreeSet<String>, String> {
        let erle = self.here.root.join(".erle");
        let (base, with) = (erle.join("base"), erle.join("follows"));
        if let Some(folder) = folder {
            if std::fs::read_to_string(&with).ok().as_deref() != Some(folder) {
                self.settled.clear();
                for memory in [&base, &erle.join("sent")] {
                    if memory.exists() {
                        std::fs::remove_dir_all(memory).map_err(|_| "Erle can't save to this folder")?;
                    }
                }
                std::fs::create_dir_all(&erle).and_then(|()| std::fs::write(&with, folder)).map_err(|_| "Erle can't save to this folder")?;
            }
        }
        Ok(Vault { root: base }.every().into_keys().collect())
    }

    fn forget(&self, name: &str) {
        let _ = std::fs::remove_file(self.base(name));
        let _ = std::fs::remove_file(self.sent(name));
    }

    /// Put the server's words in this folder, unless the note was written in here meanwhile.
    fn take(&self, name: &str, mine: Option<&str>, now: &str, theirs: Option<&Spine>) -> bool {
        let _turn = crate::ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        matches!(self.here.put(name, mine.unwrap_or(""), now, theirs), Ok(None))
    }

    /// Look at both folders once, and bring together every note that changed on either side.
    pub fn round(&mut self, server: &dyn Server) -> Result<Round, String> {
        let Listing { folder, notes: theirs } = server.docs()?;
        let known = self.known(folder.as_deref())?;
        let ours = self.here.every();
        // After the notes were listed: one that has a new name there has left its old one.
        self.left = OnceCell::new();
        let away = (folder.is_some() && believed(&theirs, &ours, &known), folder.is_some() && believed(&ours, &theirs, &known));
        let names: BTreeSet<&String> = theirs.keys().chain(ours.keys()).chain(&known).collect();
        let mut done = Round::default();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
        for name in names {
            let stamps = (theirs.get(name).copied(), ours.get(name).copied());
            if self.settled.get(name) == Some(&stamps) {
                continue;
            }
            // One that was refused is not asked about again at once, unless it has changed.
            if self.refused.get(name).is_some_and(|(at, when)| *at == stamps && when.elapsed() < REST) {
                done.stuck.push(name.clone());
                continue;
            }
            let before = self.refused.remove(name);
            match self.one(server, name, stamps, away, now, &mut done) {
                Ok(()) => {}
                Err(why) if why == AWAY => return Err(why),
                // It is this note that will not go. The others do not wait for it.
                Err(why) => {
                    if before.is_none() {
                        done.why.push(why);
                    }
                    self.refused.insert(name.clone(), (stamps, Instant::now()));
                    done.stuck.push(name.clone());
                }
            }
        }
        Ok(done)
    }

    /// One note, brought together. `away` is whether to believe that notes were taken away there
    /// and here.
    fn one(&mut self, server: &dyn Server, name: &str, stamps: Stamps, away: (bool, bool), now: u64, done: &mut Round) -> Result<(), String> {
        let mine = if stamps.1.is_some() { self.here.whole(name).map_err(|_| format!("{name} could not be read"))? } else { None };
        let other = if stamps.0.is_some() { server.text(name)? } else { None };
        // It is in the folder and cannot be read: that is not a note that was taken away.
        if mine.is_some() != stamps.1.is_some() || other.is_some() != stamps.0.is_some() {
            return Ok(());
        }
        let (other, theirs) = other.map_or((None, None), |note| (Some(note.text), note.marks));
        let theirs = theirs.as_ref();
        if let (Some(sent), Some(other)) = (std::fs::read_to_string(self.sent(name)).ok(), other.as_deref()) {
            if sent == other {
                self.agreed(name, &sent);
            }
        }
        let base = std::fs::read_to_string(self.base(name)).ok();
        let mut same = false;
        match (mine.as_deref(), other.as_deref()) {
            (None, None) => self.forget(name),
            (Some(m), Some(o)) if m == o => {
                self.agreed(name, m);
                // Each tells the other what it knows more about whose the words are.
                if let (Some(ours), Some(theirs)) = (self.marks(name, m), theirs) {
                    if theirs.adds_to(&ours) {
                        self.take(name, Some(m), m, Some(theirs));
                    }
                    if ours.adds_to(theirs) {
                        server.write(name, m, m, Some(&ours))?;
                    }
                }
                same = true;
            }
            // Taken away there, and not written in here since: away here too.
            (Some(m), None) if away.0 && base.as_deref() == Some(m) => {
                let _turn = crate::ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
                if let Ok(None) = self.here.put_away(name, m) {
                    self.forget(name);
                    done.away += 1;
                }
            }
            // And the other way.
            (None, Some(o)) if away.1 && base.as_deref() == Some(o) => {
                if let Wrote::Down = server.put_away(name, o)? {
                    self.forget(name);
                    done.away += 1;
                }
            }
            // Only here: it goes up.
            (Some(m), None) => done.up += usize::from(self.send(server, name, "", m)?),
            // Only there: it comes down.
            (None, Some(o)) => {
                if self.take(name, None, o, theirs) {
                    self.agreed(name, o);
                    done.down += 1;
                }
            }
            (Some(m), Some(o)) => {
                let was = base.unwrap_or_else(|| common(m, o));
                if m == was {
                    if self.take(name, Some(m), o, theirs) {
                        self.agreed(name, o);
                        done.down += 1;
                    }
                } else if o == was {
                    done.up += usize::from(self.send(server, name, o, m)?);
                } else {
                    // Both changed. Here first, and from then on the server's words are what
                    // was agreed: if it changes again before this arrives, only that is new.
                    let both = merge::merge(&was, m, o);
                    if self.take(name, Some(m), &both, theirs) {
                        self.agreed(name, o);
                        done.together += 1;
                        self.send(server, name, o, &both)?;
                    }
                }
            }
        }
        // Agreed only when both read the same, and have for a moment: a clock that counts
        // in whole seconds cannot tell a note from the same note changed again at once.
        let fresh = |at: Option<u64>| at.is_some_and(|at| at + 3_000 > now);
        if same && !fresh(stamps.0) && !fresh(stamps.1) {
            self.settled.insert(name.to_string(), stamps);
        } else {
            self.settled.remove(name);
        }
        Ok(())
    }
}

/// Whether the key and the notes may go to this address: over https, or on a private network,
/// where the VPN or the house is the encryption. The phone has the same rule, in `Laptop.kt`.
pub(crate) fn may_go_to(address: &str) -> bool {
    let Some(rest) = address.strip_prefix("http://") else { return address.starts_with("https://") };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or("").to_lowercase();
    if let Some(six) = host.strip_prefix('[').and_then(|h| h.split(']').next()) {
        return six.parse::<std::net::Ipv6Addr>().is_ok_and(|ip| ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local());
    }
    let name = host.split(':').next().unwrap_or("");
    if let Ok(ip) = name.parse::<std::net::Ipv4Addr>() {
        let [a, b, ..] = ip.octets();
        return ip.is_loopback() || ip.is_private() || ip.is_link_local() || (a == 100 && (64..128).contains(&b));
    }
    !name.is_empty() && (!name.contains('.') || [".local", ".lan", ".home.arpa", ".internal", ".ts.net"].iter().any(|end| name.ends_with(end)))
}

/// An address as it was given, with how to go there: plainly on a private network, and over https
/// anywhere else. The phone does the same.
fn whole(address: &str) -> String {
    if address.contains("://") {
        return address.to_string();
    }
    let plain = format!("http://{address}");
    if may_go_to(&plain) { plain } else { format!("https://{address}") }
}

/// How long the server has for anything but reading a text.
const QUICK: Duration = Duration::from_secs(20);

/// The server, asked over the network.
pub struct Http {
    pub address: String,
    pub key: String,
    agent: ureq::Agent,
    /// What was listed last, and what the server called that.
    listed: Mutex<Option<(String, Listing)>>,
}

impl Http {
    pub fn new(address: &str, key: &str) -> Self {
        let address = address.trim().trim_end_matches('/');
        let address = whole(address);
        let agent = crate::real::reaching(QUICK).http_status_as_error(false).build().into();
        Self { address, key: key.to_string(), agent, listed: Mutex::new(None) }
    }

    fn ask(&self, path: &str, body: serde_json::Value) -> Result<(u16, serde_json::Value), String> {
        self.ask_for(path, body, QUICK)
    }

    /// Send this as it is, a recording for one. A server that is not there is not waited for.
    pub(crate) fn send(&self, path: &str, body: &[u8], patience: Duration) -> Result<(u16, serde_json::Value), String> {
        if !may_go_to(&self.address) {
            return Err("the address has to start with https://".into());
        }
        let asked = self.agent.post(format!("{}{path}", self.address)).config().timeout_global(Some(patience)).timeout_connect(Some(Duration::from_secs(3))).build();
        let mut answer = asked.header("X-Erle-Key", &self.key).send(body).map_err(|_| AWAY.to_string())?;
        Ok((answer.status().as_u16(), answer.body_mut().read_json::<serde_json::Value>().unwrap_or_default()))
    }

    /// Ask, and wait this long for the answer.
    pub(crate) fn ask_for(&self, path: &str, body: serde_json::Value, patience: Duration) -> Result<(u16, serde_json::Value), String> {
        if !may_go_to(&self.address) {
            return Err("the address has to start with https://".into());
        }
        let mut answer = self.agent.post(format!("{}{path}", self.address)).config().timeout_global(Some(patience)).build().header("X-Erle-Key", &self.key).send_json(body).map_err(|_| AWAY.to_string())?;
        let code = answer.status().as_u16();
        let said = answer.body_mut().read_json::<serde_json::Value>().unwrap_or_default();
        Ok((code, said))
    }
}

impl Server for Http {
    fn docs(&self) -> Result<Listing, String> {
        let mut listed = self.listed.lock().unwrap_or_else(|e| e.into_inner());
        let (code, said) = self.ask("/follow/list", serde_json::json!({"state": listed.as_ref().map(|(state, _)| state)}))?;
        match code {
            200 => {}
            401 | 403 => return Err("the key is not the server's".into()),
            404 => return Err("the server is an older Erle".into()),
            _ => return Err(format!("something went wrong on the server ({code})")),
        }
        if let (Some(true), Some((_, last))) = (said.get("same").and_then(|s| s.as_bool()), &*listed) {
            return Ok(last.clone());
        }
        let changed = said.get("notes").and_then(|c| c.as_object()).ok_or("the server is an older Erle")?;
        let now = Listing {
            folder: said.get("folder").and_then(|f| f.as_str()).map(String::from),
            notes: changed.iter().filter_map(|(name, at)| Some((name.clone(), at.as_u64()?))).collect(),
        };
        // An older Erle has no name for it, and tells all of it each time.
        *listed = said.get("state").and_then(|s| s.as_str()).map(|state| (state.to_string(), now.clone()));
        Ok(now)
    }

    fn text(&self, name: &str) -> Result<Option<Note>, String> {
        let (code, said) = self.ask("/follow/text", serde_json::json!({"name": name}))?;
        match code {
            200 => Ok(said.get("text").and_then(|t| t.as_str()).map(|text| Note { text: text.to_string(), marks: said.get("marks").and_then(|m| m.as_str()).and_then(Spine::kept) })),
            404 => Ok(None),
            _ => Err(format!("{name}: the server answered {code}")),
        }
    }

    fn write(&self, name: &str, was: &str, now: &str, marks: Option<&Spine>) -> Result<Wrote, String> {
        self.put("/follow/write", name, serde_json::json!({"name": name, "was": was, "now": now, "marks": marks.map(Spine::marks)}))
    }

    fn put_away(&self, name: &str, was: &str) -> Result<Wrote, String> {
        self.put("/follow/away", name, serde_json::json!({"name": name, "was": was}))
    }
}

impl Http {
    fn put(&self, path: &str, name: &str, body: serde_json::Value) -> Result<Wrote, String> {
        let (code, said) = self.ask(path, body)?;
        if code != 200 {
            return Err(format!("{name}: the server answered {code}"));
        }
        Ok(match said.get("changed").and_then(|c| c.as_str()) {
            Some(stands) => Wrote::Changed(stands.to_string()),
            None => Wrote::Down,
        })
    }
}

/// The server this computer follows, if any, and how that stands. One for the program.
static TARGET: Mutex<Option<(String, String)>> = Mutex::new(None);
static STATE: Mutex<String> = Mutex::new(String::new());

/// Follow this server from now on, or none.
pub fn set(target: Option<(String, String)>) {
    *TARGET.lock().unwrap_or_else(|e| e.into_inner()) = target;
    STATE.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

fn target() -> Option<(String, String)> {
    TARGET.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The server this computer follows, if any, to be asked.
pub fn server() -> Option<Http> {
    target().map(|(address, key)| Http::new(&address, &key))
}

/// How it stands after a round that these notes were left out of.
fn standing(stuck: &[String]) -> String {
    match stuck {
        [] => "in step".into(),
        [one] => format!("waiting: \"{one}\" can't be synced"),
        [one, others @ ..] => format!("waiting: \"{one}\" and {} more can't be synced", others.len()),
    }
}

/// Until the program ends: every few seconds bring this folder and the server's together, and
/// wait quietly while there is no server or it is out of reach.
pub fn run(root: PathBuf, log: crate::Log) {
    let mut following: Option<((String, String), Http, Follow)> = None;
    loop {
        let wanted = target();
        if following.as_ref().map(|(t, _, _)| t) != wanted.as_ref() {
            following = wanted.map(|t| (t.clone(), Http::new(&t.0, &t.1), Follow::new(root.clone())));
        }
        if let Some((_, server, follow)) = &mut following {
            let now = match follow.round(server) {
                Ok(round) => {
                    if round.up + round.down + round.together + round.away > 0 {
                        log(format!("  follows  {} up, {} down, {} brought together, {} taken away", round.up, round.down, round.together, round.away));
                    }
                    for why in &round.why {
                        log(format!("  follows  {why}"));
                    }
                    standing(&round.stuck)
                }
                Err(why) => format!("waiting: {why}"),
            };
            // Said when it changes, not every few seconds.
            let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
            if *state != now {
                log(format!("  follows  {} {now}", server.address));
                *state = now;
            }
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

/// `/follow`: which server and how it stands. `/follow/ask`: how many notes are here and there,
/// before the two folders become one. `/follow/set`: follow it, or with no server, none.
pub fn asked(app: &crate::App, path: &str, raw: &[u8]) -> axum::response::Response {
    use axum::http::StatusCode;
    let Some(root) = &app.folder else {
        return crate::refuse(StatusCode::CONFLICT, "no folder");
    };
    let asked: serde_json::Value = serde_json::from_slice(raw).unwrap_or_default();
    let named = |key: &str| asked.get(key).and_then(|v| v.as_str()).map(str::trim).filter(|v| !v.is_empty());
    match path {
        "/follow/ask" => {
            let (Some(server), Some(key)) = (named("server"), named("key")) else {
                return crate::refuse(StatusCode::BAD_REQUEST, "server and key");
            };
            match Http::new(server, key).docs() {
                Ok(there) => crate::json(StatusCode::OK, serde_json::json!({"here": Vault { root: root.clone() }.every().len(), "there": there.notes.len()})),
                Err(why) => crate::refuse(StatusCode::BAD_GATEWAY, &why),
            }
        }
        // What a computer that follows this one asks: every note, one of them letter for
        // letter, and to put one here if it still reads as that computer last saw it.
        "/follow/list" => {
            let _turn = crate::ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
            let mut all = serde_json::json!({"folder": name_of(root), "notes": Vault { root: root.clone() }.every()});
            let state = crate::short(&all.to_string());
            if named("state") == Some(state.as_str()) {
                return crate::json(StatusCode::OK, serde_json::json!({"state": state, "same": true}));
            }
            all["state"] = state.into();
            crate::json(StatusCode::OK, all)
        }
        "/follow/text" => {
            let Some(name) = named("name") else { return crate::refuse(StatusCode::BAD_REQUEST, "name") };
            let _turn = crate::ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
            let folder = Vault { root: root.clone() };
            match folder.whole(name) {
                Ok(Some(text)) => crate::json(StatusCode::OK, serde_json::json!({"marks": folder.marks(name, &text).map(|m| m.marks()), "text": text})),
                Ok(None) => crate::refuse(StatusCode::NOT_FOUND, "not there"),
                _ => crate::refuse(StatusCode::BAD_REQUEST, "name"),
            }
        }
        "/follow/write" | "/follow/away" => {
            let text = |key: &str| asked.get(key).and_then(|v| v.as_str());
            let (Some(name), Some(was)) = (named("name"), text("was")) else {
                return crate::refuse(StatusCode::BAD_REQUEST, "name and was");
            };
            let folder = Vault { root: root.clone() };
            // One at a time with every other change to a note here.
            let _turn = crate::ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
            let done = match (path, text("now")) {
                ("/follow/away", _) => folder.put_away(name, was),
                (_, Some(now)) => folder.put(name, was, now, text("marks").and_then(Spine::kept).as_ref()),
                _ => return crate::refuse(StatusCode::BAD_REQUEST, "now"),
            };
            match done {
                Ok(None) => crate::json(StatusCode::OK, serde_json::json!({"name": name})),
                Ok(Some(stands)) => crate::json(StatusCode::OK, serde_json::json!({"name": name, "changed": stands})),
                Err(erle_vault::Trouble::Folder(_)) => crate::refuse(StatusCode::INTERNAL_SERVER_ERROR, "folder"),
                Err(_) => crate::refuse(StatusCode::BAD_REQUEST, "name"),
            }
        }
        // This computer's own editor, for one that follows it. Never one it would have to ask
        // for: two computers that follow each other would ask for ever.
        "/follow/editor" => match app.editor.as_ref().map(|e| e.about()) {
            Some(Ok(about)) => crate::json(StatusCode::OK, serde_json::json!(about)),
            _ => crate::refuse(StatusCode::SERVICE_UNAVAILABLE, crate::editors::NONE),
        },
        "/follow/read" => {
            let Some(text) = asked.get("text").and_then(|t| t.as_str()) else {
                return crate::refuse(StatusCode::BAD_REQUEST, "text");
            };
            let request = asked.get("request").and_then(|r| r.as_str());
            match crate::reads(app, app.editor.as_deref(), text, request) {
                Ok(said) => {
                    let mut answer = serde_json::json!(crate::editors::Reading::from(said));
                    answer["asked"] = request.is_some().into();
                    crate::json(StatusCode::OK, answer)
                }
                Err(refused) => refused,
            }
        }
        // The same for hearing: a recording from a computer that follows this one, and what was
        // heard, tidied. Its names and what is said into which document are its own business.
        "/follow/hear" => {
            let heard = app.decoder.decode(raw).ok().and_then(|wav| app.ears.hear(wav.path()));
            match heard {
                Some(heard) => crate::json(StatusCode::OK, serde_json::json!({"heard": heard})),
                None => crate::refuse(StatusCode::SERVICE_UNAVAILABLE, "not heard"),
            }
        }
        "/follow/clean" => {
            let Some(text) = named("text") else { return crate::refuse(StatusCode::BAD_REQUEST, "text") };
            match app.cleaner.clean(text) {
                Some(text) => crate::json(StatusCode::OK, serde_json::json!({"text": text})),
                None => crate::refuse(StatusCode::SERVICE_UNAVAILABLE, "not tidied"),
            }
        }
        "/follow/set" => {
            set(named("server").zip(named("key")).map(|(s, k)| (s.to_string(), k.to_string())));
            crate::json(StatusCode::OK, serde_json::json!({"server": server().map(|s| s.address)}))
        }
        _ => {
            let state = STATE.lock().unwrap_or_else(|e| e.into_inner()).clone();
            crate::json(StatusCode::OK, serde_json::json!({"server": server().map(|s| s.address), "say": erle_core::words::standing(&state), "state": state}))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erle_core::spine::{Kind, Op};

    #[test]
    fn an_address_with_nothing_said_goes_over_https_unless_it_is_private() {
        assert_eq!(whole("erle.example"), "https://erle.example");
        assert_eq!(whole("100.64.0.12:8439"), "http://100.64.0.12:8439");
        assert_eq!(whole("laptop:8439"), "http://laptop:8439");
        // Said to go plainly, it is refused and not changed.
        assert_eq!(whole("http://erle.example"), "http://erle.example");
    }

    #[test]
    fn the_key_and_the_notes_go_in_the_clear_only_on_a_private_network() {
        for yes in ["https://erle.example.com", "http://192.168.1.4:8439", "http://100.101.2.3:8439", "http://127.0.0.1", "http://[fd7a::1]:8439", "http://laptop", "http://laptop.tail1.ts.net"] {
            assert!(may_go_to(yes), "{yes}");
        }
        for no in ["http://erle.example.com", "http://8.8.8.8:8439", "http://100.200.1.1", "http://laptop@evil.com", "http://[2001:db8::1]", "http://", "ftp://laptop"] {
            assert!(!may_go_to(no), "{no}");
        }
    }

    /// A server that is a folder: the same calls the service makes for `/follow/list`,
    /// `/follow/text` and `/follow/write`.
    struct There(Vault);
    impl Server for There {
        fn docs(&self) -> Result<Listing, String> {
            Ok(Listing { folder: name_of(&self.0.root), notes: self.0.every() })
        }
        fn put_away(&self, name: &str, was: &str) -> Result<Wrote, String> {
            match self.0.put_away(name, was) {
                Ok(Some(stands)) => Ok(Wrote::Changed(stands)),
                Ok(None) => Ok(Wrote::Down),
                Err(_) => Err("refused".into()),
            }
        }
        fn text(&self, name: &str) -> Result<Option<Note>, String> {
            Ok(self.0.whole(name).map_err(|_| "name")?.map(|text| Note { marks: self.0.marks(name, &text), text }))
        }
        fn write(&self, name: &str, was: &str, now: &str, marks: Option<&Spine>) -> Result<Wrote, String> {
            match self.0.put(name, was, now, marks) {
                Ok(Some(stands)) => Ok(Wrote::Changed(stands)),
                Ok(None) => Ok(Wrote::Down),
                Err(_) => Err("refused".into()),
            }
        }
    }
    struct Away;
    impl Server for Away {
        fn docs(&self) -> Result<Listing, String> {
            Err("out of reach".into())
        }
        fn put_away(&self, _: &str, _: &str) -> Result<Wrote, String> {
            Err("out of reach".into())
        }
        fn text(&self, _: &str) -> Result<Option<Note>, String> {
            Err("out of reach".into())
        }
        fn write(&self, _: &str, _: &str, _: &str, _: Option<&Spine>) -> Result<Wrote, String> {
            Err("out of reach".into())
        }
    }

    fn pair() -> (tempfile::TempDir, tempfile::TempDir, Follow, There) {
        let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (follow, server) = (Follow::new(here.path().to_path_buf()), There(Vault { root: there.path().to_path_buf() }));
        (here, there, follow, server)
    }
    fn note(dir: &tempfile::TempDir, name: &str) -> String {
        std::fs::read_to_string(dir.path().join(format!("{name}.md"))).unwrap_or_default()
    }
    fn set(dir: &tempfile::TempDir, name: &str, text: &str) {
        let path = dir.path().join(format!("{name}.md"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    /// Rounds until nothing moves, and the two folders read the same.
    fn settle(follow: &mut Follow, server: &There, here: &tempfile::TempDir, there: &tempfile::TempDir) {
        for _ in 0..6 {
            if follow.round(server).unwrap() == Round::default() {
                break;
            }
        }
        assert_eq!(follow.round(server).unwrap(), Round::default(), "it does not come to rest");
        let names: Vec<String> = follow.here.every().into_keys().collect();
        assert_eq!(names, server.0.every().into_keys().collect::<Vec<_>>());
        for name in names {
            assert_eq!(note(here, &name), note(there, &name), "{name}");
        }
    }

    #[test]
    fn two_folders_become_one_and_nothing_in_either_is_lost() {
        let (here, there, mut follow, server) = pair();
        set(&here, "Only here", "Mine.\n");
        set(&there, "Only there", "Theirs.\n");
        set(&there, "Work/Deep", "In a folder.\n");
        set(&here, "Same", "The same on both.\n");
        set(&there, "Same", "The same on both.\n");
        set(&here, "Both", "First part.\n\nSecond part, as I have it.\n");
        set(&there, "Both", "First part.\n\nSecond part, as the server has it.\n");
        settle(&mut follow, &server, &here, &there);
        assert_eq!(follow.here.documents(), ["Both", "Only here", "Only there", "Same", "Work/Deep"]);
    }

    #[test]
    fn the_notes_that_are_not_documents_travel_too() {
        let (here, there, mut follow, server) = pair();
        set(&there, "Style sheet", "ingred = Ingrid\n");
        set(&there, "Templates/Writing/Board paper", "# Summary\n");
        set(&there, "Walks/2026-12-26", "Said on the walk.\n");
        set(&here, "Erle/Editor", "Keep my short sentences.\n");
        set(&here, ".obsidian/workspace", "not a note of mine\n");
        settle(&mut follow, &server, &here, &there);
        assert_eq!(note(&here, "Walks/2026-12-26"), "Said on the walk.\n");
        assert_eq!(note(&here, "Templates/Writing/Board paper"), "# Summary\n");
        assert_eq!(note(&there, "Erle/Editor"), "Keep my short sentences.\n");
        assert!(!there.path().join(".obsidian").exists(), "what is hidden stays where it is");
        // A name that would leave the folder is refused on both sides.
        assert!(follow.here.put("../Outside", "", "x", None).is_err() && server.0.whole("a/../../b").is_err());
    }

    #[test]
    fn nobody_remembers_what_a_note_was_and_both_sides_are_kept() {
        let (here, there, mut follow, server) = pair();
        set(&here, "Both", "First part.\n\nSecond part, as I have it.\n");
        set(&there, "Both", "First part.\n\nSecond part, as the server has it.\n");
        settle(&mut follow, &server, &here, &there);
        // Nobody remembers what "Both" was: what is the same stands once, what differs from both.
        let both = note(&here, "Both");
        assert_eq!(both.matches("First part.").count(), 1, "{both}");
        assert!(both.contains("as I have it.") && both.contains("as the server has it."), "{both}");
    }

    #[test]
    fn a_change_on_either_side_arrives_on_the_other() {
        let (here, there, mut follow, server) = pair();
        set(&there, "Plan", "One.\n\nTwo.\n");
        settle(&mut follow, &server, &here, &there);
        set(&here, "Plan", "One.\n\nTwo.\n\nThree, typed here.\n");
        assert_eq!(follow.round(&server).unwrap().up, 1);
        assert_eq!(note(&there, "Plan"), "One.\n\nTwo.\n\nThree, typed here.\n");
        set(&there, "Plan", "One, from the phone.\n\nTwo.\n\nThree, typed here.\n");
        settle(&mut follow, &server, &here, &there);
        assert_eq!(note(&here, "Plan"), "One, from the phone.\n\nTwo.\n\nThree, typed here.\n");
    }

    #[test]
    fn written_on_both_sides_while_out_of_reach_both_are_kept() {
        let (here, there, mut follow, server) = pair();
        set(&there, "Plan", "One.\n\nTwo.\n\nThree.\n");
        settle(&mut follow, &server, &here, &there);
        // Out of reach: this folder is written in, and nothing else happens.
        set(&here, "Plan", "One, at the desk.\n\nTwo.\n\nThree.\n");
        assert!(follow.round(&Away).is_err());
        assert_eq!(note(&here, "Plan"), "One, at the desk.\n\nTwo.\n\nThree.\n");
        set(&there, "Plan", "One.\n\nTwo.\n\nThree, on the phone.\n");
        settle(&mut follow, &server, &here, &there);
        assert_eq!(note(&here, "Plan"), "One, at the desk.\n\nTwo.\n\nThree, on the phone.\n");
        // The same words changed on both sides: both stand.
        set(&here, "Plan", "One, at the desk.\n\nTwo, mine.\n\nThree, on the phone.\n");
        set(&there, "Plan", "One, at the desk.\n\nTwo, theirs.\n\nThree, on the phone.\n");
        settle(&mut follow, &server, &here, &there);
        let plan = note(&here, "Plan");
        assert!(plan.contains("mine") && plan.contains("theirs"), "{plan}");
    }

    #[test]
    fn a_note_taken_away_on_one_side_is_away_on_the_other_and_in_its_trash() {
        let (here, there, mut follow, server) = pair();
        for name in ["Here", "There", "Both"] {
            set(&there, name, "One.\n");
        }
        settle(&mut follow, &server, &here, &there);
        let remove = |dir: &tempfile::TempDir, name: &str| std::fs::remove_file(dir.path().join(format!("{name}.md"))).unwrap();
        remove(&here, "Here");
        remove(&there, "There");
        remove(&here, "Both");
        remove(&there, "Both");
        assert_eq!(follow.round(&server).unwrap().away, 2);
        settle(&mut follow, &server, &here, &there);
        assert!(follow.here.every().is_empty());
        assert_eq!((note(&there, ".trash/Here"), note(&here, ".trash/There")), ("One.\n".into(), "One.\n".into()));
        // Put back as it was, it is a note again.
        set(&here, "Both", "One.\n");
        set(&there, "Here", "One.\n");
        settle(&mut follow, &server, &here, &there);
        assert_eq!(follow.here.documents(), ["Both", "Here"]);
        // Taken away again: the one in the trash is not written over.
        remove(&here, "Here");
        settle(&mut follow, &server, &here, &there);
        assert_eq!(note(&there, ".trash/Here 2"), "One.\n");
    }

    #[test]
    fn a_note_taken_away_and_written_in_on_the_other_side_comes_back() {
        let (here, there, mut follow, server) = pair();
        set(&there, "Plan", "One.\n");
        settle(&mut follow, &server, &here, &there);
        std::fs::remove_file(here.path().join("Plan.md")).unwrap();
        set(&there, "Plan", "One.\n\nTwo, from the phone.\n");
        settle(&mut follow, &server, &here, &there);
        assert_eq!(note(&here, "Plan"), "One.\n\nTwo, from the phone.\n");
        std::fs::remove_file(there.path().join("Plan.md")).unwrap();
        set(&here, "Plan", "Written at the desk.\n");
        settle(&mut follow, &server, &here, &there);
        assert_eq!(note(&there, "Plan"), "Written at the desk.\n");
    }

    #[test]
    fn a_renamed_folder_is_renamed_on_the_other_side() {
        let (here, there, mut follow, server) = pair();
        for n in 0..40 {
            set(&there, &format!("Work/Note {n}"), &format!("Number {n}.\n"));
        }
        settle(&mut follow, &server, &here, &there);
        std::fs::rename(here.path().join("Work"), here.path().join("Job")).unwrap();
        settle(&mut follow, &server, &here, &there);
        assert_eq!(server.0.every().len(), 40);
        assert_eq!(note(&there, "Job/Note 7"), "Number 7.\n");
        assert!(!there.path().join("Work").exists());
    }

    #[test]
    fn a_folder_that_is_suddenly_empty_empties_no_other() {
        let (here, there, mut follow, server) = pair();
        for n in 0..40 {
            set(&there, &format!("Note {n}"), &format!("Number {n}.\n"));
        }
        settle(&mut follow, &server, &here, &there);
        // The notes are gone, and the folder is still the same one.
        for n in 0..40 {
            std::fs::remove_file(there.path().join(format!("Note {n}.md"))).unwrap();
        }
        settle(&mut follow, &server, &here, &there);
        assert_eq!(follow.here.every().len(), 40);
        // Another folder in its place, or another server: nothing was agreed with that one.
        let other = tempfile::tempdir().unwrap();
        set(&other, "Theirs", "Another folder.\n");
        let elsewhere = There(Vault { root: other.path().to_path_buf() });
        settle(&mut follow, &elsewhere, &here, &other);
        assert_eq!(elsewhere.0.every().len(), 41);
    }

    /// Whose each part is, as this folder knows it.
    fn whose(vault: &Vault, name: &str) -> Vec<(String, &'static str)> {
        vault.open(name).unwrap().blocks().iter().map(|b| (b.text.clone(), b.kind.name())).collect()
    }
    fn say(vault: &Vault, name: &str, text: &str) {
        vault.change(name, &Op::Add { level: 0, text: text.into(), kind: Kind::Said, after: vault.open(name).unwrap().blocks().last().map(|b| b.id) }, "then").unwrap();
    }

    #[test]
    fn whose_words_they_are_travels_with_the_note() {
        let (here, there, mut follow, server) = pair();
        set(&there, "Plan", "Typed.\n");
        say(&server.0, "Plan", "said on the phone");
        settle(&mut follow, &server, &here, &there);
        let plan = [("Typed.".to_string(), "by hand"), ("said on the phone".into(), "said")];
        assert_eq!(whose(&follow.here, "Plan"), plan);
        // Back the other way, with undo here not going past what came from there.
        say(&follow.here, "Plan", "said at the desk");
        settle(&mut follow, &server, &here, &there);
        assert_eq!(whose(&server.0, "Plan")[1..], [("said on the phone".into(), "said"), ("said at the desk".into(), "said")]);
        assert!(server.0.change("Plan", &Op::Undo, "then").is_err());
        // On both sides at once: each part is still whose it was, under a number of its own.
        say(&follow.here, "Plan", "one more at the desk");
        server.0.change("Plan", &Op::Add { level: 0, text: "one more on the phone".into(), kind: Kind::Said, after: None }, "then").unwrap();
        settle(&mut follow, &server, &here, &there);
        assert_eq!(whose(&server.0, "Plan"), whose(&follow.here, "Plan"));
        assert_eq!(whose(&server.0, "Plan").iter().filter(|(_, kind)| *kind == "said").count(), 4);
        let ids: BTreeSet<u32> = server.0.open("Plan").unwrap().blocks().iter().map(|b| b.id).collect();
        assert_eq!(ids.len(), 5);
        // Renamed here in another program.
        std::fs::rename(here.path().join("Plan.md"), here.path().join("Board paper.md")).unwrap();
        settle(&mut follow, &server, &here, &there);
        for vault in [&server.0, &follow.here] {
            assert_eq!(whose(vault, "Board paper").iter().filter(|(_, kind)| *kind == "said").count(), 4);
        }
    }

    #[test]
    fn what_was_cut_after_an_answer_was_lost_stays_cut() {
        /// Does as it is asked, and is not heard.
        struct Mute<'a>(&'a There);
        impl Server for Mute<'_> {
            fn docs(&self) -> Result<Listing, String> {
                self.0.docs()
            }
            fn text(&self, name: &str) -> Result<Option<Note>, String> {
                self.0.text(name)
            }
            fn write(&self, name: &str, was: &str, now: &str, marks: Option<&Spine>) -> Result<Wrote, String> {
                self.0.write(name, was, now, marks)?;
                Err("out of reach".into())
            }
            fn put_away(&self, _: &str, _: &str) -> Result<Wrote, String> {
                Err("out of reach".into())
            }
        }
        let (here, there, mut follow, server) = pair();
        for name in ["Plan", "Gone"] {
            set(&here, name, "One.\n");
        }
        settle(&mut follow, &server, &here, &there);
        for name in ["Plan", "Gone"] {
            set(&here, name, "One.\n\nTwo, on the train.\n");
            // One note a round: the first that is not heard ends it.
            follow.round(&Mute(&server)).unwrap_err();
        }
        assert_eq!(note(&there, "Plan"), "One.\n\nTwo, on the train.\n");
        set(&here, "Plan", "One.\n");
        std::fs::remove_file(here.path().join("Gone.md")).unwrap();
        settle(&mut follow, &server, &here, &there);
        assert_eq!(note(&there, "Plan"), "One.\n");
        assert_eq!(follow.here.documents(), ["Plan"]);
    }

    #[test]
    fn each_side_learns_what_the_other_knows_about_a_note_they_both_had() {
        let (here, there, mut follow, server) = pair();
        for dir in [&here, &there] {
            set(dir, "Plan", "Typed.\n");
        }
        say(&follow.here, "Plan", "said at the desk");
        let text = note(&here, "Plan");
        set(&there, "Plan", &text);
        settle(&mut follow, &server, &here, &there);
        assert_eq!(whose(&server.0, "Plan")[1], ("said at the desk".into(), "said"));
        assert_eq!(whose(&server.0, "Plan"), whose(&follow.here, "Plan"));
        assert_eq!((note(&here, "Plan"), note(&there, "Plan")), (text.clone(), text));
    }

    #[test]
    fn one_note_the_server_refuses_does_not_hold_up_the_others() {
        /// A server on a computer that cannot have an exclamation mark in a file's name.
        struct Picky<'a>(&'a There);
        impl Server for Picky<'_> {
            fn docs(&self) -> Result<Listing, String> {
                self.0.docs()
            }
            fn text(&self, name: &str) -> Result<Option<Note>, String> {
                self.0.text(name)
            }
            fn write(&self, name: &str, was: &str, now: &str, marks: Option<&Spine>) -> Result<Wrote, String> {
                if name.contains('!') { Err(format!("{name}: the server answered 500")) } else { self.0.write(name, was, now, marks) }
            }
            fn put_away(&self, name: &str, was: &str) -> Result<Wrote, String> {
                self.0.put_away(name, was)
            }
        }
        let (here, there, mut follow, server) = pair();
        for name in ["A plan", "What now!", "Yard"] {
            set(&here, name, "One.\n");
        }
        let round = follow.round(&Picky(&server)).unwrap();
        assert_eq!((round.up, round.stuck.clone(), round.why.len()), (2, vec!["What now!".to_string()], 1));
        assert_eq!((note(&there, "A plan"), note(&there, "Yard")), ("One.\n".into(), "One.\n".into()));
        assert_eq!(standing(&round.stuck), "waiting: \"What now!\" can't be synced");
        // Said once, and still known to be missing.
        let round = follow.round(&Picky(&server)).unwrap();
        assert_eq!((round.up, round.stuck.len(), round.why.len()), (0, 1, 0));
        // Written in, it is tried again, and the server takes it now.
        std::thread::sleep(Duration::from_millis(20));
        set(&here, "What now!", "One.\n\nTwo.\n");
        settle(&mut follow, &server, &here, &there);
        assert_eq!(note(&there, "What now!"), "One.\n\nTwo.\n");
    }

    #[test]
    fn a_note_that_cannot_be_read_was_not_taken_away() {
        let (here, there, mut follow, server) = pair();
        set(&there, "Plan", "One.\n");
        settle(&mut follow, &server, &here, &there);
        std::fs::write(here.path().join("Plan.md"), [0xff, 0xfe, 0x00]).unwrap();
        follow.round(&server).unwrap();
        assert_eq!(note(&there, "Plan"), "One.\n");
    }

    #[test]
    fn a_note_written_in_while_it_is_being_brought_down_is_left_alone() {
        let (here, there, follow, _server) = pair();
        set(&here, "Plan", "What I am typing now.\n");
        assert!(!follow.take("Plan", Some("What I had a moment ago.\n"), "The server's.\n", None));
        assert_eq!(note(&here, "Plan"), "What I am typing now.\n");
        let _ = there;
    }

    /// The writers of `spec/Follow.tla` and `spec/Whose.tla`, on both real folders: they say and
    /// type, cut and take the note away when they like, also between the follower's look and its
    /// write. Some of it is done in Erle, and some in another program.
    struct Writers {
        here: Vault,
        there: Vault,
        dice: u64,
        fresh: u32,
        typed: BTreeSet<String>,
        gone: BTreeSet<String>,
        /// Cut after the two agreed, and not while it could not be known that they had.
        cut: BTreeSet<String>,
        /// What the server was last sent and has not answered, as far as the follower knows.
        sent: Option<String>,
        /// Taken away while the other side read as was agreed, and not written in since.
        stays: bool,
        unsure: bool,
        /// What was not typed by hand, and whose it is.
        whose: BTreeMap<String, Kind>,
        trace: Vec<String>,
    }
    impl Writers {
        fn roll(&mut self, sides: u64) -> u64 {
            self.dice ^= self.dice << 13;
            self.dice ^= self.dice >> 7;
            self.dice ^= self.dice << 17;
            self.dice % sides
        }
        fn act(&mut self) {
            let at_here = self.roll(2) == 0;
            let (side, other) = if at_here { (&self.here, &self.there) } else { (&self.there, &self.here) };
            let path = side.root.join("Plan.md");
            let (stands, across) = (side.whole("Plan").unwrap(), other.whole("Plan").unwrap());
            let agreed = std::fs::read_to_string(self.here.root.join(".erle/base/Plan.md")).ok();
            let sent = std::fs::read_to_string(self.here.root.join(".erle/sent/Plan.md")).ok();
            // Written there before the follower knew that its own had arrived: it cannot find out.
            self.unsure = (self.unsure && sent.is_some()) || (!at_here && sent.is_some() && sent == stands);
            if self.unsure {
                self.cut.clear();
            }
            let mut parts: Vec<String> = words(stands.as_deref());
            let what = self.roll(10);
            let place = self.roll(parts.len() as u64 + 1) as usize;
            if what < 6 {
                self.fresh += 1;
                let word = format!("w{}", self.fresh);
                self.typed.insert(word.clone());
                self.stays = false;
                let kind = [None, Some(Kind::Said), Some(Kind::Edited)][self.roll(3) as usize];
                if let (Some(kind), true) = (kind, stands.is_some()) {
                    // In Erle, which writes down whose it is.
                    let side = if at_here { &self.here } else { &self.there };
                    let after = side.open("Plan").unwrap().blocks().get(place).map(|b| b.id);
                    side.change("Plan", &Op::Add { level: 0, text: word.clone(), kind, after }, "then").unwrap();
                    self.trace.push(format!("{} {} {word}", if at_here { "here" } else { "there" }, kind.name()));
                    self.whose.insert(word, kind);
                    return;
                }
                parts.insert(place, word);
            } else if parts.is_empty() {
                return;
            } else if what < 9 {
                let word = parts.remove(place.min(parts.len() - 1));
                if agreed.is_some() && !self.unsure {
                    self.cut.insert(word.clone());
                }
                self.gone.insert(word);
                self.stays = false;
            } else {
                self.gone.extend(parts);
                self.cut.clear();
                self.stays = !self.unsure && if across.is_none() { self.stays } else { agreed.is_some() && (across == agreed || (at_here && across.is_some() && across == sent)) };
                std::fs::remove_file(&path).unwrap();
                self.trace.push(format!("{} away", if at_here { "here" } else { "there" }));
                return;
            }
            std::fs::write(&path, parts.iter().map(|w| format!("{w}\n\n")).collect::<String>()).unwrap();
            self.trace.push(format!("{} {parts:?}", if at_here { "here" } else { "there" }));
        }
        fn promises(&self) {
            let (here, there) = (words(self.here.whole("Plan").unwrap().as_deref()), words(self.there.whole("Plan").unwrap().as_deref()));
            let stand: BTreeSet<String> = here.iter().chain(&there).cloned().collect();
            assert!(stand.is_subset(&self.typed), "nobody typed all of {stand:?}\n{:#?}", self.trace);
            let lost: Vec<_> = self.typed.iter().filter(|w| !self.gone.contains(*w) && !stand.contains(*w)).collect();
            assert!(lost.is_empty(), "lost {lost:?}\n{:#?}", self.trace);
        }
        /// At rest both sides say of every part whose it is.
        fn count(&self) {
            for side in [&self.here, &self.there] {
                for block in side.open("Plan").iter().flat_map(|doc| doc.blocks()) {
                    let whose = self.whose.get(&block.text).copied().unwrap_or(Kind::Hand);
                    assert_eq!(block.kind, whose, "{} in {}\n{:#?}", block.text, side.root.display(), self.trace);
                }
            }
        }
    }
    fn words(text: Option<&str>) -> Vec<String> {
        text.unwrap_or("").split_whitespace().map(String::from).collect()
    }
    /// The server, with writers who may do something before any answer, and a line that drops. Some of
    /// what it is sent it refuses.
    struct Busy(std::cell::RefCell<Writers>, There);
    impl Busy {
        fn meanwhile(&self) -> Result<(), String> {
            let mut writers = self.0.borrow_mut();
            if writers.roll(3) == 0 {
                writers.act();
            }
            if writers.roll(12) == 0 { Err("out of reach".into()) } else { Ok(()) }
        }
    }
    impl Busy {
        /// It was done, and the answer may not arrive.
        fn heard(&self) -> Result<(), String> {
            self.meanwhile()
        }
    }
    impl Server for Busy {
        fn docs(&self) -> Result<Listing, String> {
            self.1.docs()
        }
        fn text(&self, name: &str) -> Result<Option<Note>, String> {
            self.meanwhile()?;
            let note = self.1.text(name);
            // It reads as was sent: that is agreed, and nothing waits for an answer.
            let mut writers = self.0.borrow_mut();
            if note.as_ref().is_ok_and(|n| n.as_ref().is_some_and(|n| Some(&n.text) == writers.sent.as_ref())) {
                writers.sent = None;
            }
            note
        }
        fn write(&self, name: &str, was: &str, now: &str, marks: Option<&Spine>) -> Result<Wrote, String> {
            {
                // Something else is sent, and the follower will not learn that the one before arrived.
                let mut writers = self.0.borrow_mut();
                let stands = writers.there.whole("Plan").unwrap();
                if writers.sent.is_some() && stands == writers.sent && writers.sent.as_deref() != Some(now) {
                    (writers.unsure, writers.stays) = (true, false);
                    writers.cut.clear();
                }
                writers.sent = Some(now.into());
            }
            self.meanwhile()?;
            if self.0.borrow_mut().roll(8) == 0 {
                return Err(format!("{name}: the server answered 500"));
            }
            let wrote = self.1.write(name, was, now, marks);
            self.heard()?;
            if wrote.is_ok() {
                self.0.borrow_mut().sent = None;
            }
            wrote
        }
        fn put_away(&self, name: &str, was: &str) -> Result<Wrote, String> {
            self.meanwhile()?;
            let wrote = self.1.put_away(name, was);
            self.heard()?;
            wrote
        }
    }

    #[test]
    fn whatever_the_writers_do_the_code_keeps_what_the_spec_promises() {
        let (mut cut, mut refused) = (0, 0);
        for seed in 1..=300u64 {
            let (here, there, mut follow, server) = pair();
            let vault = |dir: &tempfile::TempDir| Vault { root: dir.path().to_path_buf() };
            let writers = Writers { here: vault(&here), there: vault(&there), dice: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15), fresh: 0, typed: BTreeSet::new(), gone: BTreeSet::new(), cut: BTreeSet::new(), sent: None, stays: false, unsure: false, whose: BTreeMap::new(), trace: vec![format!("seed {seed}")] };
            let busy = Busy(writers.into(), server);
            for _ in 0..40 {
                if busy.0.borrow_mut().roll(2) == 0 {
                    busy.0.borrow_mut().act();
                } else {
                    let round = follow.round(&busy);
                    refused += round.as_ref().map_or(0, |round| round.why.len());
                    busy.0.borrow_mut().trace.push(format!("round {round:?}"));
                }
                busy.0.borrow().promises();
            }
            // The writing stops, and the server refuses nothing: the two come to read the same.
            follow.refused.clear();
            settle(&mut follow, &busy.1, &here, &there);
            let writers = busy.0.borrow();
            writers.promises();
            writers.count();
            let back: Vec<_> = words(writers.here.whole("Plan").unwrap().as_deref()).into_iter().filter(|w| writers.cut.contains(w)).collect();
            cut += writers.cut.len();
            assert!(back.is_empty(), "cut, and back again: {back:?}\n{:#?}", writers.trace);
            assert!(!writers.stays || follow.here.every().is_empty(), "it came back\n{:#?}", writers.trace);
        }
        assert!(cut > 100 && refused > 100, "it hardly did anything: {cut} {refused}");
    }
}
