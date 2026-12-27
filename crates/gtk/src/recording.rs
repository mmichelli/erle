//! The microphone, open. On Linux a program of the desktop's records into a file. On Windows
//! there is none to count on, so the app listens itself. Either way it is a WAV as the
//! recogniser wants it, and the file is gone when it is dropped.

use std::path::Path;

#[cfg(not(windows))]
pub struct Recording(std::process::Child);

#[cfg(not(windows))]
impl Recording {
    /// Open the microphone, into `wav`.
    pub fn start(wav: &Path) -> Result<Recording, String> {
        let (program, args) = crate::client::recorder(crate::client::have, wav).ok_or("No recorder was found: install pipewire, alsa-utils or ffmpeg")?;
        std::process::Command::new(program).args(args).stdin(std::process::Stdio::null()).spawn().map(Recording).map_err(|_| "The microphone could not be opened".into())
    }

    /// It ended by itself: the microphone could not be opened, or was unplugged.
    pub fn over(&mut self) -> bool {
        self.0.try_wait().is_ok_and(|ended| ended.is_some())
    }

    /// Close it. Asked to stop, so that it finishes the file. Killed only if it will not.
    pub fn stop(&mut self) {
        if self.over() {
            return;
        }
        let asked = std::process::Command::new("kill").args(["-INT", &self.0.id().to_string()]).status().is_ok_and(|s| s.success());
        if !asked {
            let _ = self.0.kill();
        }
    }

    /// Wait until the file is whole. Not on the thread that draws.
    pub fn finish(mut self, wav: &Path) -> Result<(), String> {
        let ended = self.0.wait().is_ok();
        // Longer than the head of the file, or there is no sound in it.
        let heard = std::fs::metadata(wav).is_ok_and(|file| file.len() > 44);
        (ended && heard).then_some(()).ok_or_else(|| "The microphone could not be opened".into())
    }
}

#[cfg(windows)]
mod own {
    use super::Path;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use erle_core::wav;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc, Mutex};

    const SHUT: &str = "The microphone could not be opened";
    /// Nobody speaks for longer than this in one go. A microphone left open does not fill the
    /// memory.
    const MINUTES: usize = 30;

    /// The stream has a thread to itself: it may not be moved from the one that opened it.
    pub struct Recording {
        close: Option<mpsc::Sender<()>>,
        open: Option<std::thread::JoinHandle<()>>,
        heard: Arc<Mutex<Vec<f32>>>,
        gone: Arc<AtomicBool>,
        voices: usize,
        rate: u32,
    }

    impl Recording {
        /// Open the microphone. What it hears is kept in memory until `finish`.
        pub fn start(_: &Path) -> Result<Recording, String> {
            let heard = Arc::new(Mutex::new(Vec::new()));
            let (close, closed) = mpsc::channel::<()>();
            let (tell, told) = mpsc::channel();
            let gone = Arc::new(AtomicBool::new(false));
            let (into, lost) = (heard.clone(), gone.clone());
            let open = std::thread::spawn(move || match listen(into, lost) {
                Ok((stream, voices, rate)) => {
                    let _ = tell.send(Ok((voices, rate)));
                    // Until it is told to close, or whoever would tell it is gone.
                    let _ = closed.recv();
                    drop(stream);
                }
                Err(why) => {
                    let _ = tell.send(Err(why));
                }
            });
            let (voices, rate) = told.recv().map_err(|_| SHUT.to_string())??;
            Ok(Recording { close: Some(close), open: Some(open), heard, gone, voices, rate })
        }

        /// It ended by itself: the microphone was unplugged.
        pub fn over(&mut self) -> bool {
            self.gone.load(Ordering::Relaxed)
        }

        pub fn stop(&mut self) {
            self.close.take();
        }

        /// Write what was heard.
        pub fn finish(mut self, to: &Path) -> Result<(), String> {
            self.stop();
            if let Some(open) = self.open.take() {
                let _ = open.join();
            }
            let heard = self.heard.lock().unwrap_or_else(|e| e.into_inner());
            if heard.is_empty() {
                return Err(SHUT.into());
            }
            std::fs::write(to, wav::file(&wav::heard(&heard, self.voices, self.rate))).map_err(|_| "Nothing could be recorded".into())
        }
    }

    fn listen(into: Arc<Mutex<Vec<f32>>>, lost: Arc<AtomicBool>) -> Result<(cpal::Stream, usize, u32), String> {
        let device = cpal::default_host().default_input_device().ok_or("No microphone was found")?;
        let how = device.default_input_config().map_err(|_| SHUT)?;
        let (voices, rate) = (usize::from(how.channels()), how.sample_rate());
        let most = voices * rate as usize * 60 * MINUTES;
        let format = how.sample_format();
        let stream = device
            .build_input_stream_raw(
                how.into(),
                format,
                move |data, _| {
                    let mut heard = into.lock().unwrap_or_else(|e| e.into_inner());
                    if heard.len() < most {
                        match format {
                            cpal::SampleFormat::F32 => heard.extend_from_slice(data.as_slice().unwrap_or(&[])),
                            cpal::SampleFormat::I16 => heard.extend(data.as_slice::<i16>().unwrap_or(&[]).iter().map(|s| f32::from(*s) / 32768.0)),
                            cpal::SampleFormat::I32 => heard.extend(data.as_slice::<i32>().unwrap_or(&[]).iter().map(|s| *s as f32 / 2_147_483_648.0)),
                            _ => {}
                        }
                    }
                },
                move |why| {
                    if matches!(why.kind(), cpal::ErrorKind::DeviceNotAvailable | cpal::ErrorKind::HostUnavailable | cpal::ErrorKind::StreamInvalidated) {
                        lost.store(true, Ordering::Relaxed);
                    }
                },
                None,
            )
            .map_err(|_| SHUT)?;
        if !matches!(format, cpal::SampleFormat::F32 | cpal::SampleFormat::I16 | cpal::SampleFormat::I32) {
            return Err(SHUT.into());
        }
        stream.play().map_err(|_| SHUT)?;
        Ok((stream, voices, rate))
    }
}
#[cfg(windows)]
pub use own::Recording;
