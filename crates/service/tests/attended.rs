//! The service started by the laptop app ends when the app does, and one that was not goes on.
use std::process::{Child, Command, Stdio};
use std::time::Duration;

fn ends(child: &mut Child, within: u64) -> bool {
    (0..within * 10).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        matches!(child.try_wait(), Ok(Some(_)))
    })
}

#[test]
fn it_ends_when_the_app_that_started_it_does() {
    // Nobody who is really here has anything to do with it.
    let home = tempfile::tempdir().unwrap();
    // Models that are there and do not work, so that none is fetched.
    for (name, files) in [("cleaner-1", &erle_tidy::FILES[..]), ("typing-2", &erle_tidy::typing::FILES[..])] {
        let model = home.path().join("erle").join(name);
        std::fs::create_dir_all(&model).unwrap();
        files.iter().for_each(|f| std::fs::write(model.join(f), "").unwrap());
    }
    let start = |attended: &str, port: &str| {
        Command::new(env!("CARGO_BIN_EXE_erle")).envs([("ERLE_KEY", "k"), ("ERLE_PORT", port), ("ERLE_ATTENDED", attended)]).env("XDG_CONFIG_HOME", home.path()).env("XDG_DATA_HOME", home.path()).env("XDG_CACHE_HOME", home.path()).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap()
    };
    let (mut kept, mut left) = (start("1", "18471"), start("0", "18472"));
    assert!(!ends(&mut kept, 1), "it goes on while the app is there");
    drop(kept.stdin.take());
    drop(left.stdin.take());
    assert!(ends(&mut kept, 5));
    assert!(!ends(&mut left, 1), "nobody was to be waited for");
    left.kill().unwrap();
    left.wait().unwrap();
}
