//! Speech into written words: heard, names put right, cleaned, names put right again.
//!
//! The recogniser, the cleaner and the keyboard are whatever the service hands in. Nothing here
//! writes the words down. `spec/Erle.tla`: SaidIsNotLost, NamesHisWay.

use crate::names::Table;
use crate::typing::Landed;
use crate::yours;
use std::path::Path;

/// Audio in, words out, or nothing when it cannot be reached or heard nothing.
pub trait Recogniser: Send + Sync {
    fn hear(&self, wav: &Path) -> Option<String>;
}

/// Speech into written prose, or nothing when it cannot be reached.
pub trait Cleaner: Send + Sync {
    fn clean(&self, heard: &str) -> Option<String>;
}

/// Whatever puts characters into the focused window.
pub trait Keys: Send + Sync {
    fn put(&self, text: &str) -> Landed;
}

/// The words in a recording, and nothing done with them.
///
/// The names go right before the cleaner as well as after: it rewrites a name it does not know
/// into one it does, and by then there is nothing left for the table to match. Cleaning is an
/// improvement, not a gate: when the cleaner does not answer, what was heard is the answer. And
/// the cleaner may take words out but not put words in: the words that land are the ones said.
pub fn read(ears: &dyn Recogniser, cleaner: &dyn Cleaner, names: &Table, wav: &Path) -> Option<String> {
    both(ears, cleaner, names, wav).map(|(_, written)| written)
}

/// What was heard, and what is to be written. They are the same when the cleaner did not
/// answer, changed nothing, or was not listened to.
pub fn both(ears: &dyn Recogniser, cleaner: &dyn Cleaner, names: &Table, wav: &Path) -> Option<(String, String)> {
    tidy(&ears.hear(wav)?, cleaner, names)
}

/// The same, for words that were heard already. Nothing, if there are none.
pub fn tidy(heard: &str, cleaner: &dyn Cleaner, names: &Table) -> Option<(String, String)> {
    let heard = names.fix(heard.trim());
    if heard.is_empty() {
        return None;
    }
    let Some(cleaned) = cleaner.clean(&heard).map(|c| c.trim().to_string()).filter(|c| !c.is_empty()) else {
        return Some((heard.clone(), heard));
    };
    // The cleaner tidies; it does not write. If a word comes back that was not said, what was
    // heard is the answer, as it was heard.
    let written = yours::keep(&heard, names.fix(&cleaned));
    Some((heard, written))
}

/// One recording, into the focused window of this machine.
pub fn say(ears: &dyn Recogniser, cleaner: &dyn Cleaner, keys: &dyn Keys, names: &Table, wav: &Path) -> Option<(String, Landed)> {
    let written = read(ears, cleaner, names, wav)?;
    let landed = keys.put(&written);
    Some((written, landed))
}

/// The recogniser's request: one file in a form, the shape OpenAI's `/v1/audio/transcriptions` takes.
pub fn form(boundary: &str, wav: &[u8]) -> Vec<u8> {
    let mut body = format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"clip.wav\"\r\nContent-Type: audio/wav\r\n\r\n").into_bytes();
    body.extend_from_slice(wav);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

const SYSTEM: &str = "You are a text normalizer for speech-to-text transcripts. The input begins with a control line specifying the styling, structure, and context settings; clean the transcript to match those settings and output only the cleaned text.";

/// The cleaner's request, for ollama's `/api/generate`.
///
/// The empty thinking block is written by hand. The model's file carries a template that opens a
/// `<think>` block, the model was trained with thinking off, and asking for it to be off does not
/// change the template: the model answers with nothing, and no error anywhere.
pub fn cleaning(model: &str, style: &str, heard: &str) -> serde_json::Value {
    let prompt = format!(
        "<|im_start|>system\n{SYSTEM}<|im_end|>\n<|im_start|>user\n[Styling: {style}] [Structure: prose] [Context: general]\n{heard}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n"
    );
    serde_json::json!({
        "model": model, "stream": false, "raw": true, "prompt": prompt,
        "options": {"temperature": 0, "num_predict": 512, "stop": ["<|im_end|>"]},
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Ears(Option<&'static str>);
    impl Recogniser for Ears {
        fn hear(&self, _: &Path) -> Option<String> {
            self.0.map(String::from)
        }
    }

    /// Answers with what it was built with, and remembers what it was asked.
    struct Clean(Option<&'static str>, Mutex<Vec<String>>);
    impl Clean {
        fn new(answer: Option<&'static str>) -> Clean {
            Clean(answer, Mutex::new(Vec::new()))
        }
    }
    impl Cleaner for Clean {
        fn clean(&self, heard: &str) -> Option<String> {
            self.1.lock().unwrap().push(heard.to_string());
            self.0.map(String::from)
        }
    }

    struct Board(Mutex<Vec<String>>);
    impl Keys for Board {
        fn put(&self, text: &str) -> Landed {
            self.0.lock().unwrap().push(text.to_string());
            Landed::Typed("wtype".into())
        }
    }

    fn wav() -> &'static Path {
        Path::new("clip.wav")
    }

    #[test]
    fn heard_then_cleaned_then_typed() {
        let board = Board(Mutex::new(Vec::new()));
        let (written, landed) = say(&Ears(Some("um hello there")), &Clean::new(Some("Hello there.")), &board, &Table::default(), wav()).unwrap();
        assert_eq!(written, "Hello there.");
        assert_eq!(landed, Landed::Typed("wtype".into()));
        assert_eq!(*board.0.lock().unwrap(), ["Hello there."]);
    }

    #[test]
    fn a_cleaner_that_does_not_answer_types_what_was_heard() {
        let board = Board(Mutex::new(Vec::new()));
        for silent in [None, Some(""), Some("  ")] {
            let (written, _) = say(&Ears(Some("um hello there")), &Clean::new(silent), &board, &Table::default(), wav()).unwrap();
            assert_eq!(written, "um hello there");
        }
        assert_eq!(board.0.lock().unwrap().len(), 3);
    }

    #[test]
    fn silence_and_a_dead_recogniser_type_nothing() {
        let board = Board(Mutex::new(Vec::new()));
        let clean = Clean::new(Some("Invented."));
        for nothing in [None, Some(""), Some("  \n")] {
            assert_eq!(say(&Ears(nothing), &clean, &board, &Table::default(), wav()), None);
        }
        assert!(board.0.lock().unwrap().is_empty());
        assert!(clean.1.lock().unwrap().is_empty(), "the cleaner is not asked about nothing");
    }

    #[test]
    fn reading_does_not_touch_the_keyboard() {
        assert_eq!(read(&Ears(Some("hello")), &Clean::new(Some("Hello.")), &Table::default(), wav()).unwrap(), "Hello.");
    }

    #[test]
    fn the_cleaner_is_given_the_name_already_spelled() {
        let names = Table::parse("ingred = Ingrid");
        let clean = Clean::new(Some("I met Ingrid."));
        read(&Ears(Some("i met ingred")), &clean, &names, wav());
        assert_eq!(*clean.1.lock().unwrap(), ["i met Ingrid"]);
    }

    #[test]
    fn a_name_the_cleaner_rewrote_is_put_back() {
        let names = Table::parse("ingred = Ingrid\ninga = Ingrid");
        let written = read(&Ears(Some("i met ingred")), &Clean::new(Some("I met Inga.")), &names, wav()).unwrap();
        assert_eq!(written, "I met Ingrid.");
    }

    #[test]
    fn a_cleaner_that_writes_its_own_words_is_not_listened_to() {
        let board = Board(Mutex::new(Vec::new()));
        let (written, _) = say(&Ears(Some("um the pricing bit is flabby")), &Clean::new(Some("The pricing section lacks rigour.")), &board, &Table::default(), wav()).unwrap();
        assert_eq!(written, "um the pricing bit is flabby");
        assert_eq!(*board.0.lock().unwrap(), ["um the pricing bit is flabby"]);
    }

    #[test]
    fn the_recording_goes_to_the_recogniser_as_one_file_in_a_form() {
        let body = form("XYZ", b"RIFFdata");
        let text = String::from_utf8_lossy(&body);
        assert!(text.starts_with("--XYZ\r\n"));
        assert!(text.contains("name=\"file\"; filename=\"clip.wav\""));
        assert!(text.contains("\r\n\r\nRIFFdata\r\n--XYZ--\r\n"));
    }

    #[test]
    fn the_cleaner_is_asked_with_thinking_already_closed() {
        let ask = cleaning("s1-mini", "semi-formal", "um hello");
        let prompt = ask["prompt"].as_str().unwrap();
        assert!(prompt.contains("[Styling: semi-formal] [Structure: prose] [Context: general]\num hello<|im_end|>"));
        assert!(prompt.ends_with("<|im_start|>assistant\n<think>\n\n</think>\n\n"));
        assert_eq!(ask["raw"], true);
        assert_eq!(ask["stream"], false);
    }
}
