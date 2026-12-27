//! What is not left out, however sure the model is. An "um" too many costs little. A "not" too few
//! turns a sentence round, and nobody sees that it is gone.

use crate::path::{FILLER, KEEP, RESTART, WRONG};
use crate::{bare, ends};

/// Which words are left out, from what each one is said to be.
pub fn hold(words: &[&str], path: &[usize]) -> Vec<bool> {
    let mut out: Vec<bool> = path.iter().map(|&p| p != KEEP).collect();
    let mut from = 0;
    while from < words.len() {
        if !out[from] {
            from += 1;
            continue;
        }
        // An "um" beside a restart is judged by itself, so that neither holds the other back.
        let kind = |p: usize| if p == KEEP { 0 } else if FILLER.contains(&p) { 1 } else if RESTART.contains(&p) { 2 } else { 3 };
        let to = (from..words.len()).find(|&i| kind(path[i]) != kind(path[from])).unwrap_or(words.len());
        let next: Vec<&str> = (to..words.len()).filter(|&i| path[i] == KEEP).map(|i| words[i]).collect();
        let before = (0..from).rev().find(|&i| !out[i]).map(|i| words[i]);
        let these = &words[from..to];
        let stays = match kind(path[from]) {
            1 => {
                fillers(before, these, next.first().copied(), &mut out[from..to]);
                false
            }
            2 => !again(these, &next) && matters(these) || pointing(before, these) || on_and_on(before, these, next.first().copied()),
            _ => {
                let wrong = (from..to).take_while(|&i| WRONG.contains(&path[i])).count();
                !replaced(&these[..wrong], &next) || answered(&these[..wrong], &these[wrong..])
            }
        };
        // A sentence that ended was a sentence, unless it is said again.
        let over = before.is_some_and(|b| !ends(b)) && kind(path[from]) != 1 && these.iter().any(|w| ends(w)) && !again(these, &next);
        if stays || over {
            out[from..to].fill(false);
        }
        from = to;
    }
    if out.iter().all(|o| *o) {
        out.fill(false);
    }
    out
}

fn no(word: &str) -> bool {
    let w = bare(word);
    matches!(&w[..], "no" | "not" | "never" | "none" | "nothing" | "nobody" | "cannot" | "neither" | "nor" | "without") || w.ends_with("n't")
}

fn figure(word: &str) -> bool {
    word.chars().any(char::is_numeric)
}

/// Whether leaving these out could change what is said.
fn matters(words: &[&str]) -> bool {
    words.iter().any(|w| no(w) || figure(w))
}

/// Whether the same words come straight after, once or more than once in between.
fn again(words: &[&str], next: &[&str]) -> bool {
    let same = |a: &[&str], b: &[&str]| a.iter().map(|w| bare(w)).eq(b.iter().map(|w| bare(w)));
    let lone = |n: usize| n == 1 && no(words[0]);
    (1..=words.len()).any(|n| words.len().is_multiple_of(n) && n <= next.len() && !lone(n) && words.chunks(n).all(|c| same(c, &next[..n])))
}

/// "for years and years", "over and over".
fn on_and_on(before: Option<&str>, words: &[&str], next: Option<&str>) -> bool {
    let same = |a: Option<&str>, b: &str| a.is_some_and(|a| bare(a) == bare(b));
    match words {
        [and, word] if bare(and) == "and" => same(before, word),
        [word, and] if bare(and) == "and" => same(next, word),
        _ => false,
    }
}

/// "drop it, it works": the first "it" is dropped, the second one works.
fn pointing(before: Option<&str>, words: &[&str]) -> bool {
    before.is_some() && words.len() == 1 && words[0].ends_with(',') && matches!(&bare(words[0])[..], "it" | "that" | "this" | "you")
}

/// Words that are fillers in one sentence and the sentence itself in another, one filler at a time.
fn fillers(before: Option<&str>, words: &[&str], next: Option<&str>, out: &mut [bool]) {
    let said: Vec<String> = words.iter().map(|w| bare(w)).collect();
    let mut at = 0;
    while at < words.len() {
        let two = at + 1 < words.len() && matches!((&said[at][..], &said[at + 1][..]), ("i", "mean") | ("you", "know") | ("kind" | "sort", "of"));
        let to = at + 1 + usize::from(two);
        // An "um" is a pause, as a comma is.
        let um = |w: &str| matches!(w, "um" | "uh" | "erm" | "er" | "ah" | "hmm");
        let (left, right) = (if at == 0 { before } else { Some(words[at - 1]) }, words.get(to).copied().or(next));
        let (was, comes) = (left.map(bare).unwrap_or_default(), right.map(bare).unwrap_or_default());
        let paused = left.is_none_or(|w| w.ends_with(',') || ends(w)) || um(&was);
        let pauses = right.is_none() || words[to - 1].ends_with(',') || um(&comes);
        let meant = match &said[at][..] {
            // "I mean what I say", "you know the one".
            "i" | "you" if two => {
                !(paused && pauses)
                    && (matches!(&was[..], "when" | "whenever" | "what" | "whatever" | "if" | "as" | "do" | "did" | "that")
                        || matches!(&comes[..], "what" | "how" | "why" | "who" | "where" | "when" | "which" | "that" | "if" | "the" | "this" | "it" | "him" | "her" | "them"))
            }
            // "hard work, like digging", "we really like it". It has to stand all alone to be nothing.
            "like" => !(paused && pauses),
            "kind" | "sort" if two => matches!(&was[..], "a" | "the" | "this" | "that" | "what" | "some" | "any"),
            // An answer.
            "uh-huh" | "mm-hmm" | "mm-hm" | "uh-uh" => true,
            _ => matters(&words[at..to]),
        };
        if meant {
            out[at..to].fill(false);
        }
        at = to;
    }
}

/// "I'd say no, listen": that "no" takes nothing back.
fn answered(wrong: &[&str], back: &[&str]) -> bool {
    let said = wrong.last().is_some_and(|w| matches!(&bare(w)[..], "say" | "says" | "said" | "saying" | "oh" | "like"));
    said && back.iter().all(|w| no(w))
}

/// "not March, sorry, April" loses its "not" unless what comes instead has one, and a figure is
/// only given up for a figure.
fn replaced(wrong: &[&str], next: &[&str]) -> bool {
    let near = &next[..next.len().min(wrong.len() + 1)];
    !near.is_empty() && (!wrong.iter().any(|w| no(w)) || near.iter().any(|w| no(w))) && (!wrong.iter().any(|w| figure(w)) || near.iter().any(|w| figure(w)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `um/f`: a filler. `/r`: a restart. `/w`: wrong. `/c`: what says so.
    fn held(line: &str) -> String {
        let (mut words, mut path) = (Vec::new(), Vec::new());
        for word in line.split(' ') {
            let (w, p) = word.split_once('/').map_or((word, 0), |(w, k)| (w, match k { "f" => 3, "r" => 7, "w" => 11, _ => 13 }));
            words.push(w);
            path.push(p);
        }
        words.iter().zip(hold(&words, &path)).filter(|(_, out)| !out).map(|(w, _)| *w).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn ums_restarts_and_corrections_go() {
        assert_eq!(held("um/f the/r the lira"), "the lira");
        assert_eq!(held("on Tuesday/w sorry/c Wednesday"), "on Wednesday");
        assert_eq!(held("two/w no/c three people"), "three people");
        assert_eq!(held("I/r think/r I/r think/r I think so"), "I think so");
    }

    #[test]
    fn a_no_stays() {
        assert_eq!(held("we should not/f go"), "we should not go");
        assert_eq!(held("we won't/r we will go"), "we won't we will go");
        assert_eq!(held("no/r no that's wrong"), "no no that's wrong");
        assert_eq!(held("not/w March/w sorry/c April"), "not March sorry April");
        assert_eq!(held("I/r don't/r I don't know"), "I don't know");
    }

    #[test]
    fn a_figure_stays_unless_another_takes_its_place() {
        assert_eq!(held("about 15/r of them"), "about 15 of them");
        assert_eq!(held("at 15/w sorry/c soon"), "at 15 sorry soon");
        assert_eq!(held("at 15/w sorry/c 50"), "at 50");
    }

    #[test]
    fn words_that_mean_something_stay() {
        assert_eq!(held("You/f know/f the one"), "You know the one");
        assert_eq!(held("Nobody knows yet you/f know/f"), "Nobody knows yet");
        assert_eq!(held("I/f mean/f what I say"), "I mean what I say");
        assert_eq!(held("we really like/f it"), "we really like it");
        assert_eq!(held("it is, like,/f huge"), "it is, huge");
        assert_eq!(held("hard work, like/f digging"), "hard work, like digging");
        assert_eq!(held("work, um/f like/f digging"), "work, like digging");
        assert_eq!(held("I'd say/w no,/c listen"), "I'd say no, listen");
        assert_eq!(held("so uh-huh,/f yes"), "so uh-huh, yes");
        assert_eq!(held("for years/r and/r years"), "for years and years");
        assert_eq!(held("for years and/r years/r now"), "for years and years now");
        assert_eq!(held("and/r um/f and years"), "and years");
        assert_eq!(held("drop it,/r it works"), "drop it, it works");
    }

    #[test]
    fn a_sentence_that_ended_stays() {
        assert_eq!(held("we should wait/w here./w sorry/c yes"), "we should wait here. sorry yes");
    }

    #[test]
    fn something_is_always_left() {
        assert_eq!(held("um/f uh/f"), "um uh");
    }
}
