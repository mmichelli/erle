//! The keyboard and the clipboard on Windows and on a Mac, asked of the system itself.
use erle_core::pipe::Keys;
use erle_core::typing::Landed;
use crate::Log;
use enigo::{Direction, Enigo, Key, Keyboard, Settings};

pub struct NativeKeys {
    pub log: Log,
}

/// Whether what has focus may be the box that asks for the password. Only a plain answer that it
/// is not lets anything be typed.
#[cfg(target_os = "macos")]
fn locked() -> bool {
    let said = std::process::Command::new("/usr/sbin/ioreg").args(["-n", "Root", "-d1"]).output();
    !said.is_ok_and(|said| said.status.success() && !String::from_utf8_lossy(&said.stdout).contains("\"CGSSessionScreenIsLocked\"=Yes"))
}

/// Windows lets no program type into its lock screen: it is a desktop of its own.
#[cfg(windows)]
fn locked() -> bool {
    false
}

fn typed(text: &str) -> Result<(), String> {
    // A Mac asks, the first time, whether Erle may type at all.
    let mut keys = Enigo::new(&Settings::default()).map_err(|e| e.to_string())?;
    for (at, line) in text.lines().enumerate() {
        if at > 0 {
            keys.key(Key::Return, Direction::Click).map_err(|e| e.to_string())?;
        }
        keys.text(line).map_err(|e| e.to_string())?;
    }
    Ok(())
}

impl Keys for NativeKeys {
    fn put(&self, text: &str) -> Landed {
        if locked() {
            (self.log)("  type     the screen is locked, or may be: not typing".to_string());
        } else {
            match typed(text) {
                Ok(()) => return Landed::Typed(std::env::consts::OS.into()),
                Err(why) => (self.log)(format!("  type     {why}")),
            }
        }
        match arboard::Clipboard::new().and_then(|mut board| board.set_text(text)) {
            Ok(()) => Landed::Clipboard,
            Err(_) => {
                (self.log)("  type     nothing could type or copy".to_string());
                Landed::Nowhere
            }
        }
    }
}
