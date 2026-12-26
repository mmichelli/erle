//! Whether written words are the ones that were said.
//!
//! The job Erle is for is sounding like yourself. The cleaner may take words out ("um", a word
//! said twice) and may put in capitals and punctuation. It may not put in a word. This is how
//! that is known, with no model: every word written has to be a word that was heard.
//! `spec/Erle.tla`: YourWords.

/// The words in a sentence, without case or the punctuation around them.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’'))
        .map(|w| w.trim_matches(['\'', '’']).to_lowercase().replace('’', "'"))
        .filter(|w| !w.is_empty())
        .collect()
}

/// The words in `written` that were not said in `heard`. A word said once may be written once.
pub fn added(heard: &str, written: &str) -> Vec<String> {
    let mut said = words(heard);
    let mut added = Vec::new();
    for word in words(written) {
        match said.iter().position(|s| *s == word) {
            Some(at) => {
                said.swap_remove(at);
            }
            None => added.push(word),
        }
    }
    added
}

/// `written` if every word of it was said, and otherwise what was heard, as it was heard.
pub fn keep(heard: &str, written: String) -> String {
    if added(heard, &written).is_empty() { written } else { heard.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taking_words_out_is_tidying() {
        assert!(added("um so the the lira moved, you know, in March", "The lira moved in March.").is_empty());
    }

    #[test]
    fn capitals_and_punctuation_are_not_words() {
        assert!(added("we do not reprice until april", "We do not reprice — until April!").is_empty());
        assert!(added("it's nobody's job", "It’s nobody’s job.").is_empty());
    }

    #[test]
    fn a_word_that_was_not_said_is_found() {
        assert_eq!(added("the pricing bit is flabby", "The pricing section is weak."), ["section", "weak"]);
    }

    #[test]
    fn a_contraction_opened_up_is_not_how_it_was_said() {
        assert_eq!(added("i don't think so", "I do not think so."), ["do", "not"]);
    }

    #[test]
    fn a_word_said_once_is_written_once() {
        assert_eq!(added("very good", "Very, very good."), ["very"]);
    }

    #[test]
    fn a_number_written_as_a_figure_was_not_said_that_way() {
        assert_eq!(added("twenty per cent", "20 per cent"), ["20"]);
    }

    #[test]
    fn what_is_kept_is_all_of_one_or_all_of_the_other() {
        assert_eq!(keep("um the lira moved", "The lira moved.".into()), "The lira moved.");
        assert_eq!(keep("um the lira moved", "The currency shifted.".into()), "um the lira moved");
    }
}
