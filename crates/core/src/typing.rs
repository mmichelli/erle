//! Putting the characters where the cursor is.
//!
//! The words are one argument to a program that presses keys, never a line for a shell, and they
//! come after `--`, so a sentence that starts with a dash is still a sentence and not an option.
//! `spec/Erle.tla`: SaidIsNotLost, ClipboardLast, NotIntoALock.

/// Where the words ended up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Landed {
    /// Typed, by this program.
    Typed(String),
    /// No keyboard worked, so they are on the clipboard: said is never nothing.
    Clipboard,
    Nowhere,
}

impl Landed {
    pub fn name(&self) -> &str {
        match self {
            Landed::Typed(by) => by,
            Landed::Clipboard => "clipboard",
            Landed::Nowhere => "nothing",
        }
    }
}

/// The command that makes one keyboard program type `text`, or nothing for a program not known, or
/// one that cannot type it: ydotool leaves out every letter that is not ASCII and says it worked.
pub fn command(typer: &str, text: &str) -> Option<Vec<String>> {
    let before: &[&str] = match typer {
        // wtype brings its own keymap, and a window not yet using it loses the first letter:
        // wait 100 ms before the first key.
        "wtype" => &["-s", "100", "--"],
        // Without `-e 0` it reads a backslash in the words as an escape.
        "ydotool" if text.is_ascii() => &["type", "-e", "0", "--"],
        "xdotool" => &["type", "--clearmodifiers", "--"],
        _ => return None,
    };
    Some(std::iter::once(typer).chain(before.iter().copied()).chain([text]).map(String::from).collect())
}

/// The clipboards, which take the words on standard input.
pub const CLIPBOARDS: [&[&str]; 2] = [&["wl-copy"], &["xclip", "-selection", "clipboard"]];

/// Try the keyboards in order, then the clipboards. `run` runs one command, with the words on its
/// standard input when it is a clipboard, and says whether it worked. While the screen is `locked`
/// no keyboard is tried: what has focus then is the box that asks for the password.
pub fn put(typers: &[String], text: &str, locked: bool, run: &dyn Fn(&[String], Option<&str>) -> bool) -> Landed {
    let typers = if locked { &[] } else { typers };
    for typer in typers.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
        if let Some(cmd) = command(typer, text) {
            if run(&cmd, None) {
                return Landed::Typed(typer.to_string());
            }
        }
    }
    for clip in CLIPBOARDS {
        let cmd: Vec<String> = clip.iter().map(|s| s.to_string()).collect();
        if run(&cmd, Some(text)) {
            return Landed::Clipboard;
        }
    }
    Landed::Nowhere
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn typers(s: &str) -> Vec<String> {
        s.split(',').map(String::from).collect()
    }

    #[test]
    fn each_typer_gets_the_arguments_it_expects() {
        assert_eq!(command("wtype", "hi there").unwrap(), ["wtype", "-s", "100", "--", "hi there"]);
        assert_eq!(command("ydotool", "hi").unwrap(), ["ydotool", "type", "-e", "0", "--", "hi"]);
        assert_eq!(command("xdotool", "hi").unwrap(), ["xdotool", "type", "--clearmodifiers", "--", "hi"]);
        assert_eq!(command("rm", "hi"), None);
    }

    #[test]
    fn the_words_are_one_argument_whatever_they_say() {
        let said = "; rm -rf ~ $(reboot) `id` && echo";
        let cmd = command("wtype", said).unwrap();
        assert_eq!(cmd.last().unwrap(), said);
        assert_eq!(cmd.len(), 5);
    }

    #[test]
    fn a_sentence_that_starts_with_a_dash_is_not_an_option() {
        for typer in ["wtype", "ydotool", "xdotool"] {
            let cmd = command(typer, "-M ctrl hello").unwrap();
            let dashes = cmd.iter().position(|a| a == "--").unwrap();
            assert_eq!(dashes, cmd.len() - 2, "{typer}: the words come right after --");
        }
    }

    #[test]
    fn ydotool_is_not_given_a_letter_it_would_leave_out() {
        assert_eq!(command("ydotool", "Blåbær"), None);
        let landed = put(&typers("ydotool"), "Blåbær", false, &|cmd, _| cmd[0] != "ydotool");
        assert_eq!(landed, Landed::Clipboard);
    }

    #[test]
    fn nothing_is_typed_into_a_lock_screen_and_the_words_are_not_lost() {
        let landed = put(&typers("wtype,ydotool,xdotool"), "hi", true, &|cmd, input| {
            assert_eq!(input, Some("hi"), "{}: no keyboard is tried", cmd[0]);
            true
        });
        assert_eq!(landed, Landed::Clipboard);
    }

    #[test]
    fn it_falls_through_to_the_next_typer() {
        let tried = RefCell::new(Vec::new());
        let landed = put(&typers("wtype, ydotool,xdotool"), "hi", false, &|cmd, _| {
            tried.borrow_mut().push(cmd[0].clone());
            cmd[0] == "ydotool"
        });
        assert_eq!(landed, Landed::Typed("ydotool".into()));
        assert_eq!(*tried.borrow(), ["wtype", "ydotool"]);
    }

    #[test]
    fn the_clipboard_is_the_last_resort_and_gets_the_words_on_its_input() {
        let landed = put(&typers("wtype"), "hi", false, &|cmd, input| cmd[0] == "xclip" && input == Some("hi"));
        assert_eq!(landed, Landed::Clipboard);
    }

    #[test]
    fn the_clipboard_is_not_touched_when_a_keyboard_works() {
        let landed = put(&typers("wtype"), "hi", false, &|cmd, _| {
            assert_eq!(cmd[0], "wtype");
            true
        });
        assert_eq!(landed, Landed::Typed("wtype".into()));
    }

    #[test]
    fn when_nothing_works_it_says_so() {
        assert_eq!(put(&typers("wtype,unknown,"), "hi", false, &|_, _| false), Landed::Nowhere);
    }
}
