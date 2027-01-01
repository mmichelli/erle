//! Why a word is spelt otherwise: what was written, letter by letter, beside the word that was meant. It is about the
//! word and never about who wrote it. When nothing fits well there is no reason, for a wrong one is worse than none.
//!
//! The same as Penpal's `app/mix/cause.blood`.

use erle_core::check::{Found, Kind};

/// The reason in a few words, and which letters of the right word it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cause {
    pub why: String,
    pub lit: Vec<usize>,
}

fn because(why: impl Into<String>, lit: Vec<usize>) -> Option<Cause> {
    Some(Cause { why: why.into(), lit })
}

fn small(word: &str) -> Vec<char> {
    word.chars().flat_map(char::to_lowercase).map(|c| if c == '’' { '\'' } else { c }).collect()
}

fn vowel(c: char) -> bool {
    "aeiouy".contains(c)
}

/// Which letters of `b` are not in `a`, when as many as can be are the same.
fn added(a: &[char], b: &[char]) -> Vec<usize> {
    let mut same = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            same[i][j] = if a[i] == b[j] { same[i + 1][j + 1] + 1 } else { same[i + 1][j].max(same[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while j < b.len() {
        if i < a.len() && a[i] == b[j] && same[i][j] == same[i + 1][j + 1] + 1 {
            (i, j) = (i + 1, j + 1);
        } else if i < a.len() && same[i + 1][j] >= same[i][j + 1] {
            i += 1;
        } else {
            out.push(j);
            j += 1;
        }
    }
    out
}

/// Whether nobody hears the letter at this place of the word.
fn silent(word: &str, at: usize) -> bool {
    let (before, from) = word.split_at(at);
    let begins = |with: &[&str]| with.iter().any(|w| from.starts_with(w));
    if at == 0 {
        return begins(&["kn", "wr", "gn", "ps", "hour", "hono", "hones"]);
    }
    from == "b" && before.ends_with('m')
        || begins(&["bt"]) && (before.ends_with("de") || before.ends_with("dou") || before == "su")
        || from == "n" && before.ends_with('m')
        || from == "gn" || begins(&["gned", "gner"])
        || (from == "ld" || begins(&["ldn"])) && ["cou", "wou", "shou"].contains(&before)
        || begins(&["lk", "lf"]) && before.ends_with('a') && at > 1
        || (from == "ten" || begins(&["tene", "teni", "tle"])) && before.ends_with('s')
        || begins(&["ce", "ci"]) && before.ends_with('s')
        || begins(&["ue"]) && before.ends_with('g') && before != "arg"
        || begins(&["ui"]) && ["g", "disg"].contains(&before)
        || begins(&["h"]) && (before.ends_with('w') || before == "r")
}

/// The parts of a word as they are said, roughly: consonants that sound alike are written alike, and vowels that stand
/// together are one part.
fn said(word: &str) -> Vec<String> {
    const ALIKE: &[(&str, &str)] = &[
        ("ought", "ort"), ("aught", "ort"), ("tion", "shn"), ("sion", "shn"), ("cian", "shn"), ("cious", "shus"), ("tious", "shus"),
        ("ough", "of"), ("augh", "af"), ("eigh", "ay"), ("igh", "y"), ("dge", "j"), ("tch", "ch"), ("ph", "f"), ("ck", "k"), ("qu", "kw"),
        ("x", "ks"), ("wh", "w"), ("ce", "se"), ("ci", "si"), ("cy", "sy"), ("sch", "sk"), ("chr", "kr"), ("z", "s"),
    ];
    let mut text = ALIKE.iter().fold(word.to_string(), |text, (from, to)| text.replace(from, to));
    for (from, to) in [("kn", "n"), ("wr", "r"), ("gn", "n")] {
        if let Some(rest) = text.strip_prefix(from) {
            text = format!("{to}{rest}");
        }
    }
    if text.ends_with("mb") {
        text.pop();
    }
    let mut text: Vec<char> = text.chars().collect();
    if text.len() > 3 && text.ends_with(&['e']) && !vowel(text[text.len() - 2]) {
        text.pop();
    }
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let (from, first) = (i, text[i]);
        i += 1;
        if vowel(first) {
            while i < text.len() && vowel(text[i]) {
                i += 1;
            }
            out.push(text[from..i].iter().collect());
            continue;
        }
        // Said once, also when it is written twice.
        while i < text.len() && text[i] == first {
            i += 1;
        }
        let one = if first == 'c' && text.get(i) != Some(&'h') { 'k' } else { first };
        // An r after a vowel is a part of how that sounds: "thort".
        match out.last_mut() {
            Some(last) if one == 'r' && !text.get(i).is_some_and(|c| vowel(*c)) && last.starts_with(vowel) => last.push('r'),
            _ => out.push(one.to_string()),
        }
    }
    out
}

/// Whether two vowels, or two that stand together, can be said alike.
fn alike(a: &str, b: &str, weak: bool) -> bool {
    const GROUPS: &[&str] = &[
        "a ai ay ei ey ea", "e ea ie ai", "ee ea e ie ei i ey y eo", "oo ou u ew ue ui o eu oe", "o oa ow oe ou au a eau", "i y ie ye uy ei",
        "u o ou oo", "u ew ue eu iu you yu", "er ir ur ear", "or oar our oor aur", "air ear eir are", "eer ear ier eir",
    ];
    let both = |group: &str| [a, b].iter().all(|x| group.split(' ').any(|g| g == *x));
    a == b || weak && a.len() == 1 && b.len() == 1 || weak && both("er or ar ur ir our a") || GROUPS.iter().any(|g| both(g))
}

fn sounds_alike(a: &str, b: &str) -> bool {
    let (x, y) = (said(a), said(b));
    if x.len() != y.len() || x.is_empty() {
        return false;
    }
    let mut vowels = 0;
    for (i, (p, q)) in x.iter().zip(&y).enumerate() {
        let first = p.starts_with(vowel);
        if first != q.starts_with(vowel) {
            return false;
        }
        if !first {
            if p != q {
                return false;
            }
            continue;
        }
        // Away from the beginning a short vowel is hardly heard, before some letters: "definate".
        let weak = vowels > 0 && x.get(i + 1).is_none_or(|next| ["r", "l", "n", "m", "t"].contains(&&next[..]));
        if !alike(p, q, weak) {
            return false;
        }
        vowels += 1;
    }
    true
}

/// What happens to a word where an ending is put on: running, making, happiness.
fn ending(old: &str, new: &str) -> Option<Cause> {
    for end in ["ing", "ed", "er", "est", "able", "ous", "y", "ness", "ful", "ly", "es", "less"] {
        let (Some(wrong), Some(stem)) = (old.strip_suffix(end), new.strip_suffix(end)) else { continue };
        if wrong.len() < 2 || stem.len() < 2 {
            continue;
        }
        let (at, last) = (stem.len() - 1, stem.chars().last()?);
        let (open, sounded) = (end.starts_with(vowel), vowel(last));
        if open && end != "es" && !sounded && wrong == format!("{stem}e") {
            return because(format!("Drop the e before -{end}"), vec![]);
        }
        if last == 'i' && wrong == format!("{}y", &stem[..at]) {
            return because(format!("y becomes i before -{end}"), vec![at]);
        }
        if open && !sounded && wrong.ends_with(last) && stem == format!("{wrong}{last}") {
            return because(format!("Double the {last} before -{end}"), vec![at - 1, at]);
        }
    }
    None
}

/// What went wrong in the letters of `was`, when `right` was meant.
pub fn cause(was: &str, right: &str) -> Option<Cause> {
    let (a, b) = (small(was), small(right));
    if a.is_empty() || b.is_empty() || a.len() > 40 || b.len() > 40 {
        return None;
    }
    let (old, new): (String, String) = (a.iter().collect(), b.iter().collect());
    let without = |text: &str, signs: &[char]| text.replace(signs, "");
    if old == new {
        let other: Vec<usize> = was.chars().zip(right.chars()).enumerate().filter(|(_, (x, y))| x != y).map(|(i, _)| i).collect();
        let mark = other.iter().all(|i| matches!(right.chars().nth(*i), Some('\'' | '’')));
        return because(if was == right { "Spelling" } else if mark { "Apostrophe" } else { "Capital letter" }, other);
    }
    if without(&old, &[' ', '-']) == new {
        return because("One word", vec![]);
    }
    if without(&new, &[' ']) == old {
        return because("Two words", vec![]);
    }
    if without(&new, &['\'']) == without(&old, &['\'']) {
        return because("Apostrophe", added(&a, &b));
    }
    if !old.is_ascii() || !new.is_ascii() {
        return None;
    }
    if let Some(cause) = ending(&old, &new) {
        return Some(cause);
    }
    if new.contains("ph") && new.replace("ph", "f") == old {
        return because("The f sound is written ph", added(&a, &b));
    }
    // Only these letters are different: from p on, up to q from the end.
    let p = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let q = a[p..].iter().rev().zip(b[p..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (gone, come) = (&a[p..a.len() - q], &b[p..b.len() - q]);
    match (gone, come) {
        ([x, y], [u, v]) if x == v && y == u => return because("Two letters swapped", vec![p, p + 1]),
        ([], [letter]) if p > 0 && b[p - 1] == *letter => return because(format!("Double {letter}"), vec![p - 1, p]),
        ([], [letter]) => return because(format!("{} {letter}", if silent(&new, p) { "Silent" } else { "Missing" }), vec![p]),
        ([extra], []) if p > 0 && a[p - 1] == *extra => return because(format!("Only one {extra}"), vec![p - 1]),
        ([extra], []) => return because(format!("One {extra} too many"), vec![]),
        ([wrong], [letter]) if ["bd", "db", "pq", "qp"].contains(&&format!("{wrong}{letter}")[..]) => return because(format!("{wrong} and {letter} mixed up"), vec![p]),
        ([wrong], [letter]) => return because(format!("{letter}, not {wrong}"), vec![p]),
        _ => {}
    }
    let lit = added(&a, &b);
    if sounds_alike(&old, &new) {
        return because("Written as it sounds", lit);
    }
    if lit.len() + a.len() == b.len() && lit.len() <= 3 {
        return because(if lit.len() == 2 { "Two letters missing" } else { "Letters missing" }, lit);
    }
    // Much is different: then the letters say nothing.
    because("Spelling", if lit.len() * 3 <= b.len() { lit } else { vec![] })
}

/// What several words can have in common, and is worth remembering: "Double the letter". Nothing for a slip of the hand.
fn lesson(why: &str) -> Option<&'static str> {
    Some(match why {
        _ if why.starts_with("Double the ") => "Double the letter",
        _ if why.starts_with("Double ") => "Two of the same",
        _ if why.starts_with("Drop the e") => "Drop the e",
        _ if why.starts_with("y becomes i") => "y becomes i",
        _ if why.starts_with("Silent ") => "Silent letters",
        _ if why.ends_with(" is written ph") => "The f sound is written ph",
        _ => return None,
    })
}

/// A pattern, and the words that follow it with the letters it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lesson {
    pub name: &'static str,
    pub words: Vec<(String, Vec<usize>)>,
}

/// What is worth remembering of the words that were put right, each as it was and as it is: the patterns that more than
/// one of them follows. One slip is no pattern.
pub fn learnt<'a>(put_right: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<Lesson> {
    let mut all: Vec<Lesson> = Vec::new();
    for (was, right) in put_right {
        let word: String = small(right.trim()).into_iter().collect();
        let Some(cause) = cause(was.trim(), &word) else { continue };
        let Some(name) = lesson(&cause.why) else { continue };
        if all.iter().any(|l| l.words.iter().any(|(known, _)| *known == word)) {
            continue;
        }
        match all.iter_mut().find(|l| l.name == name) {
            Some(known) => known.words.push((word, cause.lit)),
            None => all.push(Lesson { name, words: vec![(word, cause.lit)] }),
        }
    }
    all.retain(|l| l.words.len() > 1);
    all
}

/// Why a word that was found is wrong, if it is clear which one was meant.
pub fn of(text: &str, found: &Found) -> Option<Cause> {
    if found.kind != Kind::Spelling || !(found.sure || found.offers.len() == 1) {
        return None;
    }
    let was: String = text.chars().skip(found.start).take(found.end - found.start).collect();
    let right = found.offers.first()?;
    // The question mark that comes with it is no letter of it.
    cause(&was, if was.ends_with('?') { right } else { right.trim_end_matches('?') })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_is_shown_when_two_words_follow_it() {
        let all = learnt([("runing", "running"), ("stoped", "stopped"), ("nife", "knife"), ("Runing", "Running")]);
        assert_eq!(all, [Lesson { name: "Double the letter", words: vec![("running".into(), vec![2, 3]), ("stopped".into(), vec![3, 4])] }]);
        assert!(learnt([("teh", "the"), ("hte", "the")]).is_empty());
    }

    fn why(was: &str, right: &str) -> String {
        let lit = |c: &Cause| c.lit.iter().filter_map(|at| right.chars().nth(*at)).collect::<String>();
        cause(was, right).map_or(String::new(), |c| format!("{}:{}", c.why, lit(&c)))
    }

    /// The same as in Penpal's own test.
    #[test]
    fn a_misspelling_has_a_reason_and_the_letters_it_is_about() {
        for (was, right, says) in [
            ("freind", "friend", "Two letters swapped:ie"),
            ("abuot", "about", "Two letters swapped:ou"),
            ("ned", "need", "Double e:ee"),
            ("tomorow", "tomorrow", "Double r:rr"),
            ("verry", "very", "Only one r:r"),
            ("nife", "knife", "Silent k:k"),
            ("runing", "running", "Double the n before -ing:nn"),
            ("stoped", "stopped", "Double the p before -ed:pp"),
            ("makeing", "making", "Drop the e before -ing:"),
            ("happyness", "happiness", "y becomes i before -ness:i"),
            ("tryed", "tried", "y becomes i before -ed:i"),
            ("shoud", "should", "Silent l:l"),
            ("shoul", "should", "Missing d:d"),
            ("frend", "friend", "Missing i:i"),
            ("bog", "dog", "b and d mixed up:d"),
            ("seperate", "separate", "a, not e:a"),
            ("becos", "because", "Written as it sounds:aue"),
            ("thort", "thought", "Written as it sounds:ugh"),
            ("fotograf", "photograph", "The f sound is written ph:phph"),
            ("Freind", "Friend", "Two letters swapped:ie"),
            ("dont", "don't", "Apostrophe:'"),
            ("monday", "Monday", "Capital letter:M"),
            ("iphone", "iPhone", "Capital letter:P"),
            ("THe", "The", "Capital letter:h"),
            ("alot", "a lot", "Two words:"),
            ("definately", "definitely", "i, not a:i"),
            ("nesesary", "necessary", "Written as it sounds:cs"),
            ("blorfy", "bloody", "Spelling:od"),
        ] {
            assert_eq!(why(was, right), says, "{was} {right}");
        }
        assert!(why("cat’s", "cat's").starts_with("Apostrophe"));
        for pair in ["oney honey", "otain obtain", "shouder shoulder", "peraps perhaps", "arge argue", "manet magnet", "exisence existence", "consisent consistent", "pengin penguin"] {
            let (was, right) = pair.split_once(' ').unwrap();
            assert!(why(was, right).starts_with("Missing"), "{pair}");
        }
        for pair in ["onest honest", "det debt", "gess guess", "leage league", "lisen listen", "wen when", "ryme rhyme", "wak walk", "forein foreign", "gide guide"] {
            let (was, right) = pair.split_once(' ').unwrap();
            assert!(why(was, right).starts_with("Silent"), "{pair}");
        }
        for pair in ["sharp shape", "they there", "consaption conception", "learf laugh", "larcer leisure"] {
            let (was, right) = pair.split_once(' ').unwrap();
            assert!(!why(was, right).contains("sounds"), "{pair}");
        }
    }
}
