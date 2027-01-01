//! What `spec/Window.tla` promises of the desk, by the names it has there, and B6 of
//! `docs/blood.md`. Tried on the program itself, which is killed, with the real service behind it.
//!
//! Each promise is a function that says what went wrong, if anything did. It is tried twice: as
//! things are, where it has to hold, and with the desk or the world broken on purpose, where it
//! has to notice. A promise that cannot be broken by its own test is not tested.

mod world;

use serde_json::{json, Value};
use std::time::{Duration, Instant};
use world::{Between, Desk, Way, World, HEARD};

const PLAN: &str = "One.\n\nTwo.\n\nThree.\n";

fn write(desk: &mut Desk, was: &str, now: &str, once: &str) -> Value {
    desk.ask(json!({"write": "Plan", "was": was, "now": now, "once": once}))
}

/// The desk, as if it had never written anything down.
fn forget(world: &World) {
    let _ = std::fs::remove_dir_all(world.at("home/data/erle/desk"));
}

fn times(text: &str, words: &str) -> usize {
    text.matches(words).count()
}

/// When the desk is killed.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Moment {
    /// While the service is away.
    Away,
    /// While what it sent is on its way, and never arrives.
    OnItsWay,
    /// When the service has done it, and the answer is lost.
    Unanswered,
    /// The moment it has answered the window.
    AtOnce,
    /// Not killed: the window closes, and the desk ends by itself.
    Closed,
}

// ── WrittenIsKept ────────────────────────────────────────────────────────

/// What the desk was handed is in the note in the end, once, whenever the desk is killed.
/// `forgets` breaks it: what the desk had on its disk is gone with it.
fn written_is_kept(moment: Moment, forgets: bool) -> Result<(), String> {
    let mut world = World::new();
    world.write("Plan", "One.\n");
    let between = match moment {
        Moment::OnItsWay => Some(Between::new(world.port, "/doc/write", Way::Stall)),
        Moment::Unanswered => Some(Between::new(world.port, "/doc/write", Way::Swallow)),
        _ => None,
    };
    if let Some(between) = &between {
        world.points_at(between.port);
    }
    if moment == Moment::Away {
        world.service(false);
    }
    let mut desk = world.desk();
    let now = "One.\n\nTyped at the desk.\n";
    let answer = write(&mut desk, "One.\n", now, "typed-kept-1");
    if answer["text"] != now {
        return Err(format!("{moment:?}: it was handed {now:?} and answered {answer}"));
    }
    if between.as_ref().is_some_and(|between| !between.saw(1)) {
        return Err(format!("{moment:?}: nothing was sent"));
    }
    if moment == Moment::Closed {
        if !desk.close(Duration::from_secs(8)) {
            return Err("it did not end when the window closed".into());
        }
    } else {
        desk.kill();
    }
    if forgets {
        forget(&world);
    }
    world.service(true);
    world.points_at(world.port);
    let _desk = (moment != Moment::Closed).then(|| world.desk());
    world.reads("Plan", now).map_err(|stands| format!("{moment:?}: what was typed is not kept. The note reads {stands:?}"))?;
    if !world.settles() {
        return Err(format!("{moment:?}: it is in the note and the desk still keeps {:?}", world.kept()));
    }
    Ok(())
}

#[test]
fn written_is_kept_whenever_the_desk_is_killed() {
    for moment in [Moment::Away, Moment::OnItsWay, Moment::Unanswered, Moment::AtOnce, Moment::Closed] {
        assert_eq!(written_is_kept(moment, false), Ok(()));
    }
}

#[test]
fn a_desk_that_answers_before_it_has_written_it_down_is_noticed() {
    for moment in [Moment::Away, Moment::OnItsWay] {
        let noticed = written_is_kept(moment, true);
        assert!(noticed.as_ref().is_err_and(|why| why.contains("is not kept")), "{noticed:?}");
    }
}

// ── NobodyOverwritten ────────────────────────────────────────────────────

/// What was written elsewhere while the note was open at the desk is in it afterwards, with what
/// the desk was handed. `whole` breaks it: a desk that puts the note as it has it over the other.
fn nobody_overwritten(whole: bool) -> Result<(), String> {
    let mut world = World::new();
    world.write("Plan", PLAN);
    let mut desk = world.desk();
    let mut n = 0;
    let mut hand = |world: &World, desk: &mut Desk, was: &str, now: &str| {
        n += 1;
        if whole {
            world.write("Plan", now);
            json!({"text": now})
        } else {
            write(desk, was, now, &format!("typed-over-{n}"))
        }
    };
    let holds = |world: &World, all: &[&str]| -> Result<(), String> {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let note = world.note("Plan");
            let missing: Vec<&&str> = all.iter().filter(|words| times(&note, words) != 1).collect();
            if missing.is_empty() && world.kept().is_empty() {
                return Ok(());
            }
            if Instant::now() > until {
                return Err(format!("somebody was overwritten: {missing:?} is not in the note once. It reads {note:?}"));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let seen = desk.ask(json!({"read": "Plan"}))["text"].as_str().unwrap_or_default().to_string();

    // The phone writes at the end while the desk has the note open, and the desk at the start.
    world.write("Plan", &format!("{PLAN}\nFour, on the phone.\n"));
    let mine = seen.replace("One.", "One, at the desk.");
    hand(&world, &mut desk, &seen, &mine);
    holds(&world, &["One, at the desk.", "Four, on the phone."])?;

    // Both change the same words: both stand.
    let seen = world.note("Plan");
    world.write("Plan", &seen.replace("Two.", "Two, says the phone."));
    hand(&world, &mut desk, &seen, &seen.replace("Two.", "Two, says the desk."));
    holds(&world, &["Two, says the phone.", "Two, says the desk.", "One, at the desk.", "Four, on the phone."])?;

    // The same while the service is away, and the note changes before it is back.
    let seen = world.note("Plan");
    world.service(false);
    hand(&world, &mut desk, &seen, &format!("{seen}\nFive, at the desk.\n"));
    world.write("Plan", &seen.replace("Three.", "Three, says the phone."));
    world.service(true);
    holds(&world, &["Five, at the desk.", "Three, says the phone.", "Two, says the phone.", "Two, says the desk."])?;

    // What the window has not seen yet, and the desk has: what was said. The window hands what it
    // typed in the text as it last saw it.
    let seen = world.note("Plan");
    desk.speak("Plan", "One, at the desk.");
    desk.ask(json!({"hear": "stop"}));
    let answer = hand(&world, &mut desk, &seen, &format!("{seen}\nSix, at the desk.\n"));
    let told = answer["text"].as_str().unwrap_or_default();
    if !whole && (times(told, HEARD) != 1 || times(told, "Six, at the desk.") != 1) {
        return Err(format!("somebody was overwritten in what the desk answers: {told:?}"));
    }
    holds(&world, &[HEARD, "Six, at the desk.", "Five, at the desk.", "Three, says the phone."])
}

#[test]
fn nobody_overwritten_when_the_note_changed_elsewhere_while_it_was_open() {
    assert_eq!(nobody_overwritten(false), Ok(()));
}

#[test]
fn a_desk_that_sends_the_note_whole_over_another_is_noticed() {
    let noticed = nobody_overwritten(true);
    assert!(noticed.as_ref().is_err_and(|why| why.contains("somebody was overwritten")), "{noticed:?}");
}

// ── CutStaysCut ──────────────────────────────────────────────────────────

/// A word that was cut elsewhere does not come back because the desk sent twice. `forgetful`
/// breaks it: what the desk sends again is not known to have been sent before.
fn cut_stays_cut(forgetful: bool) -> Result<(), String> {
    let world = World::new();
    world.write("Plan", "One.\n");
    let between = Between::new(world.port, "/doc/write", Way::Swallow);
    world.points_at(between.port);
    let mut desk = world.desk();
    write(&mut desk, "One.\n", "One.\n\nTwo.\n", "typed-cut-1");
    // The service has done it, and the desk never learns.
    world.reads("Plan", "One.\n\nTwo.\n").map_err(|stands| format!("it never arrived: {stands:?}"))?;
    if !between.saw(1) {
        return Err("it was not sent".into());
    }
    // Somebody cuts it on the phone. Then the desk, started again, sends what it still has.
    world.write("Plan", "One.\n");
    desk.kill();
    between.set(if forgetful { Way::Forgetful } else { Way::Pass });
    let mut desk = world.desk();
    if !world.settles() {
        return Err(format!("the desk still keeps {:?}", world.kept()));
    }
    let (note, shown) = (world.note("Plan"), desk.ask(json!({"read": "Plan"})));
    if note != "One.\n" || shown["text"] != "One.\n" {
        return Err(format!("what was cut is back: the note reads {note:?} and the desk shows {shown}"));
    }
    Ok(())
}

#[test]
fn cut_stays_cut_when_the_desk_sends_twice() {
    assert_eq!(cut_stays_cut(false), Ok(()));
}

#[test]
fn a_change_that_is_done_twice_when_it_is_sent_twice_is_noticed() {
    let noticed = cut_stays_cut(true);
    assert!(noticed.as_ref().is_err_and(|why| why.contains("what was cut is back")), "{noticed:?}");
}

// ── SaidIsKept, HeardOnce, SaidWhereAsked ────────────────────────────────

const SAID_AFTER_TWO: &str = "One.\n\nTwo.\n\nthe list goes out on friday\n\nThree.\n";

/// A recording is at the desk until its words are in the note, whenever the desk is killed.
/// `forgets` breaks it: what the desk had on its disk is gone with it.
fn said_is_kept(moment: Moment, forgets: bool) -> Result<(), String> {
    let mut world = World::new();
    world.write("Plan", PLAN);
    let between = (moment == Moment::OnItsWay).then(|| Between::new(world.port, "/doc/say", Way::Stall));
    if let Some(between) = &between {
        world.points_at(between.port);
    }
    let mut desk = world.desk();
    desk.speak("Plan", "Two.");
    if moment == Moment::Away {
        world.service(false);
    }
    match &between {
        Some(between) => {
            desk.send(json!({"hear": "stop"}));
            if !between.saw(1) {
                return Err("the recording was not sent".into());
            }
        }
        None if moment == Moment::Closed => {}
        None => {
            let answer = desk.ask(json!({"hear": "stop"}));
            if answer != json!({"later": true}) {
                return Err(format!("{moment:?}: nothing could take it, and the desk answered {answer}"));
            }
        }
    }
    if moment == Moment::Closed {
        // The window goes while the microphone is open. What was said until then is not lost with it.
        if !desk.close(Duration::from_secs(8)) {
            return Err("it did not end when the window closed".into());
        }
    } else {
        desk.kill();
    }
    if forgets {
        forget(&world);
    }
    world.service(true);
    world.points_at(world.port);
    let _desk = world.desk();
    world.reads("Plan", SAID_AFTER_TWO).map_err(|stands| format!("{moment:?}: what was said is not kept. The note reads {stands:?}"))?;
    if !world.settles() {
        return Err(format!("{moment:?}: it is in the note and the desk still keeps {:?}", world.kept()));
    }
    Ok(())
}

#[test]
fn said_is_kept_whenever_the_desk_is_killed() {
    for moment in [Moment::Away, Moment::OnItsWay, Moment::Closed] {
        assert_eq!(said_is_kept(moment, false), Ok(()));
    }
}

#[test]
fn a_desk_that_keeps_a_recording_in_its_head_alone_is_noticed() {
    for moment in [Moment::Away, Moment::OnItsWay] {
        let noticed = said_is_kept(moment, true);
        assert!(noticed.as_ref().is_err_and(|why| why.contains("is not kept")), "{noticed:?}");
    }
}

/// The microphone is not left open by a desk that is gone. `within` is how long the program that
/// records is given to end.
#[cfg(target_os = "linux")]
fn the_microphone_closes(world: &World, within: Duration) -> bool {
    let until = Instant::now() + within;
    while world.recorders() > 0 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    world.recorders() == 0
}

#[cfg(target_os = "linux")]
#[test]
fn a_desk_that_is_killed_while_it_listens_leaves_no_microphone_open() {
    let world = World::new();
    world.write("Plan", PLAN);
    let mut desk = world.desk();
    assert!(desk.speak("Plan", "Two."));
    assert_eq!(world.recorders(), 1);
    desk.kill();
    assert!(the_microphone_closes(&world, Duration::from_secs(5)), "the recorder outlived the desk");
    // What was being said when it was killed is nobody's: nothing of it is kept, and the note is as it was.
    let mut desk = world.desk();
    assert!(world.settles(), "the desk still keeps {:?}", world.kept());
    assert_eq!(world.note("Plan"), PLAN);
    // And one that is closed as it should be, or stops as asked, has none either, and nobody is left minding it.
    assert!(desk.speak("Plan", "Two."));
    desk.send(json!({"hear": "stop"}));
    world.reads("Plan", SAID_AFTER_TWO).unwrap();
    assert!(the_microphone_closes(&world, Duration::from_secs(5)));
    assert!(desk.speak("Plan", "Two."));
    assert!(desk.close(Duration::from_secs(20)));
    assert!(the_microphone_closes(&world, Duration::from_secs(5)));
}

/// What was said is in the note once, though the desk sends the recording twice. `forgetful`
/// breaks it: the second is not known to be the first again.
fn heard_once(forgetful: bool) -> Result<(), String> {
    let world = World::new();
    world.write("Plan", PLAN);
    let between = Between::new(world.port, "/doc/say", Way::Swallow);
    world.points_at(between.port);
    let mut desk = world.desk();
    desk.speak("Plan", "Two.");
    desk.send(json!({"hear": "stop"}));
    // The service has heard it, and the desk never learns.
    world.reads("Plan", SAID_AFTER_TWO).map_err(|stands| format!("it was never heard: {stands:?}"))?;
    desk.kill();
    between.set(if forgetful { Way::Forgetful } else { Way::Pass });
    let _desk = world.desk();
    if !world.settles() {
        return Err(format!("the desk still keeps {:?}", world.kept()));
    }
    match times(&world.note("Plan"), HEARD) {
        1 => Ok(()),
        many => Err(format!("what was said once is in the note {many} times: {:?}", world.note("Plan"))),
    }
}

#[test]
fn heard_once_when_the_recording_is_sent_twice() {
    assert_eq!(heard_once(false), Ok(()));
}

#[test]
fn a_recording_that_is_heard_twice_when_it_is_sent_twice_is_noticed() {
    let noticed = heard_once(true);
    assert!(noticed.as_ref().is_err_and(|why| why.contains("2 times")), "{noticed:?}");
}

/// What was said stands after the paragraph the caret was in when speaking began, also when
/// typing went on meanwhile, in that paragraph and elsewhere, and when the service was away
/// when it began. `way` breaks it with `NoPlace`: the place does not go with the recording.
fn said_where_asked(way: Way, away_at_first: bool) -> Result<(), String> {
    let mut world = World::new();
    world.write("Plan", PLAN);
    let between = Between::new(world.port, "/doc/say", way);
    world.points_at(between.port);
    let mut desk = world.desk();
    desk.ask(json!({"read": "Plan"}));
    if away_at_first {
        world.service(false);
    }
    desk.speak("Plan", "Two.");
    let typed = "One, typed meanwhile.\n\nTwo.\n\nThree.\n\nFour, typed meanwhile.\n";
    write(&mut desk, PLAN, typed, "typed-where-1");
    let wanted = typed.replace("Two.\n", &format!("Two.\n\n{HEARD}\n"));
    if away_at_first {
        let answer = desk.ask(json!({"hear": "stop"}));
        if answer != json!({"later": true}) {
            return Err(format!("nothing could take it, and the desk answered {answer}"));
        }
        world.service(true);
    } else {
        let answer = desk.ask(json!({"hear": "stop"}));
        if answer["text"] != wanted {
            return Err(format!("it is not where it was said, in what the desk answers: {answer}"));
        }
    }
    world.reads("Plan", &wanted).map_err(|stands| format!("it is not where it was said: {stands:?}"))
}

#[test]
fn said_where_asked_also_when_typing_went_on_meanwhile() {
    assert_eq!(said_where_asked(Way::Pass, false), Ok(()));
    assert_eq!(said_where_asked(Way::Pass, true), Ok(()));
}

#[test]
fn a_recording_that_goes_without_its_place_is_noticed() {
    let noticed = said_where_asked(Way::NoPlace, false);
    assert!(noticed.as_ref().is_err_and(|why| why.contains("not where it was said")), "{noticed:?}");
}

// ── InTheEnd ─────────────────────────────────────────────────────────────

/// When nobody writes any more, the window, the desk and the note read the same, and the desk
/// keeps nothing. `comes_back` false breaks it: the service stays away.
fn in_the_end(comes_back: bool) -> Result<(), String> {
    let mut world = World::new();
    world.write("Plan", PLAN);
    let mut desk = world.desk();
    let seen = desk.ask(json!({"read": "Plan"}))["text"].as_str().unwrap_or_default().to_string();
    world.service(false);
    let typed = write(&mut desk, &seen, &seen.replace("One.", "One, at the desk."), "typed-end-1")["text"].as_str().unwrap_or_default().to_string();
    write(&mut desk, &typed, &format!("{typed}\nFour, at the desk.\n"), "typed-end-2");
    world.write("Plan", &format!("Nought, on the phone.\n\n{PLAN}"));
    desk.speak("Plan", "Two.");
    desk.ask(json!({"hear": "stop"}));
    if comes_back {
        world.service(true);
    }
    let until = Instant::now() + Duration::from_secs(if comes_back { 15 } else { 4 });
    loop {
        let (shown, note) = (desk.ask(json!({"read": "Plan"})), world.note("Plan"));
        let all = ["One, at the desk.", "Four, at the desk.", "Nought, on the phone.", HEARD].iter().all(|words| times(&note, words) == 1);
        if all && shown.get("later").is_none() && shown["text"] == note.as_str() && world.kept().is_empty() {
            return Ok(());
        }
        if Instant::now() > until {
            return Err(format!("they do not read the same in the end: the desk shows {shown}, the note reads {note:?}, and the desk keeps {} things", world.kept().len()));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
fn in_the_end_the_desk_and_the_note_read_the_same() {
    assert_eq!(in_the_end(true), Ok(()));
}

#[test]
fn a_service_that_never_comes_back_is_noticed() {
    let noticed = in_the_end(false);
    assert!(noticed.as_ref().is_err_and(|why| why.contains("do not read the same")), "{noticed:?}");
}

// ── B6: no words where they do not belong ────────────────────────────────

/// No word of a note in a log, an error or the settings, and what waits on this device is for
/// this person alone to read and gone when it has landed. `log_text` breaks it with a service
/// that was told to log the words; `window_keeps` with a window that keeps one as a setting.
fn no_words_where_they_do_not_belong(log_text: bool, window_keeps: bool) -> Result<(), String> {
    let words = ["zebrafish", "quokka", "wombat", "friday"];
    let mut world = World::new();
    world.log_text = log_text;
    world.service(true);
    let mut desk = world.desk();
    let mut said = Vec::new();
    let mut ask = |desk: &mut Desk, line: Value| {
        let answer = desk.ask(line);
        said.extend(["error", "say", "none"].iter().filter_map(|key| answer.get(key).map(Value::to_string)));
        answer
    };
    ask(&mut desk, json!({"new": "Plan"}));
    ask(&mut desk, json!({"write": "Plan", "was": "", "now": "The zebrafish swims.\n", "once": "typed-words-1"}));
    ask(&mut desk, json!({"check": "The zebrafish and teh quokka"}));
    ask(&mut desk, json!({"find": "zebrafish"}));
    ask(&mut desk, json!({"find": "/zebra(fish/"}));
    ask(&mut desk, json!({"ask": "The wombat goes out thursday.", "marks": [{"start": 21, "end": 29}], "note": "is the wombat late"}));
    desk.speak("Plan", "The zebrafish swims.");
    ask(&mut desk, json!({"hear": "stop"}));
    ask(&mut desk, json!({"keep": "text-size", "value": 18}));
    if window_keeps {
        ask(&mut desk, json!({"keep": "last-word", "value": "zebrafish"}));
    }
    // What goes wrong is said without the words too.
    ask(&mut desk, json!({"read": "The quokka"}));
    ask(&mut desk, json!({"new": "Plan"}));
    ask(&mut desk, json!({"back": "The wombat"}));
    ask(&mut desk, json!({"keep": "last", "value": "The zebrafish swims, and the quokka looks on from the bank of the river."}));
    ask(&mut desk, json!({"write": "../zebrafish", "was": "", "now": "The quokka.\n", "once": "typed-words-2"}));
    desk.line("the zebrafish is no question {");

    // While the service is away, what was typed waits on this device: not among the notes, and
    // for this person alone to read.
    world.service(false);
    let stands = world.note("Plan");
    ask(&mut desk, json!({"write": "Plan", "was": stands, "now": format!("{stands}\nThe quokka waits.\n"), "once": "typed-words-3"}));
    desk.speak("Plan", "");
    ask(&mut desk, json!({"hear": "stop"}));
    let waiting = world.kept();
    if waiting.len() < 2 {
        return Err(format!("nothing waits on this device: {waiting:?}"));
    }
    #[cfg(unix)]
    for file in &waiting {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: &std::path::Path| std::fs::metadata(path).map(|m| m.permissions().mode() & 0o777).unwrap_or(0);
        if mode(file) != 0o600 || file.parent().is_some_and(|folder| mode(folder) != 0o700) {
            return Err(format!("what waits can be read by others: {}", file.display()));
        }
    }
    world.service(true);
    world.reads("Plan", &format!("{stands}\nThe quokka waits.\n\n{HEARD}\n")).map_err(|stands| format!("it did not land: {stands:?}"))?;
    if !world.settles() {
        return Err(format!("it has landed and is still on this device: {:?}", world.kept()));
    }
    desk.kill();

    let mut places = vec![("the service's log".to_string(), world.log()), ("what the desk says when something is wrong".to_string(), world.desk_log()), ("an answer that says what went wrong".to_string(), said.join("\n"))];
    // Everything of this person's outside the notes: the settings, and what the desk keeps.
    for file in world.files("home") {
        places.push((format!("the file {}", file.strip_prefix(world.at("home")).unwrap_or(&file).display()), String::from_utf8_lossy(&std::fs::read(&file).unwrap_or_default()).to_string()));
    }
    for (place, text) in places {
        if let Some(word) = words.iter().find(|word| text.to_lowercase().contains(*word)) {
            return Err(format!("a word of a note is in {place}: {word}"));
        }
    }
    Ok(())
}

#[test]
fn no_words_where_they_do_not_belong_in_a_log_an_error_or_the_settings() {
    assert_eq!(no_words_where_they_do_not_belong(false, false), Ok(()));
}

#[test]
fn a_log_with_the_words_in_it_is_noticed() {
    let noticed = no_words_where_they_do_not_belong(true, false);
    assert!(noticed.as_ref().is_err_and(|why| why.contains("the service's log")), "{noticed:?}");
}

#[test]
fn a_window_that_keeps_a_word_of_the_note_as_a_setting_is_noticed() {
    let noticed = no_words_where_they_do_not_belong(false, true);
    assert!(noticed.as_ref().is_err_and(|why| why.contains("a word of a note is in the file")), "{noticed:?}");
}

/// What the writer taught the editor outlives the desk, and is where it belongs: their own words
/// beside their names and spellings, and what is words of a note (left alone, changed) for this
/// person alone to read, apart from what waits, in no setting, no log and not in the folder.
/// `as_setting` breaks it with a window that keeps what was left alone as a setting.
fn taught_is_kept_where_it_belongs(as_setting: bool) -> Result<(), String> {
    let world = World::new();
    world.write("Plan", "my friend was too fast\n");
    let mut desk = world.desk();
    let change = json!({"start": 3, "was": "zebrafish", "now": "friend", "own": false});
    desk.ask(json!({"words": {"add": "quokka"}}));
    desk.ask(json!({"left": {"add": "passive The wombat was seen."}}));
    desk.ask(json!({"changed": "Plan", "changes": [change]}));
    if as_setting {
        desk.ask(json!({"keep": "left", "value": "wombat"}));
    }
    desk.kill();
    let mut desk = world.desk();
    let kept = (desk.ask(json!({"words": {}})), desk.ask(json!({"left": {}})), desk.ask(json!({"changes": "Plan"})));
    if kept != (json!({"words": ["quokka"]}), json!({"left": ["passive The wombat was seen."]}), json!({"changes": [change]})) {
        return Err(format!("it did not outlive the desk: {kept:?}"));
    }
    desk.kill();
    if !world.kept().is_empty() {
        return Err(format!("it is among what waits for the service: {:?}", world.kept()));
    }
    let read = |file: &std::path::Path| String::from_utf8_lossy(&std::fs::read(file).unwrap_or_default()).to_string();
    if read(&world.at("home/config/erle/words.txt")) != "quokka\n" {
        return Err("the writer's own words are not beside the names and spellings, one a line".into());
    }
    for file in world.files("home").into_iter().chain(world.files("Notes")) {
        let (text, taught) = (read(&file).to_lowercase(), file.starts_with(world.at("home/data/erle/taught")));
        if !taught && (text.contains("wombat") || text.contains("zebrafish")) && file != world.at("Notes/Plan.md") {
            return Err(format!("words of a note are in {}", file.strip_prefix(world.dir.path()).unwrap_or(&file).display()));
        }
        #[cfg(unix)]
        if taught {
            use std::os::unix::fs::PermissionsExt;
            let mode = |path: &std::path::Path| std::fs::metadata(path).map(|m| m.permissions().mode() & 0o777).unwrap_or(0);
            if mode(&file) != 0o600 || file.parent().is_some_and(|folder| mode(folder) != 0o700) {
                return Err(format!("what was taught can be read by others: {}", file.display()));
            }
        }
    }
    let log = world.desk_log() + &world.log();
    if ["quokka", "wombat", "zebrafish"].iter().any(|word| log.to_lowercase().contains(word)) {
        return Err("a word that was taught is in a log".into());
    }
    Ok(())
}

#[test]
fn what_the_writer_taught_outlives_the_desk_and_is_where_it_belongs() {
    assert_eq!(taught_is_kept_where_it_belongs(false), Ok(()));
}

#[test]
fn what_was_left_alone_kept_as_a_setting_is_noticed() {
    let noticed = taught_is_kept_where_it_belongs(true);
    assert!(noticed.as_ref().is_err_and(|why| why.contains("home/config/erle/window")), "{noticed:?}");
}
