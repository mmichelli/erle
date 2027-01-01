//! For tests only: the real service on a folder of its own, with the stand-ins the desk's tests
//! have around it (`tests/world`): a recogniser that hears one sentence in anything, an AI editor
//! that says one thing, a microphone that records nothing. `apps/blood/try/window-desk-test.sh`
//! runs the real window and the real desk against it.
//!
//! It says where its world is, on one line, and then does what it is told on its stdin, a line at
//! a time, as `spec/desk-lines.txt` calls them: `service away`, `service back`, `ears away`,
//! `ears back`, `editor away`, `editor back`. Each is answered `ok`. It ends when nobody tells it
//! anything any more, and its world goes with it.

#[path = "../tests/world/mod.rs"]
mod world;

use std::io::BufRead;

fn main() {
    let mut world = world::World::new();
    println!("{}", world.dir.path().display());
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        match line.trim() {
            "service away" => world.service(false),
            "service back" => world.service(true),
            "ears away" => world.ears(false),
            "ears back" => world.ears(true),
            "editor away" | "editor back" => {
                world.editor = line.trim() == "editor back";
                world.service(true);
            }
            other => {
                println!("no: {other}");
                continue;
            }
        }
        println!("ok");
    }
}
