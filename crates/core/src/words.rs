//! What went wrong, in words for a person. The service sends a code, which apps act on, and beside
//! it the sentence from here, which they show.

/// The sentence for a code. None for what is not a code but says why already.
pub fn sentence(code: &str) -> Option<&'static str> {
    Some(match code {
        "key" => "That key isn't right",
        "not yours" => "Only the owner can do that",
        "origin" => "Erle doesn't take that from a web page",
        "too big" => "That's too long to send",
        "upload" => "That didn't all arrive. Try again",
        "failed" => "Something went wrong",
        "name" => "That name won't work",
        "not there" => "It's no longer there",
        "taken" => "That name's already taken",
        "changed" => "That part has changed since. Take another look",
        "beside" => "That part had changed, so both versions are there",
        "whole" => "That note has changed since",
        "folder" => "Couldn't open or save to your notes folder",
        "no folder" => "Erle doesn't know where your notes are yet",
        "nothing said" => "Didn't catch that. Try again",
        "not heard" => "Couldn't turn that recording into text",
        "not tidied" => "Couldn't tidy that text",
        "nothing asked" => "Mark something or write a question first",
        "no editor" => "The AI editor is off",
        "no sign-in" => "Erle isn't signed in to its AI",
        // From an older server.
        "editor" => "The editor didn't answer",
        "server and key" => "Fill in the address and the key",
        "address and model" => "Fill in the address and the model",
        "out of reach" => "Couldn't connect",
        "the key is not the server's" => "That key isn't right",
        "the server is an older Erle" => "The other computer needs a newer Erle",
        // What the desk of the editor says itself.
        "not kept" => "Couldn't keep that on this computer",
        "listening" => "Already listening",
        "not listening" => "Not listening",
        "no microphone" => "To record, install pipewire, alsa-utils or ffmpeg",
        "microphone" => "Couldn't open the microphone",
        // An app asked in a way that no app of this version does.
        "after" | "change" | "length" | "marks" | "name and was" | "now" | "once" | "patch" | "text" | "text, marks and note" | "was and now" => "Erle didn't understand that",
        _ => return None,
    })
}

/// What to show for a code, or for what says why already.
pub fn say(why: &str) -> String {
    sentence(why).map_or_else(|| capital(why), String::from)
}

/// How it stands with the server: `in step`, or `waiting: <why>`.
pub fn standing(state: &str) -> String {
    match state.strip_prefix("waiting: ") {
        Some(why) => format!("Waiting. {}", say(why)),
        None if state == "in step" => "Up to date".into(),
        None => capital(state),
    }
}

fn capital(text: &str) -> String {
    let mut all = text.chars();
    all.next().map_or_else(String::new, |first| first.to_uppercase().chain(all).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_has_its_sentence_and_a_reason_is_made_one() {
        assert_eq!(say("taken"), "That name's already taken");
        assert_eq!(say(crate::spine::Refused::ByHand.why()), "You changed that by hand");
        assert_eq!(say("øl is not there"), "Øl is not there");
        assert_eq!(say(""), "");
    }

    #[test]
    fn how_it_stands_with_the_server() {
        assert_eq!(standing("in step"), "Up to date");
        assert_eq!(standing("waiting: out of reach"), "Waiting. Couldn't connect");
        assert_eq!(standing("waiting: \"What now?\" can't be synced"), "Waiting. \"What now?\" can't be synced");
        assert_eq!(standing(""), "", "nothing is known yet");
    }
}
