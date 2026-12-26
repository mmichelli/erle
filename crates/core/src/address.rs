//! Whether the assistant was being spoken to, and what was said once its name is off the front.
//!
//! This decides whether a sentence is typed into whoever you are messaging or handed to something
//! that can write to your documents, so it is here, where it can be tried without a phone.

/// The word that means "file this", as opposed to the name, which means "answer this". Front only:
/// at the end of a sentence it is almost always a noun.
pub const FILE_IT: &str = "note";

/// The name, and any mishearing worth writing down, separated by commas.
pub fn parse(field: &str) -> Vec<String> {
    field.split(',').map(|n| n.trim().to_lowercase()).filter(|n| !n.is_empty()).collect()
}

fn split(said: &str) -> Vec<&str> {
    said.split_whitespace().collect()
}

/// A spoken word without the punctuation the recogniser hung on it.
fn bare(word: &str) -> String {
    word.to_lowercase().trim_matches(['.', ',', '!', '?', ':', ';', '"', '\'', '-']).to_string()
}

/// One letter out is still the name: one changed, dropped or added, and only for names of four
/// letters or more. Tight on purpose. A bigger mishearing goes in the list, where it can be seen.
fn near(name: &str, word: &str) -> bool {
    let (n, w): (Vec<char>, Vec<char>) = (name.chars().collect(), word.chars().collect());
    if n.len() < 4 || w.len() < 3 || n.len().abs_diff(w.len()) > 1 {
        return false;
    }
    let (mut i, mut j, mut slack) = (0, 0, true);
    while i < n.len() && j < w.len() {
        if n[i] == w[j] {
            i += 1;
            j += 1;
            continue;
        }
        if !slack {
            return false;
        }
        slack = false;
        match n.len().cmp(&w.len()) {
            std::cmp::Ordering::Greater => i += 1,
            std::cmp::Ordering::Less => j += 1,
            std::cmp::Ordering::Equal => {
                i += 1;
                j += 1;
            }
        }
    }
    // Whatever is left over is the one allowed difference, or one too many.
    (n.len() - i) + (w.len() - j) <= usize::from(slack)
}

fn matches(names: &[String], word: &str) -> bool {
    names.iter().any(|n| n == word || near(n, word))
}

/// Was it named, at either end of what was said? Not in the middle: there it is somebody being
/// talked about. And never on its own: one word is not an instruction.
pub fn spoken(names: &[String], said: &str) -> bool {
    let words = split(said);
    if names.is_empty() || words.len() < 2 {
        return false;
    }
    matches(names, &bare(words[0])) || matches(names, &bare(words[words.len() - 1]))
}

/// Is this for the assistant at all, to answer or to file?
pub fn addressed(names: &[String], said: &str) -> bool {
    match split(said).first() {
        None => false,
        Some(first) => bare(first) == FILE_IT || spoken(names, said),
    }
}

/// What was said with the name taken off, whichever end it was on.
pub fn strip(names: &[String], said: &str) -> String {
    let words = split(said);
    let edge = [' ', ',', '.', ':', ';', '-'];
    if words.len() < 2 {
        return said.trim().to_string();
    }
    if matches(names, &bare(words[0])) {
        return words[1..].join(" ").trim_start_matches(edge).to_string();
    }
    if matches(names, &bare(words[words.len() - 1])) {
        return words[..words.len() - 1].join(" ").trim_end_matches(edge).to_string();
    }
    said.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Vec<String> {
        parse("Bobby, bobbie ,")
    }

    #[test]
    fn the_field_is_names_separated_by_commas() {
        assert_eq!(names(), vec!["bobby", "bobbie"]);
        assert!(parse(" , ").is_empty());
    }

    #[test]
    fn named_at_either_end_is_spoken_to() {
        assert!(spoken(&names(), "Bobby, move that up"));
        assert!(spoken(&names(), "move that up, bobby."));
    }

    #[test]
    fn named_in_the_middle_is_talked_about() {
        assert!(!spoken(&names(), "I told Bobby to move that up"));
    }

    #[test]
    fn the_name_alone_is_not_an_instruction() {
        assert!(!spoken(&names(), "Bobby"));
        assert!(!spoken(&[], "Bobby do it"));
    }

    #[test]
    fn one_letter_out_is_still_the_name() {
        assert!(spoken(&names(), "Bobbi, move that up")); // dropped
        assert!(spoken(&names(), "Bobbyy, move that up")); // added
        assert!(spoken(&names(), "Bobba, move that up")); // changed
    }

    #[test]
    fn two_letters_out_is_another_word() {
        assert!(!spoken(&parse("bobby"), "Robbie, move that up"));
        assert!(!spoken(&parse("bobby"), "lorry, move that up"));
    }

    #[test]
    fn a_short_name_must_be_exact() {
        assert!(spoken(&parse("bo"), "bo, move that up"));
        assert!(!spoken(&parse("bob"), "bot, move that up"));
    }

    #[test]
    fn note_at_the_front_files_it() {
        assert!(addressed(&[], "Note: the lira moved in March"));
        assert!(!addressed(&[], "read back the last note"));
        assert!(!addressed(&names(), ""));
    }

    #[test]
    fn the_name_comes_off_whichever_end_it_was_on() {
        assert_eq!(strip(&names(), "Bobby, move that up"), "move that up");
        assert_eq!(strip(&names(), "move that up, Bobby."), "move that up");
        assert_eq!(strip(&names(), "  nobody named here "), "nobody named here");
        assert_eq!(strip(&names(), "Bobby"), "Bobby");
    }
}
