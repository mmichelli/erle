//! Which sentences are English. The model knows no other language: to it the Norwegian "er" is a
//! pause and "i" is a name for oneself. So a sentence that is not English is left as it was heard.

use crate::{bare, ends};

const ENGLISH: &str = " a an the and or but if so because of to in on at by with from into about than as this that these those it its \
    he she we you they them his her our your their my me us i is are was were be been am have has had do does did will would can could should may might must \
    not no yes there here what when where which who why how just like very really then now one two all some any more most out up down over after before \
    think know want need get got go going went come came say said tell make made see look good well right okay let sorry wait actually ask call send ";
const NORWEGIAN: &str = " og ikke jeg det er på til som av å vi du den et en har med men hva så de meg deg han hun var ble blir skal kan vil må om noe noen eller også fra \
    nå bare når da her der hvor hvem hvorfor ja nei jo oss dere dem min mitt mine din ditt sin sitt være vært hadde ville kunne skulle etter før mer mye veldig litt \
    denne dette disse seg selv enn nok kanskje gjør gjøre går gå kommer sa sier tror vet i ";

/// For every word, whether it stands in an English sentence.
pub fn english(words: &[&str]) -> Vec<bool> {
    words.split_inclusive(|w| ends(w)).flat_map(|sentence| std::iter::repeat_n(is_english(sentence), sentence.len())).collect()
}

fn is_english(sentence: &[&str]) -> bool {
    let words: Vec<String> = sentence.iter().map(|w| bare(w)).collect();
    let among = |list: &str| words.iter().filter(|w| !w.is_empty() && list.contains(&format!(" {} ", w.split('\'').next().unwrap_or("")))).count();
    let (here, there) = (among(ENGLISH), among(NORWEGIAN) + words.iter().filter(|w| w.contains(['æ', 'ø', 'å'])).count());
    // Four words with not one small English one among them are something else.
    here >= there && (here > 0 || words.len() < 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_that_is_not_english_is_known() {
        for other in ["er du hjemme i morgen", "Det er er litt rart.", "Vi må snakke om prisene før april.", "Er du der?", "Ich glaube er kommt morgen nicht."] {
            assert!(!is_english(&other.split(' ').collect::<Vec<_>>()), "{other}");
        }
        for this in ["um so the the lira dropped", "Er, I think so.", "Um.", "Um, Oslo.", "I talked to Bjørn, er, on Tuesday.", "Don't tell Åse yet.", "we should we should go", "i was i was there"] {
            assert!(is_english(&this.split(' ').collect::<Vec<_>>()), "{this}");
        }
    }

    #[test]
    fn each_sentence_is_judged_by_itself() {
        assert_eq!(english(&["Er", "du", "der?", "I", "think", "so."]), [false, false, false, true, true, true]);
    }
}
