//! What is said to `erle` at a prompt, by a person or by an assistant.

use std::path::Path;
use std::process::{Command, Output};

fn erle(home: &Path, said: &[&str]) -> Output {
    let mut run = Command::new(env!("CARGO_BIN_EXE_erle"));
    run.args(said).env_clear().env("HOME", home).env("XDG_CONFIG_HOME", home.join("config")).env("XDG_DATA_HOME", home.join("data"));
    for needed in ["PATH", "SystemRoot"] {
        run.envs(std::env::var_os(needed).map(|v| (needed, v)));
    }
    run.output().unwrap()
}

fn words(of: &[u8]) -> String {
    String::from_utf8_lossy(of).into_owned()
}

#[test]
fn somebody_is_added_with_a_link_and_removed_with_all_their_devices() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    std::fs::create_dir_all(home.join("config/erle")).unwrap();
    let settings = |text: &str| std::fs::write(home.join("config/erle/env"), text).unwrap();

    // Nobody is given a key that leads nowhere.
    settings("ERLE_KEY=the-owners\n");
    let said = erle(home, &["add", "Kari"]);
    assert!(!said.status.success() && words(&said.stderr).contains("Other devices can't reach Erle yet"), "{}", words(&said.stderr));
    assert_eq!(words(&erle(home, &["people"]).stdout), "");

    settings("ERLE_KEY=the-owners\nERLE_BIND=\"100.64.0.12\"\nERLE_PORT=8500\n");
    let mut links = Vec::new();
    for _ in 0..2 {
        let said = words(&erle(home, &["add", "Kari", "Nes"]).stdout);
        let link = said.lines().next().unwrap().to_string();
        assert!(link.starts_with("erle://100.64.0.12:8500/") && link.len() == 56 && !links.contains(&link), "{said}");
        assert!(!said.contains('\x1b') && said.contains("Kari Nes"), "{said}");
        links.push(link);
    }
    // One's own devices have one's own key.
    assert_eq!(words(&erle(home, &["add"]).stdout).lines().next(), Some("erle://100.64.0.12:8500/the-owners"));
    // Behind a name of its own, that is where a device goes, wherever the service listens.
    for (url, address) in [("https://erle.example/", "erle.example"), ("erle.example:8443", "erle.example:8443")] {
        settings(&format!("ERLE_KEY=the-owners\nERLE_URL={url}\n"));
        assert_eq!(words(&erle(home, &["add"]).stdout).lines().next(), Some(format!("erle://{address}/the-owners").as_str()));
    }
    for odd in ["http://erle.example", "erle.example/there", "me@erle.example", "https://"] {
        settings(&format!("ERLE_KEY=the-owners\nERLE_URL={odd}\n"));
        let said = erle(home, &["add"]);
        assert!(!said.status.success() && words(&said.stderr).contains("ERLE_URL"), "{odd}");
    }
    settings("ERLE_KEY=the-owners\nERLE_BIND=100.64.0.12\n");
    let picture = words(&erle(home, &["add", "Ola", "--svg"]).stdout);
    assert!(picture.starts_with("<svg ") && !picture.contains("erle://"));
    assert_eq!(words(&erle(home, &["people"]).stdout), "Kari Nes\nOla\n");

    let kept = std::fs::read_to_string(home.join("config/erle/people")).unwrap();
    assert!(kept.lines().count() == 3 && links.iter().all(|l| !kept.contains(l.rsplit('/').next().unwrap())));
    assert!(erle(home, &["remove", "kari", "nes"]).status.success());
    assert!(!erle(home, &["remove", "Kari Nes"]).status.success());
    assert_eq!(words(&erle(home, &["people"]).stdout), "Ola\n");
    assert!(home.join("data/erle/people/Kari Nes").is_dir());
}

#[test]
fn what_it_does_not_know_starts_nothing() {
    let home = tempfile::tempdir().unwrap();
    for odd in [&["ad", "Kari"][..], &["add", "Kari", "--png"], &["add", "../x"], &["remove"]] {
        let said = erle(home.path(), odd);
        assert!(!said.status.success() && !said.stderr.is_empty(), "{odd:?}");
    }
    assert!(words(&erle(home.path(), &["help"]).stdout).contains("erle add Kari"));
    assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 0);
}
