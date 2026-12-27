//! Which sentences are English. The checker knows no other language: to it every word of
//! Norwegian is English spelled wrong. So a sentence that is not English is not checked.

/// Small words English cannot do without.
const ENGLISH: &str = " a an the and or but if so because of to in on at by with from into about than as this that these those it its it's \
    he she we you they them his her our your their my me us i i'm is are was were be been am have has had do does did don't will would can could should may \
    might must not no yes there here what when where which who why how just like very now one two all some any more most out up down after before \
    think know want need get got go going went come came say said see look good well thanks please hello ";
/// Small words of Norwegian, Danish and Swedish that are not English ones too.
const NORDIC: &str = " og ikke jeg det er på til som av vi du et har med hva så meg deg han hun ble blir skal kan vil må noe noen eller også fra nå bare når da \
    der hvor hvem hvorfor ja nei oss dere dem ditt sitt være vært hadde ville kunne skulle etter før mer mye veldig litt denne dette disse seg selv enn \
    nok kanskje gjør gjøre går gå kommer sier tror vet hei takk hilsen inte jag och är att ikkje eg ein ";

/// The sentences of `text` that are not English, as places in letters. `known` is whether the
/// dictionary has a word.
pub fn others(text: &[char], known: impl Fn(&[char]) -> bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut from = 0;
    for at in 0..=text.len() {
        let over = at == text.len() || text[at] == '\n' || (text[at].is_whitespace() && at > 0 && matches!(text[at - 1], '.' | '!' | '?' | '…' | ':'));
        if over {
            if !english(&text[from..at], &known) {
                out.push((from, at));
            }
            from = at;
        }
    }
    out
}

fn english(sentence: &[char], known: impl Fn(&[char]) -> bool) -> bool {
    let words: Vec<&[char]> = sentence.split(|c| !(c.is_alphabetic() || matches!(c, '\'' | '’'))).filter(|w| w.iter().any(|c| c.is_alphabetic())).collect();
    let (mut here, mut nordic, mut unknown) = (0, 0, 0);
    for word in &words {
        let small = format!(" {} ", word.iter().collect::<String>().to_lowercase().replace('’', "'"));
        here += usize::from(ENGLISH.contains(&small));
        nordic += usize::from(NORDIC.contains(&small));
        unknown += usize::from(!known(word));
    }
    // With no small word of either, four words or more that are mostly in no dictionary.
    nordic <= here && (here > 0 || words.len() < 4 || unknown * 2 <= words.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is(sentence: &str, wrong: &[&str]) -> bool {
        let text: Vec<char> = sentence.chars().collect();
        others(&text, |w| !wrong.contains(&w.iter().collect::<String>().as_str())).is_empty()
    }

    #[test]
    fn a_sentence_in_another_language_is_known() {
        for other in ["Hei Kari!", "Vi må snakke om prisene før april.", "Er du hjemme i morgen?", "Takk for sist.", "Jag kommer inte.", "Det er helt greit for meg"] {
            assert!(!is(other, &[]), "{other}");
        }
        assert!(!is("Morgen gehen wir schwimmen.", &["gehen", "wir", "schwimmen"]));
    }

    #[test]
    fn english_with_a_name_or_a_slip_in_it_is_english() {
        for this in ["I talked to Bjørn on Tuesday.", "Tell Åse the boat is late.", "Hello Kari!", "Thanks.", "Er, I think so.", "Ingrid says hei to you.", "", "  "] {
            assert!(is(this, &["Bjørn", "Åse", "Kari", "Ingrid"]), "{this}");
        }
        assert!(is("Hapy birtday tu yuo", &["Hapy"]) && is("Teh lira dropd", &["Teh", "dropd"]));
    }

    #[test]
    fn each_sentence_is_judged_by_itself() {
        let text: Vec<char> = "We are late. Vi er seine. So call them.\nHvor er du?".chars().collect();
        let said: Vec<String> = others(&text, |_| true).into_iter().map(|(a, b)| text[a..b].iter().collect::<String>().trim().to_string()).collect();
        assert_eq!(said, ["Vi er seine.", "Hvor er du?"]);
    }
}
