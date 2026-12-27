//! When the program is replaced while it runs, by apt or by hand, the new one takes over. It is
//! the same process with the same settings, so whoever started it need not know.
//! On Linux alone: on Windows and a Mac the app starts it, and is replaced together with it.
use std::path::{Path, PathBuf};
use std::time::Duration;

const LOOK: Duration = Duration::from_secs(2);

type File = (u64, u64, u64, i64);

/// Where this program was started from, and the file that was there.
pub struct Started {
    at: PathBuf,
    was: File,
}

impl Started {
    pub fn now() -> Option<Self> {
        let at = std::env::current_exe().ok()?;
        let was = file(&at)?;
        Some(Self { at, was })
    }

    /// Until another program stands there, and has been left alone since the look before.
    async fn replaced(&self) {
        let mut last = None;
        loop {
            tokio::time::sleep(LOOK).await;
            let now = file(&self.at).filter(|now| *now != self.was);
            if now.is_some() && now == last {
                return;
            }
            last = now;
        }
    }

    /// Become the new one. It returns only if that did not work.
    #[cfg(target_os = "linux")]
    pub fn take_over(&self) -> std::io::Error {
        use std::os::unix::process::CommandExt;
        // Whatever is being written in the folder is written first.
        let _last = crate::ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        std::process::Command::new(&self.at).args(std::env::args_os().skip(1)).exec()
    }

    #[cfg(not(target_os = "linux"))]
    pub fn take_over(&self) -> std::io::Error {
        std::io::ErrorKind::Unsupported.into()
    }
}

/// Until it is replaced, and for ever if nobody looks for that.
pub async fn replaced(started: Option<std::sync::Arc<Started>>) {
    match started {
        Some(started) => started.replaced().await,
        None => std::future::pending().await,
    }
}

/// Which file it is, how long, and when it was written. None while there is none that can be run.
#[cfg(target_os = "linux")]
fn file(at: &Path) -> Option<File> {
    use std::os::unix::fs::MetadataExt;
    let file = at.metadata().ok().filter(|f| f.is_file() && f.mode() & 0o111 != 0)?;
    Some((file.dev(), file.ino(), file.len(), file.mtime()))
}

#[cfg(not(target_os = "linux"))]
fn file(_: &Path) -> Option<File> {
    None
}
