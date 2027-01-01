//! Every line in `spec/desk-lines.txt`, asked of the desk with the real service behind it. The
//! file says how it is read.

mod world;

use serde_json::{json, Value};
use std::time::{Duration, Instant};
use world::{Between, Way, World};

fn file() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/desk-lines.txt")).unwrap()
}

/// The lines that are something: which line of the file, its first word, and the rest.
fn lines(text: &str) -> Vec<(usize, &str, &str)> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|(n, line)| {
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            (n + 1, word, rest.trim())
        })
        .collect()
}

/// Whether what came is what the file says: every key and no other, and "*" for anything.
fn same(wanted: &Value, came: &Value) -> bool {
    match (wanted, came) {
        (Value::String(any), _) if any == "*" => true,
        (Value::Object(wanted), Value::Object(came)) => wanted.len() == came.len() && wanted.iter().all(|(key, value)| came.get(key).is_some_and(|came| same(value, came))),
        (Value::Array(wanted), Value::Array(came)) => wanted.len() == came.len() && wanted.iter().zip(came).all(|(wanted, came)| same(wanted, came)),
        _ => wanted == came,
    }
}

/// A name and a JSON string after it: `Work/Plan "One.\n"`.
fn named(rest: &str) -> (&str, String) {
    let (name, text) = rest.split_once(" \"").expect("a name and a text");
    (name, serde_json::from_str(&format!("\"{text}")).expect("the text is a JSON string"))
}

#[test]
fn every_line_in_the_file_is_answered_as_the_file_says() {
    let text = file();
    let (mut world, mut desk, mut came, mut wrong, mut cases, mut asked) = (None, None, None, Vec::new(), 0, 0);
    // The question that opened the microphone: the loudness comes with its id.
    let mut open = Value::Null;
    for (n, word, rest) in lines(&text) {
        if word == "case" {
            // The desk goes before the world it is in.
            drop(desk.take());
            let new = World::new();
            desk = Some(new.desk());
            world = Some(new);
            cases += 1;
            continue;
        }
        let (here, at) = (world.as_mut().expect("a case comes first"), desk.as_mut().expect("a case comes first"));
        match word {
            "note" => {
                let (name, text) = named(rest);
                here.write(name, &text);
            }
            "gone" => here.delete(rest),
            "world" => match rest {
                "service away" => here.service(false),
                "service back" => here.service(true),
                "ears away" => here.ears(false),
                "ears back" => here.ears(true),
                "editor away" => {
                    here.editor = false;
                    here.service(true);
                }
                "speaks" => {
                    if !at.sound(&open) {
                        wrong.push(format!("line {n}: nobody was heard to speak"));
                    }
                }
                "desk again" => {
                    at.kill();
                    desk = Some(here.desk());
                }
                other => panic!("line {n}: the world cannot do `{other}`"),
            },
            "ask" => {
                asked += 1;
                let line: Value = serde_json::from_str(rest).unwrap_or_else(|why| panic!("line {n}: {why}"));
                let starts = line["hear"] == "start";
                came = Some(at.ask(line));
                if starts && came.as_ref().is_some_and(|came| came.get("level").is_some()) {
                    open = at.last.clone();
                }
            }
            "answer" => {
                let wanted: Value = serde_json::from_str(rest).unwrap_or_else(|why| panic!("line {n}: {why}"));
                let came = came.take().unwrap_or_else(|| panic!("line {n}: an answer with nothing asked"));
                if !same(&wanted, &came) {
                    wrong.push(format!("line {n}: wanted {wanted}\n          came   {came}"));
                }
            }
            "reads" => {
                let (name, text) = named(rest);
                if let Err(stands) = here.reads(name, &text) {
                    wrong.push(format!("line {n}: {name} was to read {text:?}\n          reads  {stands:?}"));
                }
            }
            other => panic!("line {n}: `{other}` is no word of this file"),
        }
    }
    assert!(wrong.is_empty(), "{} of {asked} are not as the file says:\n{}", wrong.len(), wrong.join("\n"));
    assert!(cases >= 25 && asked >= 119, "the file is read: {cases} cases, {asked} questions");
}

/// The checking is `erle-phone`'s own, not one like it.
#[test]
fn the_checking_lines_are_answered_as_erle_phone_answers_them() {
    let text = file();
    let world = World::new();
    let (mut desk, mut phone, mut tried) = (world.desk(), erle_phone::Phone::default(), 0);
    let checking = ["check", "names", "typing", "turn", "others", "learnt", "said"];
    let mut more = vec![
        json!({"check": "happy birtday ingred, the list goes out thursday and its a big list"}),
        json!({"said": "Um, I met ingred, uh, on Friday.", "english": true}),
        json!({"typing": "/nowhere"}),
        json!({"check": "The cup was broken. I have went their."}),
    ];
    let mut all: Vec<Value> = lines(&text).into_iter().filter(|(_, word, _)| *word == "ask").filter_map(|(_, _, rest)| serde_json::from_str(rest).ok()).collect();
    all.append(&mut more);
    for asked in all {
        let asked: Value = asked;
        if asked.get("id").is_some() || !checking.iter().any(|key| asked.get(key).is_some()) {
            continue;
        }
        assert_eq!(desk.ask(asked.clone()), phone.answer(&asked.to_string()), "{asked}");
        tried += 1;
    }
    assert!(tried >= 10, "{tried}");
    // And what is no JSON at all is answered as it is there: with nothing.
    desk.line("not json");
    desk.line(r#"{"id": 1, "check": "All is well."}"#);
    assert_eq!(desk.answer(&json!(1), Duration::from_secs(20)), Some(json!({"id": 1, "found": [], "passives": []})));
}

/// The table in `docs/blood.md` and the file say the same lines: none is in one and not the other.
#[test]
fn every_line_of_the_table_has_an_example_and_every_example_is_in_the_table() {
    let plan = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/blood.md")).unwrap();
    let seam = plan.split("## The seam").nth(1).and_then(|rest| rest.split("\n## ").next()).expect("the plan has the seam in it");
    let mut table: Vec<String> = Vec::new();
    for row in seam.lines().filter(|line| line.starts_with("| `{")) {
        let asked = row.split('|').nth(1).unwrap_or_default();
        // What a line is, is its first key: `{"check": text}`.
        table.extend(asked.split("`{\"").skip(1).filter_map(|from| from.split('"').next()).map(String::from));
    }
    let text = file();
    let mut examples: Vec<String> = lines(&text)
        .into_iter()
        .filter(|(_, word, _)| *word == "ask")
        .filter_map(|(_, _, rest)| serde_json::from_str::<Value>(rest).ok())
        .filter_map(|asked| asked.as_object()?.keys().find(|key| *key != "id").cloned())
        .collect();
    examples.sort();
    examples.dedup();
    assert!(table.len() >= 14, "{table:?}");
    for line in &table {
        assert!(examples.contains(line), "`{line}` is in the table and has no example");
    }
    // Two are tried that the table does not have: how the writer spells, which the checking
    // needs, and a line that is no question.
    for line in examples.iter().filter(|line| !["names", "nothing"].contains(&line.as_str())) {
        assert!(table.contains(line), "`{line}` has an example and is not in the table");
    }
}

#[test]
fn a_slow_answer_from_the_service_does_not_hold_up_a_check() {
    let world = World::new();
    world.write("Plan", "One.\n");
    let slow = Between::new(world.port, "/", Way::Stall);
    world.points_at(slow.port);
    let mut desk = world.desk();
    // The dictionary is open: from here on nothing of its own keeps the desk.
    desk.ask(json!({"check": "All is well."}));
    let read = desk.send(json!({"read": "Plan"}));
    let asks = desk.send(json!({"ask": "The list goes out thursday.", "marks": [{"start": 18, "end": 26}], "note": "which day"}));
    assert!(slow.saw(2), "both are with the service, and it does not answer");
    let began = Instant::now();
    assert_eq!(desk.ask(json!({"check": "All is well."})), json!({"found": [], "passives": []}));
    assert_eq!(desk.ask(json!({"kept": "text-size"})), json!({"value": null}));
    // What is typed is written down and answered for, though nothing of it can be sent yet.
    assert_eq!(desk.ask(json!({"write": "Plan", "was": "One.\n", "now": "One.\n\nTwo.\n", "once": "typed-slow-1"}))["text"], "One.\n\nTwo.\n");
    assert!(began.elapsed() < Duration::from_secs(2), "{:?}", began.elapsed());
    assert_eq!(desk.answer(&read, Duration::from_millis(200)), None, "the read is still waited for");
    assert_eq!(desk.answer(&asks, Duration::from_millis(200)), None);
    desk.kill();

    // The editor is slow for minutes. The notes are not: what was typed lands while it is asked.
    let editor = Between::new(world.port, "/ask", Way::Stall);
    world.points_at(editor.port);
    let mut desk = world.desk();
    desk.send(json!({"ask": "The list goes out thursday.", "marks": [{"start": 18, "end": 26}], "note": "which day"}));
    assert!(editor.saw(1));
    assert_eq!(world.reads("Plan", "One.\n\nTwo.\n"), Ok(()));
    assert_eq!(desk.ask(json!({"read": "Plan"}))["text"], "One.\n\nTwo.\n");
}

#[test]
fn it_ends_when_the_window_does() {
    let world = World::new();
    let mut desk = world.desk();
    assert_eq!(desk.ask(json!({"check": "All is well."})), json!({"found": [], "passives": []}));
    assert!(desk.close(Duration::from_secs(5)));
}
