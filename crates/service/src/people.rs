//! Several people on one server. The owner has the key and the folder it was started with.
//! Everybody else is added by name (`erle add Kari`), with a key and a folder of their own. They
//! share what hears, tidies and reads, and nothing they write. What this promises is in
//! `spec/People.tla`.
//!
//! Nobody types a key. It comes in an invitation, `erle://<address>/<key>`, shown as a code for a
//! phone's camera. Each invitation has a key of its own, so that a person may have several
//! devices, and none of them had to be told another's.
//!
//! The file that says who they are holds what each key is known by, and no key.

use crate::near::Near;
use crate::{short, App};
use erle_core::pipe::Keys;
use erle_core::typing::Landed;
use qrcodegen::{QrCode, QrCodeEcc};
use std::collections::HashMap;
use std::io::Write;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// Finding by meaning, in this folder.
pub type Finds = Arc<dyn Fn(PathBuf) -> Arc<Near> + Send + Sync>;

pub struct People {
    /// A line for each: what their key is known by, and their name.
    file: PathBuf,
    /// Where their folders are, each under its person's name.
    home: PathBuf,
    finds: Option<Finds>,
    /// Those who have been here since this started, by name.
    here: Mutex<HashMap<String, Arc<App>>>,
}

/// What a guest may ask for: what is done with their own words and in their own folder. All else
/// is for the owner, whose computer this is.
pub fn may(path: &str) -> bool {
    matches!(path, "/check" | "/turn" | "/others" | "/learnt" | "/edit" | "/ask" | "/editor" | "/transcribe" | "/docs" | "/docs/find" | "/note" | "/note/change" | "/note/back")
        || path == "/doc"
        || path.starts_with("/doc/")
        || matches!(path, "/follow/list" | "/follow/text" | "/follow/write" | "/follow/away" | "/follow/editor" | "/follow/read" | "/follow/hear" | "/follow/clean")
}

struct NoKeys;
impl Keys for NoKeys {
    fn put(&self, _: &str) -> Landed {
        Landed::Nowhere
    }
}

/// Where a person's settings are, and where what programs keep for them is.
fn places() -> Option<(PathBuf, PathBuf)> {
    let set = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    let windows = |name: &str| set(name).filter(|_| cfg!(windows));
    let settings = set("XDG_CONFIG_HOME").or_else(|| windows("APPDATA")).or_else(|| Some(set("HOME")?.join(".config")))?;
    let kept = set("XDG_DATA_HOME").or_else(|| windows("LOCALAPPDATA")).or_else(|| Some(set("HOME")?.join(".local/share")))?;
    Some((settings.join("erle/people"), kept.join("erle/people")))
}

/// The folder the service's settings are in.
pub fn settings() -> Option<PathBuf> {
    places()?.0.parent().map(Path::to_path_buf)
}

/// Where recordings wait until something can hear them.
pub fn held() -> Option<PathBuf> {
    Some(places()?.1.with_file_name("held"))
}

/// Where a new Erle waits until it is put in, and what is remembered about it.
pub fn update() -> Option<PathBuf> {
    Some(places()?.1.with_file_name("update"))
}

/// A name that can be a folder's, on any computer.
fn named(name: &str) -> Result<String, String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let fits = name.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '\''));
    if name.is_empty() || name.chars().count() > 40 || !fits {
        return Err("A name is letters and numbers, 40 at most.".into());
    }
    Ok(name)
}

/// A folder's name does not tell capitals apart on every computer, so neither does this.
fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl People {
    pub fn new(file: PathBuf, home: PathBuf, finds: Option<Finds>) -> People {
        People { file, home, finds, here: Mutex::new(HashMap::new()) }
    }

    /// Those of this computer.
    pub fn of_this_computer(finds: Option<Finds>) -> Option<People> {
        places().map(|(file, home)| People::new(file, home, finds))
    }

    fn read(&self) -> Result<Vec<(String, String)>, String> {
        match std::fs::read_to_string(&self.file) {
            Ok(text) => Ok(text.lines().filter_map(|l| l.split_once(' ')).filter(|(_, name)| named(name).as_deref() == Ok(*name)).map(|(mark, name)| (mark.to_string(), name.to_string())).collect()),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(why) => Err(format!("{}: {why}", self.file.display())),
        }
    }

    /// Readable by the owner alone, and whole or not there at all.
    fn write(&self, all: &[(String, String)]) -> Result<(), String> {
        let why = |e: std::io::Error| format!("{}: {e}", self.file.display());
        let dir = self.file.parent().expect("it is in a folder");
        std::fs::create_dir_all(dir).map_err(why)?;
        let mut file = tempfile::NamedTempFile::new_in(dir).map_err(why)?;
        for (mark, name) in all {
            writeln!(file, "{mark} {name}").map_err(why)?;
        }
        file.persist(&self.file).map(|_| ()).map_err(|e| why(e.error))
    }

    pub fn names(&self) -> Result<Vec<String>, String> {
        let mut names: Vec<String> = Vec::new();
        for (_, name) in self.read()? {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        Ok(names)
    }

    /// One more key for this person, who is there from now on if they were not. Their name as it
    /// is written down, and where their notes are: notes from before are theirs.
    pub fn add(&self, name: &str, key: &str) -> Result<(String, PathBuf), String> {
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let mut name = named(name)?;
        let mut all = self.read()?;
        if let Some((_, there)) = all.iter().find(|(_, n)| same(n, &name)) {
            name = there.clone();
        }
        let folder = self.home.join(&name);
        std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        all.push((short(key), name.clone()));
        self.write(&all)?;
        Ok((name, folder))
    }

    /// None of their keys opens anything from now on. Their notes stay.
    pub fn remove(&self, name: &str) -> Result<(String, PathBuf), String> {
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let mut all = self.read()?;
        let (_, name) = all.iter().find(|(_, n)| same(n, name.trim())).cloned().ok_or_else(|| format!("{} is not there", name.trim()))?;
        all.retain(|(_, n)| *n != name);
        self.write(&all)?;
        let folder = self.home.join(&name);
        Ok((name, folder))
    }

    /// Whose key this is, as the service they get: the owner's, with everything that is the
    /// owner's own taken out of it. Looked up each time, so who is removed is out at once.
    pub fn who(&self, owner: &App, key: &str) -> Option<Arc<App>> {
        let mark = short(key);
        let all = self.read().unwrap_or_else(|why| {
            (owner.log)(format!("  people   {why}"));
            Vec::new()
        });
        let mut here = self.here.lock().unwrap_or_else(PoisonError::into_inner);
        here.retain(|known, _| all.iter().any(|(_, name)| name == known));
        let (_, name) = all.iter().find(|(known, _)| *known == mark)?;
        self.guest(owner, name, &mut here)
    }

    /// Everybody whose folder is one of those `wanted`, as the service they get.
    pub fn whose(&self, owner: &App, wanted: impl Fn(&Path) -> bool) -> Vec<Arc<App>> {
        let names = self.names().unwrap_or_default();
        let mut here = self.here.lock().unwrap_or_else(PoisonError::into_inner);
        names.iter().filter(|name| wanted(&self.home.join(name))).filter_map(|name| self.guest(owner, name, &mut here)).collect()
    }

    fn guest(&self, owner: &App, name: &str, here: &mut HashMap<String, Arc<App>>) -> Option<Arc<App>> {
        if let Some(app) = here.get(name) {
            return Some(app.clone());
        }
        // Their notes would be the owner's too.
        if owner.folder.as_deref().is_some_and(|own| within(&self.home, own) || within(own, &self.home)) {
            (owner.log)(format!("  people   nobody is let in: {} is in the owner's folder, or around it", self.home.display()));
            return None;
        }
        let folder = self.home.join(name);
        let app = Arc::new(App {
            key: String::new(),
            log_text: false,
            names: folder.join("Style sheet.md"),
            house: folder.join("Erle/Editor.md"),
            near: self.finds.as_ref().map(|finds| finds(folder.clone())),
            folder: Some(folder),
            keys: Arc::new(NoKeys),
            assistant: None,
            people: None,
            ..owner.clone()
        });
        here.insert(name.to_string(), app.clone());
        Some(app)
    }
}

/// A change reads the file and writes it, one at a time.
static TURN: Mutex<()> = Mutex::new(());

pub fn key() -> String {
    use base64::Engine;
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).expect("the system has random numbers");
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// This computer's address on a VPN such as Tailscale, which encrypts what goes there, if it is
/// on one. Asking which way it would send sends nothing.
pub fn on_a_vpn() -> Option<IpAddr> {
    let out = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    out.connect("100.100.100.100:53").ok()?;
    match out.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1]) => Some(IpAddr::V4(ip)),
        _ => None,
    }
}

/// Where another device reaches this one, listening as it does (`bind:port`). None if it does not.
pub fn reached(here: &str) -> Option<String> {
    let (host, port) = here.rsplit_once(':')?;
    let alone = host == "localhost" || host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback());
    let everywhere = host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok_and(|ip| ip.is_unspecified());
    match (alone, everywhere) {
        (true, _) => None,
        (_, true) => on_a_vpn().map(|ip| format!("{ip}:{port}")),
        // An address of the newer kind, as it was set, has no brackets.
        _ if host.contains(':') && !host.starts_with('[') => Some(format!("[{host}]:{port}")),
        _ => Some(here.to_string()),
    }
}

/// The address in `https://erle.example`, for an invitation. That has no place for a path, nor for
/// saying that it is not encrypted.
pub fn named_at(url: &str) -> Option<String> {
    let address = url.trim().trim_start_matches("https://").trim_end_matches('/');
    let odd = |c: char| c.is_whitespace() || "/@?#\\".contains(c);
    (!address.is_empty() && !address.contains(odd)).then(|| address.to_string())
}

pub fn invitation(address: &str, key: &str) -> String {
    format!("erle://{address}/{key}")
}

/// The code for a camera: a line for each row, `#` where it is dark.
pub fn code(text: &str) -> Vec<String> {
    let Ok(code) = QrCode::encode_text(text, QrCodeEcc::Medium) else { return Vec::new() };
    (0..code.size()).map(|y| (0..code.size()).map(|x| if code.get_module(x, y) { '#' } else { ' ' }).collect()).collect()
}

fn within(inner: &Path, outer: &Path) -> bool {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    real(inner).starts_with(real(outer))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn people(dir: &tempfile::TempDir) -> People {
        People::new(dir.path().join("settings/people"), dir.path().join("kept"), None)
    }

    #[test]
    fn who_is_added_is_there_once_and_the_file_has_no_key() {
        let dir = tempfile::tempdir().unwrap();
        let all = people(&dir);
        assert_eq!(all.names(), Ok(vec![]));
        assert_eq!(all.add(" Kari  Nes ", "a-key-of-hers"), Ok(("Kari Nes".into(), dir.path().join("kept/Kari Nes"))));
        // Another device of hers, not another Kari.
        assert_eq!(all.add("kari nes", "another").unwrap().0, "Kari Nes");
        assert!(all.add("Bjørn", "his-key").is_ok());
        assert_eq!(all.names(), Ok(vec!["Kari Nes".into(), "Bjørn".into()]));
        let file = std::fs::read_to_string(dir.path().join("settings/people")).unwrap();
        assert!(!file.contains("a-key-of-hers") && !file.contains("his-key"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(dir.path().join("settings/people")).unwrap().permissions().mode() & 0o077, 0);
        }
    }

    #[test]
    fn a_name_cannot_be_a_way_out_of_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["", "  ", "..", ".", "../mario", "a/b", "a\\b", ".hidden", "a\nb c/", "C:", &"a".repeat(41)] {
            assert!(people(&dir).add(name, "k").is_err(), "{name:?}");
        }
        // Nor one written in the file by hand.
        std::fs::create_dir_all(dir.path().join("settings")).unwrap();
        std::fs::write(dir.path().join("settings/people"), format!("{} ../../out\n{} Kari\n", short("k"), short("l"))).unwrap();
        assert_eq!(people(&dir).names(), Ok(vec!["Kari".into()]));
    }

    #[test]
    fn an_invitation_leads_where_another_device_gets_in() {
        assert_eq!(reached("100.64.0.12:8439").as_deref(), Some("100.64.0.12:8439"));
        assert_eq!(reached("laptop:8439").as_deref(), Some("laptop:8439"));
        assert_eq!(reached("fd7a::1:8439").as_deref(), Some("[fd7a::1]:8439"));
        for alone in ["127.0.0.1:8439", "localhost:8439", "::1:8439"] {
            assert_eq!(reached(alone), None);
        }
        let said = invitation("100.64.0.12:8439", &key());
        let code = code(&said);
        assert!(code.len() >= 29 && code.iter().all(|row| row.len() == code.len()), "{}", code.len());
        // The corner a camera looks for.
        assert!(code[0].starts_with("####### ") && code[1].starts_with("#     # ") && code[2].starts_with("# ### # "));
    }

    #[test]
    fn who_is_removed_keeps_their_notes() {
        let dir = tempfile::tempdir().unwrap();
        let all = people(&dir);
        let (_, folder) = all.add("Kari", "k").unwrap();
        std::fs::write(folder.join("Plan.md"), "Hers.\n").unwrap();
        assert_eq!(all.remove("kari"), Ok(("Kari".into(), folder.clone())));
        assert!(all.remove("Kari").is_err());
        assert_eq!(all.add("Kari", "new").unwrap().1, folder);
        assert_eq!(std::fs::read_to_string(folder.join("Plan.md")).unwrap(), "Hers.\n");
    }
}
