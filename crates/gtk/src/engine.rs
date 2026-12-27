//! The service beside the app. On Linux systemd keeps it, so that a phone finds it with no window
//! open. On Windows it came in the same folder as the app, which starts it, and it ends with the
//! app, however the app ends.
use crate::client;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

/// The one the app started, where the app starts it.
static ATTENDED: Mutex<Option<Child>> = Mutex::new(None);

/// The service's program: the one beside the app, or else the one that is installed.
pub fn program() -> Command {
    // On Windows `erle.exe` and `Erle.exe`, which is the app, are one name.
    let name = format!("{}{}", if cfg!(windows) { "erle-service" } else { "erle" }, std::env::consts::EXE_SUFFIX);
    let beside = std::env::current_exe().ok().and_then(|app| Some(app.parent()?.join(&name))).filter(|path| path.is_file());
    let mut command = Command::new(beside.unwrap_or_else(|| PathBuf::from(name)));
    quiet(&mut command);
    command
}

/// No black window for a program that has nothing to show.
#[cfg(windows)]
fn quiet(command: &mut Command) {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::os::windows::process::CommandExt::creation_flags(command, CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn quiet(_: &mut Command) {}

fn systemd(what: &[&str]) -> bool {
    Command::new("systemctl").arg("--user").args(what).arg("erle").status().is_ok_and(|s| s.success())
}

/// Start it with the settings in this file.
pub fn start(settings: &Path) -> bool {
    if !cfg!(windows) {
        return systemd(&["enable", "--now"]);
    }
    let mut attended = ATTENDED.lock().unwrap_or_else(|e| e.into_inner());
    if attended.as_mut().is_some_and(|child| matches!(child.try_wait(), Ok(None))) {
        return true;
    }
    let Ok(env) = std::fs::read_to_string(settings) else { return false };
    // It ends when its input does, and that ends with the app.
    let started = program().envs(client::settings(&env)).env("ERLE_ATTENDED", "1").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    *attended = started.ok();
    attended.is_some()
}

/// Start it again, with the settings as they are now.
pub fn restart(settings: &Path) -> bool {
    if !cfg!(windows) {
        return systemd(&["restart"]);
    }
    if let Some(mut child) = ATTENDED.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    start(settings)
}
