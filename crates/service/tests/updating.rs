//! A new Erle is offered, and the service becomes it by itself: the program itself, in a home of
//! its own, with releases that come from here.
#![cfg(all(target_os = "linux", target_arch = "x86_64", debug_assertions))]
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const HERE: &str = env!("CARGO_PKG_VERSION");

fn until(what: &str, limit: u64, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(limit), "waited too long: {what}");
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Not left running when the test fails.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Answer everything that is asked at an address of its own.
fn serve(answer: impl Fn(&str) -> Option<Vec<u8>> + Send + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut to in listener.incoming().flatten() {
            let mut from = BufReader::new(to.try_clone().unwrap());
            let head: Vec<String> = from.by_ref().lines().map_while(Result::ok).take_while(|line| !line.is_empty()).collect();
            let long = head.iter().find_map(|line| line.to_lowercase().strip_prefix("content-length: ")?.parse().ok()).unwrap_or(0);
            let _ = std::io::copy(&mut from.take(long), &mut std::io::sink());
            let path = head.first().and_then(|line| line.split(' ').nth(1)).unwrap_or_default();
            let (code, body) = answer(path).map_or((404, Vec::new()), |body| (200, body));
            let _ = write!(to, "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = to.write_all(&body);
        }
    });
    at
}

fn ask(port: u16, path: &str, body: &[u8]) -> String {
    let mut to = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(to, "POST {path} HTTP/1.1\r\nHost: x\r\nX-Erle-Key: a-key-for-the-test\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", body.len()).unwrap();
    to.write_all(body).unwrap();
    let mut answer = String::new();
    to.read_to_string(&mut answer).unwrap();
    answer
}

/// This program, as if it had been built as another version.
fn of_version(program: &[u8], version: &str) -> Vec<u8> {
    let (was, now) = (format!("erle {HERE}"), format!("erle {version}"));
    assert_eq!(was.len(), now.len());
    let mut new = program.to_vec();
    let at: Vec<usize> = new.windows(was.len()).enumerate().filter(|(_, w)| *w == was.as_bytes()).map(|(at, _)| at).collect();
    assert!(!at.is_empty(), "the version is not in the program");
    at.into_iter().for_each(|at| new[at..at + now.len()].copy_from_slice(now.as_bytes()));
    new
}

fn package(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut inside = tar::Builder::new(Vec::new());
    for (path, body) in files {
        let mut head = tar::Header::new_gnu();
        head.set_size(body.len() as u64);
        head.set_mode(0o755);
        inside.append_data(&mut head, path, *body).unwrap();
    }
    let inside = ruzstd::encoding::compress_to_vec(&inside.into_inner().unwrap()[..], ruzstd::encoding::CompressionLevel::Uncompressed);
    let mut deb = b"!<arch>\n".to_vec();
    for (name, body) in [("debian-binary", &b"2.0\n"[..]), ("data.tar.zst", &inside)] {
        deb.extend(format!("{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n", 0, 0, 0, 100_644, body.len()).bytes());
        deb.extend(body);
        deb.extend(vec![b'\n'; body.len() % 2]);
    }
    deb
}

fn runnable(at: &Path, body: &[u8]) {
    std::fs::write(at, body).unwrap();
    std::fs::set_permissions(at, PermissionsExt::from_mode(0o755)).unwrap();
}

/// Everything under a folder.
fn under(folder: &Path) -> Vec<String> {
    let mut all = Vec::new();
    for one in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        all.push(one.path().display().to_string());
        all.extend(under(&one.path()));
    }
    all
}

#[test]
fn it_tries_itself_and_touches_nothing() {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(home.path().join("tmp")).unwrap();
    let try_it = |version: &str| {
        let mut run = Command::new(env!("CARGO_BIN_EXE_erle"));
        for name in ["HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"] {
            run.env(name, home.path());
        }
        // The settings of the one that asks are not its own.
        run.args(["try", version]).env("TMPDIR", home.path().join("tmp")).env("ERLE_PORT", "1").env("ERLE_FOLDER", "/nowhere").env("ERLE_EDITOR", "1").status().unwrap().success()
    };
    assert!(try_it(HERE));
    assert!(!try_it("9.9.9"), "it is not the version that was promised");
    assert_eq!(under(home.path()), [home.path().join("tmp").display().to_string()]);
}

#[test]
fn a_new_erle_takes_over_by_itself_and_hears_what_waited() {
    // The programs are large, and /tmp may not be.
    let home = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let at = |path: &str| home.path().join(path);
    for folder in [".local/bin", "notes", "tmp"] {
        std::fs::create_dir_all(at(folder)).unwrap();
    }
    std::fs::write(at("notes/Plan.md"), "First.\n").unwrap();
    // Models that are there and do not work, so that none is fetched.
    for (name, files) in [("cleaner-1", &erle_tidy::FILES[..]), ("typing-2", &erle_tidy::typing::FILES[..])] {
        let model = at(".cache/erle").join(name);
        std::fs::create_dir_all(&model).unwrap();
        files.iter().for_each(|f| std::fs::write(model.join(f), "").unwrap());
    }
    // Without what a debugger wants, which is most of it. Whoever builds this has `strip`.
    let (erle, app) = (at(".local/bin/erle"), at(".local/bin/erle-app"));
    assert!(Command::new("strip").arg("-o").arg(&erle).arg(env!("CARGO_BIN_EXE_erle")).status().unwrap().success());
    runnable(&app, b"#!/bin/sh\necho old\n");

    // The release: the next version, signed with a key that this Erle is told to trust.
    let old = std::fs::read(&erle).unwrap();
    let version = format!("9{}", &HERE[1..]);
    let new = of_version(&old, &version);
    let deb = package(&[("./usr/bin/erle", &new), ("./usr/bin/erle-app", b"#!/bin/sh\necho new\n")]);
    let random = SystemRandom::new();
    let key = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &random).unwrap();
    let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, key.as_ref(), &random).unwrap();
    let sum: String = Sha256::digest(&deb).iter().map(|b| format!("{b:02x}")).collect();
    let list = serde_json::json!({"version": version, "files": {"erle.deb": {"size": deb.len(), "sha256": sum}}}).to_string().into_bytes();
    let sig = key.sign(&random, &list).unwrap().as_ref().to_vec();
    let asked = Arc::new(AtomicUsize::new(0));
    let counts = asked.clone();
    let releases = serve(move |path| {
        counts.fetch_add(1, Ordering::SeqCst);
        match path {
            "/latest.json" => Some(list.clone()),
            "/latest.sig" => Some(sig.clone()),
            "/erle.deb" => Some(deb.clone()),
            _ => None,
        }
    });
    let hears = Arc::new(AtomicBool::new(false));
    let can = hears.clone();
    let ears = serve(move |_| can.load(Ordering::SeqCst).then(|| b"{\"text\": \"Said before the update.\"}".to_vec()));

    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let start = |updates: &str| {
        let running = Running(Command::new(&erle)
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap())
            .env("HOME", home.path())
            .env("TMPDIR", at("tmp"))
            .env("ERLE_KEY", "a-key-for-the-test")
            .env("ERLE_PORT", port.to_string())
            .env("ERLE_FOLDER", at("notes"))
            .env("ERLE_ASR", &ears)
            .env("ERLE_OLLAMA", "http://127.0.0.1:9/")
            .env("ERLE_UPDATES", updates)
            .env("ERLE_UPDATES_FROM", format!("{releases}/"))
            .env("ERLE_UPDATES_KEY", BASE64.encode(key.public_key().as_ref()))
            .stdin(Stdio::null())
            .spawn()
            .unwrap());
        until("it listens", 60, || TcpStream::connect(("127.0.0.1", port)).is_ok());
        running
    };
    let held = || under(&at(".local/share/erle/held")).into_iter().filter(|f| f.contains("/00000001-")).count();

    // Updates are off: a recording is held, for nothing can hear it, and nobody is asked for a new one.
    let first = start("off");
    let answer = ask(port, "/doc/say?name=Plan&later=1&once=said-before", &erle_core::wav::file(&vec![7; 4000]));
    assert!(answer.contains("later"), "{answer}");
    std::thread::sleep(Duration::from_secs(3));
    drop(first);
    assert_eq!((held(), asked.load(Ordering::SeqCst)), (1, 0));

    let service = start("");
    let same = service.0.id();
    until("both are changed", 120, || std::fs::read(&erle).unwrap() == new);
    assert_eq!(std::fs::read_to_string(&app).unwrap(), "#!/bin/sh\necho new\n");
    // It is the new one, which knows that there is nothing newer, and throws away what brought it.
    until("the new one runs", 60, || {
        let runs = std::fs::read_link(format!("/proc/{same}/exe")).unwrap_or_default();
        runs == erle.canonicalize().unwrap() && !under(&at(".local/share/erle/update")).iter().any(|f| f.ends_with(".deb"))
    });
    until("it listens", 60, || TcpStream::connect(("127.0.0.1", port)).is_ok());
    assert!(ask(port, "/check", b"I definately want to come").contains("definitely"));
    assert!(ask(port, "/update", b"{}").contains("{\"stuck\":false}"));
    let names = |folder: &str| {
        let mut names: Vec<_> = std::fs::read_dir(at(folder)).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    };
    assert_eq!(names(".local/bin"), ["erle", "erle-app"]);

    // What was held is still there, and it is the new one that has it heard.
    assert_eq!(held(), 1);
    assert!(!std::fs::read_to_string(at("notes/Plan.md")).unwrap().contains("Said before"));
    hears.store(true, Ordering::SeqCst);
    until("what waited is heard", 120, || std::fs::read_to_string(at("notes/Plan.md")).unwrap().contains("Said before the update."));
    until("and is not held any more", 20, || held() == 0);
    assert_eq!(asked.load(Ordering::SeqCst), 3, "the list, its signature and the package, once each: a day has not passed");
}
