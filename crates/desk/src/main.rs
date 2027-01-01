//! The helper the editor's window starts: one question a line, in JSON, and a line back. What it
//! answers is in `desk.rs`.

use erle_desk::desk::Desk;
use erle_desk::kept::Places;
use std::io::BufRead;

fn main() {
    let mut desk = Desk::start(Places::here(), Box::new(std::io::stdout()));
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        desk.line(&line);
    }
    desk.end();
}
