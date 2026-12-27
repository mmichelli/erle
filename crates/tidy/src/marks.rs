//! Marks and capitals between the words that are left. A word's letters are never touched.

use crate::{bare, ends, Said};
use serde::Deserialize;

#[derive(Clone, Deserialize)]
pub struct Weights {
    weight: Vec<Vec<f32>>,
    bias: Vec<f32>,
}

pub struct Marks {
    weights: Weights,
    mark: f64,
    case: f64,
}

/// What the model can want, of which only the first five are listened to: it may also ask for an
/// exclamation mark, a new line or a list, and how a text is laid out is for whoever wrote it.
const MARKS: [Option<&str>; 5] = [None, Some(""), Some(","), Some("."), Some("?")];
const ALL: usize = 9;
const LEFT: usize = 64;
/// How likely a mark has to be to stand where only an "um" went.
const SURE: f64 = 0.9;

impl Marks {
    pub fn new(weights: Weights, mark: f64, case: f64) -> Result<Marks, String> {
        if weights.bias.len() != ALL || weights.weight.len() != ALL || weights.weight.iter().any(|w| w.len() != 2 * LEFT + 3) {
            return Err("the numbers for the marks are of another size".into());
        }
        Ok(Marks { weights, mark, case })
    }

    /// `all`: marks may come between any two words, and not only where some went.
    pub fn write(&self, words: &[&str], said: &[Said], out: &[bool], english: &[bool], all: bool) -> String {
        let kept: Vec<usize> = (0..words.len()).filter(|&i| !out[i]).collect();
        let mut text = String::new();
        let (mut new, mut ours, mut last) = (true, false, None);
        for (n, &at) in kept.iter().enumerate() {
            let next = kept.get(n + 1).copied();
            if n > 0 {
                text.push(' ');
            }
            if !english[at] {
                text.push_str(words[at]);
                (new, ours, last) = (ends(words[at]), false, Some(at));
                continue;
            }
            let between = at + 1..next.unwrap_or(words.len());
            let mut word = self.capital(words[at], &said[at], new);
            // A capital that stood on a word that went belongs to the word that now begins. And
            // after a full stop that was put in here, a sentence begins.
            let mut gone = last.map_or(0, |l: usize| l + 1)..at;
            if new && (ours || gone.any(|g| words[g].starts_with(char::is_uppercase))) && !odd(&word) {
                word = first(&word, true);
            }
            let mark = if all || !between.is_empty() { self.mark(words, said, at, next, &between) } else { None };
            let bald = word.trim_end_matches([',', '.', '?', '!', ';', ':']).len();
            // The mark that ended the text went with the word it stood on.
            let end = words[between].iter().rev().find(|w| next.is_none() && ends(w)).and_then(|w| w.trim_end_matches(|c| !matches!(c, '.' | '?' | '!')).chars().last());
            match (mark, end) {
                (None | Some("" | ","), Some(end)) if !ends(&word) => {
                    word.truncate(bald);
                    word.push(end);
                }
                (Some(mark), _) => word.replace_range(bald.., mark),
                _ => {}
            }
            new = ends(&word);
            ours = new && mark.is_some();
            last = Some(at);
            text.push_str(&word);
        }
        text
    }

    fn mark(&self, words: &[&str], said: &[Said], at: usize, next: Option<usize>, between: &std::ops::Range<usize>) -> Option<&'static str> {
        let word = words[at];
        let (seam, has) = (!between.is_empty(), word.ends_with([',', '.', '?', '!', ';', ':']));
        // Marks the recogniser heard stay as they are, unless words went beside them.
        if has && !seam || odd(word) {
            return None;
        }
        if joins(word) && next.is_some() {
            // "with, um, a friend": the pause went with the "um".
            return if word.ends_with(',') { Some("") } else { None };
        }
        let one = |yes: bool| if yes { 1.0 } else { 0.0 };
        let right = next.map_or(vec![0.0; LEFT], |n| said[n].right.clone());
        let sees: Vec<f32> = said[at].left.iter().chain(&right).copied().chain([one(seam), one(word.ends_with(',')), one(words[between.clone()].iter().any(|w| ends(w)))]).collect();
        let scores: Vec<f32> = (0..ALL)
            .map(|m| {
                let may = m == 0 || if seam { true } else { (2..=4).contains(&m) };
                if may { self.weights.bias[m] + self.weights.weight[m].iter().zip(&sees).map(|(w, x)| w * x).sum::<f32>() } else { f32::NEG_INFINITY }
            })
            .collect();
        // Where words went, the mark that was there says little, so the likeliest one is taken.
        let um = |w: &str| matches!(&bare(w)[..], "um" | "uh" | "er" | "erm" | "ah" | "hmm");
        if word.ends_with(',') && words[between.clone()].iter().all(|w| um(w)) && !matches!(sure(&scores, SURE), 2..=4) {
            // "going, um, to say it": the pause went with the "um" here too.
            return Some("");
        }
        MARKS.get(sure(&scores, if seam && has { 0.0 } else { self.mark })).copied().flatten()
    }

    fn capital(&self, word: &str, said: &Said, new: bool) -> String {
        if odd(word) {
            return word.to_string();
        }
        if matches!(&bare(word)[..], "i" | "i'm" | "i'll" | "i've" | "i'd") {
            return first(word, true);
        }
        match sure(&said.case, self.case) {
            1 if new => first(word, true),
            2 if !new => first(word, false),
            _ => word.to_string(),
        }
    }
}

/// A word that leans on the next one, so nothing comes between them.
fn joins(word: &str) -> bool {
    matches!(
        &bare(word)[..],
        "the" | "a" | "an" | "and" | "or" | "but" | "my" | "our" | "your" | "their" | "its" | "because" | "if" | "of" | "to" | "with" | "for" | "from" | "in" | "on" | "at" | "by" | "as" | "than"
            | "i" | "we" | "they" | "is" | "was" | "are" | "were" | "be" | "have" | "had" | "i'm" | "we're" | "they're" | "i've" | "we've"
    )
}

/// An address, a file, a name written its own way: nothing a mark or a capital improves.
fn odd(word: &str) -> bool {
    let word = word.trim_end_matches([',', '.', '?', '!', ';', ':']);
    word.contains(['@', '/', '\\', '_', '.', '`']) || word.chars().zip(word.chars().skip(1)).any(|(a, b)| a.is_lowercase() && b.is_uppercase())
}

fn first(word: &str, up: bool) -> String {
    let mut rest = word.chars();
    match rest.next() {
        Some(c) if up => c.to_uppercase().chain(rest).collect(),
        Some(c) => c.to_lowercase().chain(rest).collect(),
        None => String::new(),
    }
}

/// The one that stands out, if it has this much of the whole. The first of them is "leave it".
fn sure(scores: &[f32], enough: f64) -> usize {
    let top = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let all: f64 = scores.iter().map(|s| f64::from(s - top).exp()).sum();
    if 1.0 / all >= enough { scores.iter().position(|s| *s == top).unwrap_or(0) } else { 0 }
}
