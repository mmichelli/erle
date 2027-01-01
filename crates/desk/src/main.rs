//! The helper the editor's window starts: one question a line, in JSON, and a line back. What it
//! answers is in `desk.rs`.

use erle_desk::desk::Desk;
use erle_desk::kept::Places;
use std::io::BufRead;

fn main() {
    // Started by a desk to mind its microphone, and not by a window: see `desk::mind`.
    let mut said = std::env::args().skip(1);
    if said.next().as_deref() == Some(erle_desk::desk::MIND) {
        erle_desk::desk::mind(&said.next().unwrap_or_default(), std::io::stdin());
        return;
    }
    let mut desk = Desk::start(Places::here(), Box::new(std::io::stdout()));
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        desk.line(&line);
    }
    desk.end();
}
