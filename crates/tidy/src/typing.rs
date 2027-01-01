//! What was typed wrong, and the word that was meant.
//!
//! A second small model, for typing. For every word it says that it is right, or which word was
//! meant. It is believed only when that word is spelt or sounds nearly like the one that stands
//! there, so it can put a word right and never swap it for a better one.
//!
//! It is one pass over a line, so it is quick enough for a phone. The weights are kept in four
//! bits each, and opened up when it is loaded.
//!
//! There are two kinds of it, told apart by the version in `words.json`. The first says which word
//! was meant, and is here. The second says more, and is in `mending`.

use crate::commas::Commas;
use crate::mending::Mending;
use crate::pieces::Pieces;
use crate::whole::{Ready, TimesWhole, Whole};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use tract_linalg::multithread::{multithread_tract_scope, Executor};
use tract_onnx::pb::tensor_proto::DataType;
use tract_onnx::prelude::*;
use tract_onnx::tract_core::ops::konst::Const;
use tract_onnx::tract_core::optim::{Optimizer, OptimizerSession, TypedPass};
use tract_linalg::block_quant::{BlockQuantFact, BlockQuantStorage, Q4_0};
use tract_onnx::tract_core::ops::change_axes::InOut;
use tract_onnx::tract_hir::internal::{ensure, TractErrorContext};
use tract_onnx::tract_core::model::TypedModelPatch;
use tract_onnx::tract_core::ops::einsum::EinSum;
use tract_onnx::tract_hir::ops::source::Source;

/// The files the model is, in the folder `Typing::open` is given.
pub const FILES: [&str; 3] = [LAYERS, TABLE, WORDS];
pub(crate) const LAYERS: &str = "layers.onnx";
pub(crate) const TABLE: &str = "table.bin";
pub(crate) const WORDS: &str = "words.json";

/// The most pieces of words it reads at once.
pub(crate) const AT_ONCE: usize = 256;
/// Words put right can make the ones beside them clear, so a line is read again, this often.
pub(crate) const PASSES: usize = 3;
/// How many words the answers are weighed for at once.
const TOGETHER: usize = 8;
/// Fewer words than this are not worth another thread.
const LEAST_EACH: usize = 4;

/// How many threads read at once.
pub(crate) fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().min(4))
}

/// How much surer it has to be of its word than of the one that stands there, and how sure at
/// least. A word that exists is more likely to be meant.
const SURE: f32 = 0.5;
const SURE_OF_A_WORD: f32 = 0.85;
const LEAST: f32 = 0.2;

/// After one of these, or with one word between, "decided" is most likely "decide", so it does not
/// have to be as sure of that.
const SURE_OF_A_FORM: f32 = 0.1;
const HELPS: &[&str] = &[
    "to", "can", "can't", "cannot", "could", "couldn't", "will", "won't", "would", "wouldn't", "should", "shouldn't", "must", "might", "do", "don't", "does", "doesn't",
    "did", "didn't", "i'll", "you'll", "we'll", "they'll",
];

/// Two words written as one: how sure it has to be of both, the shortest it looks at, how many
/// words on each side it is read with, and how many ways are tried when a half is misspelt too.
const SURE_OF_TWO: f32 = 0.6;
const SHORTEST: usize = 5;
const BESIDE: usize = 20;
const MOST_WAYS: usize = 6;
/// The words of one letter or two.
const SMALL: &[&str] = &[
    "a", "i", "am", "an", "as", "at", "be", "by", "do", "go", "he", "hi", "if", "in", "is", "it", "me", "my", "no", "of", "oh", "ok", "on", "or", "so", "to", "up", "us", "we",
];

/// Never put in place of each other, however sure the model is: how some people speak, and words
/// that are not for it to change.
pub(crate) const SPOKEN: &[(&str, &str)] = &[
    ("me", "my"), ("them", "those"), ("come", "came"),
    ("done", "did"), ("seen", "saw"), ("gonna", "going"), ("cos", "because"), ("cause", "because"), ("gay", "gray"), ("gay", "grey"),
];

/// These go with who does it: "they were". Some people say "they was", so the writer is asked, and it is never changed
/// with all the others.
const AGREES: &[(&str, &str)] = &[
    ("was", "were"), ("is", "are"), ("has", "have"), ("do", "does"), ("dont", "doesnt"), ("isnt", "arent"), ("wasnt", "werent"), ("hasnt", "havent"),
];

/// Whether the one is the other for somebody else.
pub(crate) fn agrees(a: &str, b: &str) -> bool {
    let bald = |w: &str| w.replace(['\'', '’'], "");
    let (x, y) = (bald(a), bald(b));
    AGREES.iter().any(|&(p, q)| (x == p && y == q) || (x == q && y == p))
}

/// After a stop these are the end of a name, and not the next sentence.
const ENDINGS: &[&str] = &[
    "com", "org", "net", "no", "uk", "io", "app", "dev", "md", "py", "rs", "js", "ts", "json", "txt", "pdf", "doc", "docx", "toml", "kt", "sh", "html",
    "css", "zip", "png", "jpg", "service", "log", "lock", "env",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slip {
    /// What stands there is no word.
    Spelling,
    /// What stands there is no word, and which was meant is a guess.
    Guess,
    /// It is a word, and another was meant that is said alike.
    Alike,
    /// It is a word, and another was meant.
    Other,
    /// Two words written as one, or a stop where a space was meant.
    Space,
    /// An apostrophe.
    Mark,
    /// A comma that is missing after it.
    Comma,
    /// A comma that should not be there.
    NoComma,
    /// A question without its mark.
    Ask,
    /// A sentence that ends there, without a stop or with a comma.
    Stop,
    /// One word written as two.
    One,
    /// A small word that is missing.
    Missing,
    /// A word too many, most often the same one twice.
    Extra,
    /// The verb does not go with who does it.
    Agree,
    /// The word can be right, and another is likelier.
    Doubt,
    /// Nothing is wrong with it: a name, whatever a dictionary says.
    Name,
}

impl Slip {
    /// Whether it is put right with all the others at one tap, or the writer is asked. A word that
    /// goes, where a sentence ends, and "they was", are for the writer to say.
    pub fn sure(self) -> bool {
        !matches!(self, Slip::Guess | Slip::Extra | Slip::Stop | Slip::NoComma | Slip::Agree | Slip::Doubt | Slip::Name)
    }
}

/// One word to put right, counted in characters.
#[derive(Debug, Clone, PartialEq)]
pub struct Fix {
    pub start: usize,
    pub end: usize,
    pub to: String,
    pub slip: Slip,
    /// Other words it could nearly as well be, the likeliest first. Then the writer is asked which.
    pub or: Vec<String>,
}

impl Fix {
    /// Whether it is put right with all the others at one tap.
    pub fn sure(&self) -> bool {
        self.slip.sure() && self.or.is_empty()
    }
}

/// The model, of either kind.
pub struct Typing(Kind);

enum Kind {
    Meant(Box<Meant>),
    Mending(Box<Mending>),
}

struct Meant {
    pieces: Pieces,
    layers: Arc<TypedRunnableModel>,
    hands: Executor,
    wide: usize,
    /// What each piece is to the model, and what each word it can answer with is.
    table: Fours,
    /// The answers: "it is right" first, and then the words.
    answers: Vec<f32>,
    lean: Vec<f32>,
    words: Vec<String>,
    place: HashMap<String, usize>,
    alike: HashMap<String, HashSet<String>>,
    commas: Option<Commas>,
}

#[derive(Deserialize)]
struct Version {
    version: u32,
}

#[derive(Deserialize)]
struct File {
    wide: usize,
    rows: usize,
    /// The row of "it is right".
    keep: usize,
    /// Each word with its row in the table and what is added to its score.
    words: Vec<(String, usize, f32)>,
    keep_lean: f32,
    alike: HashMap<String, HashSet<String>>,
    pieces: serde_json::Value,
}

/// Rows of numbers in four bits, each row with a scale of its own.
pub(crate) struct Fours {
    bytes: Vec<u8>,
    scales: Vec<f32>,
    pub(crate) wide: usize,
}

impl Fours {
    pub(crate) fn read(file: Vec<u8>, rows: usize, wide: usize) -> Result<Fours, String> {
        if !wide.is_multiple_of(2) || file.len() != rows * (4 + wide / 2) {
            return Err(format!("{TABLE} is of another size"));
        }
        let (scales, bytes) = file.split_at(rows * 4);
        Ok(Fours { scales: scales.as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)).collect(), bytes: bytes.to_vec(), wide })
    }

    pub(crate) fn row(&self, at: usize) -> impl Iterator<Item = f32> + '_ {
        let long = self.wide / 2;
        let scale = self.scales[at];
        self.bytes[at * long..(at + 1) * long].iter().flat_map(move |b| halves(*b).map(|v| v * scale))
    }

    /// A row of the table times one that was made ready.
    pub(crate) fn times(&self, at: usize, ready: &Ready) -> f32 {
        let long = self.wide / 2;
        ready.times(&self.bytes[at * long..(at + 1) * long]) * self.scales[at]
    }
}

fn halves(byte: u8) -> [f32; 2] {
    [byte & 15, byte >> 4].map(|half| f32::from(half) - 8.0)
}

/// A line cut into pieces, with the first and the last piece of each word.
struct Line {
    ids: Vec<u32>,
    first: Vec<usize>,
    last: Vec<usize>,
}

/// A word of the line: the signs around it, and what stands between them.
struct Word<'a> {
    start: usize,
    end: usize,
    was: &'a str,
    now: String,
    /// It was made into two words, or is right for certain, and is not looked at again.
    done: bool,
}

impl Typing {
    pub fn open(folder: &Path) -> Result<Typing, String> {
        let read = |name: &str| std::fs::read(folder.join(name)).map_err(|e| format!("{name}: {e}"));
        Typing::of(&read(LAYERS)?, read(TABLE)?, &read(WORDS)?)
    }

    /// The same from what is in `FILES`, where there is no folder to read.
    pub fn of(model: &[u8], table: Vec<u8>, words: &[u8]) -> Result<Typing, String> {
        Typing::of_size(model, table, words, true)
    }

    /// As `of`. Small keeps the weights at four bits each while it runs, which takes far less memory.
    /// In a browser it is quicker too: they are multiplied with as they are (`whole`).
    pub fn of_size(model: &[u8], table: Vec<u8>, words: &[u8], small: bool) -> Result<Typing, String> {
        let file: Version = serde_json::from_slice(words).map_err(|e| format!("{WORDS}: {e}"))?;
        Ok(Typing(match file.version {
            1 => Kind::Meant(Box::new(Meant::of(model, table, words, small)?)),
            2 => Kind::Mending(Box::new(Mending::of(model, table, words, small)?)),
            other => return Err(format!("{WORDS}: version {other}, and this reads 1 and 2")),
        }))
    }

    /// For a page that somebody writes in: what was read is kept, up to so many parts. A service must not ask for this.
    pub fn remember(&mut self, most: usize, at_once: usize) {
        if let Kind::Mending(model) = &mut self.0 {
            model.remember(most, at_once);
        }
    }

    /// What to put right in `text`, in the order it stands. Lines are read apart.
    pub fn fixes(&self, text: &str) -> Result<Vec<Fix>, String> {
        match &self.0 {
            Kind::Meant(model) => model.fixes(text),
            Kind::Mending(model) => model.fixes(text),
        }
    }

    /// What the first kind knows of the place after each word of a line, to learn commas from.
    #[doc(hidden)]
    pub fn seams(&self, words: &[&str]) -> Result<Vec<Vec<f32>>, String> {
        match &self.0 {
            Kind::Meant(model) => model.seams(words),
            Kind::Mending(_) => Err("this model knows its commas itself".into()),
        }
    }
}

impl Meant {
    fn of(model: &[u8], table: Vec<u8>, words: &[u8], small: bool) -> Result<Meant, String> {
        let file: File = serde_json::from_slice(words).map_err(|e| format!("{WORDS}: {e}"))?;
        let table = Fours::read(table, file.rows, file.wide)?;
        if file.keep >= file.rows || file.words.iter().any(|w| w.1 >= file.rows) {
            return Err(format!("{WORDS}: a word outside the table"));
        }
        let rows = std::iter::once(file.keep).chain(file.words.iter().map(|w| w.1));
        let answers = rows.flat_map(|at| table.row(at)).collect();
        Ok(Meant {
            pieces: Pieces::read(&file.pieces.to_string()).map_err(|e| format!("{WORDS}: {e}"))?,
            layers: layers(model, file.wide, 0, small)?,
            hands: Executor::multithread_with_name(threads(), "typing"),
            wide: file.wide,
            table,
            answers,
            lean: std::iter::once(file.keep_lean).chain(file.words.iter().map(|w| w.2)).collect(),
            place: file.words.iter().enumerate().map(|(n, w)| (w.0.clone(), n + 1)).collect(),
            words: file.words.into_iter().map(|w| w.0).collect(),
            alike: file.alike,
            commas: Commas::of(file.keep_lean),
        })
    }

    /// The words to put right in `text`, in the order they stand. Lines are read apart.
    fn fixes(&self, text: &str) -> Result<Vec<Fix>, String> {
        let mut out = Vec::new();
        let mut at = 0;
        for line in text.split('\n') {
            let mut words = self.words_of(line, at);
            // A word that only wants a comma was meant: "No I don't" is not "Now I don't".
            for n in self.commas(&words)? {
                words[n].done |= core(words[n].was).is_some_and(|(from, to)| self.place.contains_key(&small(&words[n].was[from..to])));
            }
            // First where both halves are words, or one of them would be lost: "agood" is not "good".
            self.part(&mut words, Self::both, false)?;
            for _ in 0..PASSES {
                if !self.pass(&mut words)? {
                    break;
                }
            }
            self.part(&mut words, Self::half, true)?;
            let after = self.commas(&words)?;
            out.extend(words.iter().enumerate().filter_map(|(n, w)| {
                // One thing at a time: a word that is put right gets its comma when it is read again.
                if w.now != w.was { Some(self.fix(w)) } else { after.contains(&n).then(|| comma(w)) }
            }));
            at += line.chars().count() + 1;
        }
        Ok(out)
    }

    fn words_of<'a>(&self, line: &'a str, from: usize) -> Vec<Word<'a>> {
        let mut at = from;
        let mut out = Vec::new();
        for part in line.split(char::is_whitespace) {
            let long = part.chars().count();
            if long > 0 {
                let apart = apart_at_a_stop(part, |w| self.place.contains_key(w));
                out.push(Word { start: at, end: at + long, was: part, done: apart.is_some(), now: apart.unwrap_or_else(|| part.to_string()) });
            }
            at += long + 1;
        }
        out
    }

    /// Whether anything was put right.
    fn pass(&self, words: &mut [Word]) -> Result<bool, String> {
        let (before, after) = (self.pieces.special("[CLS]")?, self.pieces.special("[SEP]")?);
        let cut: Vec<(Vec<u32>, usize)> = words.iter().enumerate().map(|(n, w)| cut(&self.pieces, &w.now, n > 0)).collect();
        let (mut from, mut any) = (0, false);
        while from < words.len() {
            let (mut ids, mut to, mut first) = (vec![before], from, Vec::new());
            while to < words.len() && (to == from || ids.len() + cut[to].0.len() < AT_ONCE) {
                first.push(ids.len() + cut[to].1);
                ids.extend(cut[to].0.iter().take(AT_ONCE - 2));
                to += 1;
            }
            ids.push(after);
            let look: Vec<(usize, usize)> = (from..to).zip(first).filter(|(n, at)| !words[*n].done && core(&words[*n].now).is_some() && *at < ids.len()).collect();
            if !look.is_empty() {
                let states = self.states(&ids)?;
                let read = |some: &[(usize, usize)]| -> Vec<(usize, String)> {
                    let of: Vec<&[f32]> = some.iter().map(|(_, at)| &states[at * self.wide..(at + 1) * self.wide]).collect();
                    some.iter().zip(self.scores(&of)).filter_map(|((n, _), scores)| Some((*n, self.meant(&words[*n].now, scores, helped(words, *n))?))).collect()
                };
                let part = look.len().div_ceil(threads()).max(LEAST_EACH);
                // A browser has no other thread to give it to.
                let new: Vec<(usize, String)> = if part >= look.len() { look.chunks(TOGETHER).flat_map(read).collect() } else { std::thread::scope(|work| {
                    let parts: Vec<_> = look.chunks(part).map(|part| work.spawn(|| part.chunks(TOGETHER).flat_map(read).collect::<Vec<_>>())).collect();
                    parts.into_iter().map(|part| part.join().map_err(|_| "a word could not be read")).collect::<Result<Vec<_>, _>>()
                })?.concat() };
                for (n, now) in new {
                    words[n].done = now.contains(' ');
                    words[n].now = now;
                    any = true;
                }
            }
            from = to;
        }
        Ok(any)
    }

    /// The words that a comma is missing after.
    fn commas(&self, words: &[Word]) -> Result<HashSet<usize>, String> {
        let (mut from, mut out) = (0, HashSet::new());
        let Some(commas) = &self.commas else { return Ok(out) };
        let now: Vec<&str> = words.iter().map(|w| &w.now[..]).collect();
        while from + 1 < now.len() {
            let seams = self.seams(&now[from..])?;
            out.extend((from..now.len() - 1).zip(&seams).filter(|(n, sees)| commas.missing(now[*n], now[n + 1], sees)).map(|(n, _)| n));
            from += seams.len().max(1);
        }
        Ok(out)
    }

    /// What the model knows of the place after each word of a line: the end of that word, and the
    /// beginning of the next.
    fn seams(&self, words: &[&str]) -> Result<Vec<Vec<f32>>, String> {
        let line = self.lined(words)?;
        let states = self.states(&line.ids)?;
        let next = line.first.iter().skip(1).copied().chain([line.ids.len() - 1]);
        Ok(line.last.iter().zip(next).map(|(&a, b)| [self.at(&states, a), self.at(&states, b)].concat()).collect())
    }

    fn at<'a>(&self, states: &'a [f32], at: usize) -> &'a [f32] {
        &states[at * self.wide..(at + 1) * self.wide]
    }

    /// As many of the words as can be read at once.
    fn lined(&self, words: &[&str]) -> Result<Line, String> {
        let mut line = Line { ids: vec![self.pieces.special("[CLS]")?], first: Vec::new(), last: Vec::new() };
        for (n, word) in words.iter().enumerate() {
            let (cut, at) = cut(&self.pieces, word, n > 0);
            if line.ids.len() + cut.len() >= AT_ONCE {
                break;
            }
            line.first.push(line.ids.len() + at.min(cut.len() - 1));
            line.ids.extend(cut);
            line.last.push(line.ids.len() - 1);
        }
        line.ids.push(self.pieces.special("[SEP]")?);
        Ok(line)
    }

    /// Two words that ran together, or with a letter beside the space bar where the space was
    /// meant. Every way to part them is read in the line, and both halves have to be right there.
    fn part(&self, words: &mut [Word], ways: for<'a> fn(&Self, &'a str) -> Vec<(&'a str, &'a str)>, misspelt: bool) -> Result<(), String> {
        for n in 0..words.len() {
            let word = &words[n];
            let Some((from, to)) = core(&word.now).filter(|_| !word.done && word.now == word.was) else { continue };
            let bare = &word.now[from..to];
            // "belie-" was broken off.
            if word.now[to..].starts_with(['-', '–', '—']) || bare.len() < SHORTEST || !bare.bytes().all(|b| b.is_ascii_lowercase()) || self.place.contains_key(bare) {
                continue;
            }
            let line = |parts: &[&str]| -> Vec<String> {
                let beside = |some: &[Word]| some.iter().map(|w| w.now.clone()).collect::<Vec<_>>();
                let after = beside(&words[n + 1..(n + 1 + BESIDE).min(words.len())]);
                beside(&words[n.saturating_sub(BESIDE)..n]).into_iter().chain(parts.iter().map(|p| p.to_string())).chain(after).collect()
            };
            let here = n.min(BESIDE);
            let ways = ways(self, bare);
            // What is a word after all, or a name, stays one.
            if ways.is_empty() {
                continue;
            }
            let Some((meant, sure)) = self.fits(&line(&[&word.now]), here)? else { continue };
            if meant == word.now && sure > 0.5 {
                continue;
            }
            // One slip away from one word, it is most likely that word.
            let enough = if meant != word.now && apart(&word.now, &meant) == 1 { SURE_OF_A_WORD } else { SURE_OF_TWO };
            let mut best: Option<((usize, f32), String)> = None;
            for (a, b) in ways {
                let (a, b) = (format!("{}{a}", &word.now[..from]), format!("{b}{}", &word.now[to..]));
                let line = line(&[&a, &b]);
                let (Some((x, p)), Some((y, q))) = (self.fits(&line, here)?, self.fits(&line, here + 1)?) else { continue };
                let now = format!("{x} {y}");
                // The least that has to have gone wrong, and then the surest.
                let slips = apart(&word.now, &now);
                if p.min(q) > enough && (misspelt || x == a && y == b) && best.as_ref().is_none_or(|((least, sure), _)| slips < *least || slips == *least && p.min(q) > *sure) {
                    best = Some(((slips, p.min(q)), now));
                }
            }
            if let Some((_, now)) = best {
                words[n].now = now;
                words[n].done = true;
            }
        }
        Ok(())
    }

    /// The ways to part a word in two, with or without the letter where the space was meant.
    fn ways(word: &str) -> impl Iterator<Item = (&str, &str)> {
        (1..word.len()).flat_map(move |at| {
            let slipped = word[at..].starts_with(['c', 'v', 'b', 'n', 'm']) && at + 1 < word.len();
            [Some((&word[..at], &word[at..])), slipped.then(|| (&word[..at], &word[at + 1..]))].into_iter().flatten()
        })
    }

    fn is_word(&self, word: &str) -> bool {
        if word.len() < 3 { SMALL.contains(&word) } else { self.place.contains_key(word) }
    }

    /// Those where both halves are words.
    fn both<'a>(&self, word: &'a str) -> Vec<(&'a str, &'a str)> {
        Self::ways(word).filter(|(a, b)| self.is_word(a) && self.is_word(b)).collect()
    }

    /// Those where one half is a word, and the other may be a misspelt one. The longest first.
    fn half<'a>(&self, word: &'a str) -> Vec<(&'a str, &'a str)> {
        let long = |(a, b): &(&str, &str)| [a, b].into_iter().filter(|w| w.len() > 3 && self.is_word(w)).map(|w| w.len()).max();
        let mut ways: Vec<_> = Self::ways(word).filter(|way| way.0.len() > 2 && way.1.len() > 2 && long(way).is_some()).collect();
        ways.sort_by_key(|way| std::cmp::Reverse(long(way)));
        ways.truncate(MOST_WAYS);
        ways
    }

    /// The word that was meant at `at` in this line, and how sure that is. None if it is not known.
    fn fits(&self, line: &[String], at: usize) -> Result<Option<(String, f32)>, String> {
        let lined = self.lined(&line.iter().map(String::as_str).collect::<Vec<_>>())?;
        let (Some(&first), Some((from, to))) = (lined.first.get(at), core(&line[at])) else { return Ok(None) };
        let states = self.states(&lined.ids)?;
        let p = self.scores(&[self.at(&states, first)]).remove(0);
        let most = p.iter().copied().fold(f32::MIN, f32::max);
        let of = |n: usize| (p[n] - most).exp();
        let all: f32 = (0..p.len()).map(of).sum();
        let right = (of(0) + self.place.get(&small(&line[at][from..to])).map_or(0.0, |&n| of(n))) / all;
        Ok(Some(match self.meant(&line[at], p, false) {
            Some(meant) => (meant, 1.0 - right),
            None => (line[at].clone(), right),
        }))
    }

    fn states(&self, ids: &[u32]) -> Result<Vec<f32>, String> {
        let mut x = Vec::with_capacity(ids.len() * self.wide);
        ids.iter().for_each(|&i| x.extend(self.table.row(i as usize)));
        let x = tract_ndarray::Array3::from_shape_vec((1, ids.len(), self.wide), x).map_err(|e| e.to_string())?;
        let out = multithread_tract_scope(self.hands.clone(), || self.layers.run(tvec![x.into_tensor().into()])).map_err(|e| e.to_string())?;
        let out = out[0].try_as_plain_ram().and_then(|p| p.as_slice::<f32>()).map_err(|e| e.to_string())?;
        if out.len() != ids.len() * self.wide || out.iter().any(|v| !v.is_finite()) {
            return Err("the typing model answered something else".into());
        }
        Ok(out.to_vec())
    }

    /// How well each answer fits each of these states. The answers are more than a processor keeps
    /// at hand, so they are gone through once for all the states and not once for each.
    fn scores(&self, states: &[&[f32]]) -> Vec<Vec<f32>> {
        let mut all = vec![Vec::with_capacity(self.lean.len()); states.len()];
        for (row, lean) in self.answers.chunks_exact(self.wide).zip(&self.lean) {
            for (scores, state) in all.iter_mut().zip(states) {
                scores.push(times(row, state) + lean);
            }
        }
        all
    }

    /// The word that was meant, signs and capitals as they stand, if it is another and it is
    /// believed. `p` is how well each answer fits, and `helped` whether a verb is as in "can decide".
    fn meant(&self, word: &str, mut p: Vec<f32>, helped: bool) -> Option<String> {
        let (from, to) = core(word)?;
        let bare = &word[from..to];
        let a = small(bare);
        let most = p.iter().copied().fold(f32::MIN, f32::max);
        p.iter_mut().for_each(|v| *v = (*v - most).exp());
        let all: f32 = p.iter().sum();
        let here = self.place.get(&a);
        let right = p[0] + here.map_or(0.0, |&n| p[n]);
        if let Some(bald) = a.strip_suffix("ed").filter(|_| helped) {
            let plain = [bald, &a[..a.len() - 1], bald.get(..bald.len().saturating_sub(1)).unwrap_or(bald)];
            let base = plain.iter().filter_map(|w| self.place.get(*w).copied()).max_by(|&x, &y| p[x].total_cmp(&p[y]));
            if let Some(base) = base.filter(|&n| p[n] / (p[n] + right) > SURE_OF_A_FORM) {
                return Some(format!("{}{}{}", &word[..from], dressed(&self.words[base - 1], bare), &word[to..]));
            }
        }
        // Only the first few are looked at: a word that is close but unlikely was not meant.
        let mut order: Vec<usize> = (1..p.len()).filter(|&n| p[n] > LEAST * all).collect();
        order.sort_by(|&x, &y| p[y].total_cmp(&p[x]));
        let best = order.into_iter().find(|&n| small(&self.words[n - 1]) != a && close(&self.alike, &a, &small(&self.words[n - 1])))?;
        let sure = if here.is_some() { SURE_OF_A_WORD } else { SURE };
        if p[best] / (p[best] + right) <= sure {
            return None;
        }
        let to_be = dressed(&self.words[best - 1], bare);
        Some(format!("{}{to_be}{}", &word[..from], &word[to..]))
    }

    /// What kind of slip it was to write `was` where `now` was meant.
    fn slip(&self, was: &str, now: &str) -> Slip {
        let bare = |w: &str| core(w).map(|(from, to)| small(&w[from..to]));
        let bald = |w: &str| w.replace(['\'', '’'], "").to_lowercase();
        let (a, b) = (bare(was), bare(now));
        let alike = a.as_ref().and_then(|a| self.alike.get(a)).zip(b).is_some_and(|(words, b)| words.contains(&b));
        if alike {
            Slip::Alike
        } else if bald(was) == bald(now) {
            Slip::Mark
        } else if now.contains(' ') {
            Slip::Space
        } else if a.is_some_and(|a| self.place.contains_key(&a)) {
            Slip::Other
        } else {
            Slip::Spelling
        }
    }

    fn fix(&self, word: &Word) -> Fix {
        let slip = self.slip(word.was, &word.now);
        // Only the word, and not the signs around it.
        match core(word.was) {
            Some((a, b)) => Fix {
                start: word.start + word.was[..a].chars().count(),
                end: word.end - word.was[b..].chars().count(),
                to: word.now[a..word.now.len() - (word.was.len() - b)].to_string(),
                slip,
                or: Vec::new(),
            },
            None => Fix { start: word.start, end: word.end, to: word.now.clone(), slip, or: Vec::new() },
        }
    }
}

/// "Like.using" is two words, and "notes.md" is one.
pub(crate) fn apart_at_a_stop(word: &str, is_word: impl Fn(&str) -> bool) -> Option<String> {
    let at = word.find(['.', ',', '!', '?'])?;
    let (a, b) = (&word[..at], &word[at + 1..]);
    let tail = b.trim_end_matches(['.', ',', '!', '?']);
    let known = |w: &str| w.chars().all(|c| c.is_ascii_alphabetic()) && is_word(&w.to_lowercase());
    if !(known(a) && known(tail)) || tail.starts_with(char::is_uppercase) || ENDINGS.contains(&tail) {
        return None;
    }
    let sign = if word[at..].starts_with('.') { "" } else { &word[at..=at] };
    Some(format!("{a}{sign} {b}"))
}

/// The pieces of a word and the signs around it, and which of them the word itself begins with.
pub(crate) fn cut(pieces: &Pieces, word: &str, spaced: bool) -> (Vec<u32>, usize) {
    let word = word.replace('’', "'");
    let lead = word.find(char::is_alphanumeric).unwrap_or(0);
    if lead == 0 {
        return (pieces.after(&word, spaced), 0);
    }
    let mut ids = pieces.after(&word[..lead], spaced);
    let at = ids.len();
    ids.extend(pieces.of(&word[lead..]));
    (ids, at)
}

/// Whether one word is spelt nearly as the other, or sounds like it.
pub(crate) fn close(alike: &HashMap<String, HashSet<String>>, a: &str, b: &str) -> bool {
    let bald = |w: &str| w.replace(['\'', ' '], "");
    let (x, y) = (bald(a), bald(b));
    if agrees(a, b) || SPOKEN.iter().any(|&(p, q)| (x == p && y == q) || (x == q && y == p)) {
        return false;
    }
    if alike.get(a).is_some_and(|s| s.contains(b)) {
        return true;
    }
    let off = apart(&x, &y);
    let part = off as f32 / x.chars().count().max(y.chars().count()) as f32;
    off <= 1 || part <= 0.34 || (part <= 0.6 && sound(&x) == sound(&y))
}

/// Whether one of the two words before this one helps a verb, with no sign in between.
fn helped(words: &[Word], at: usize) -> bool {
    let before = |n: usize| at.checked_sub(n).map(|n| &words[n].now[..]).filter(|w| w.ends_with(char::is_alphanumeric));
    let helps = |w: &str| HELPS.contains(&&small(w)[..]);
    before(1).is_some_and(|w| helps(w) || before(2).is_some_and(helps))
}

/// The word with a comma after it, without the quote or bracket before it.
fn comma(word: &Word) -> Fix {
    let lead = word.was.find(char::is_alphanumeric).unwrap_or(0);
    Fix { start: word.start + word.was[..lead].chars().count(), end: word.end, to: format!("{},", &word.was[lead..]), slip: Slip::Comma, or: Vec::new() }
}

/// Two rows multiplied and added up, sixteen at a time, which is what a processor does at once.
pub(crate) fn times(a: &[f32], b: &[f32]) -> f32 {
    let mut sums = [0f32; 16];
    let (a, rest) = a.as_chunks::<16>();
    let (b, tail) = b.as_chunks::<16>();
    for (x, y) in a.iter().zip(b) {
        for n in 0..16 {
            sums[n] += x[n] * y[n];
        }
    }
    sums.iter().sum::<f32>() + rest.iter().zip(tail).map(|(x, y)| x * y).sum::<f32>()
}

fn small(word: &str) -> String {
    word.to_lowercase().replace('’', "'")
}

/// Where the letters of a word are, if there is nothing but letters and apostrophes between its
/// signs. A name with a number or a stop in it is not a word to put right.
fn core(word: &str) -> Option<(usize, usize)> {
    let inside = |c: char| c.is_alphanumeric() || c == '_';
    let from = word.find(inside)?;
    let last = word.rfind(inside)?;
    let to = last + word[last..].chars().next()?.len_utf8();
    word[from..to].chars().all(|c| c.is_alphabetic() || matches!(c, '\'' | '’')).then_some((from, to))
}

/// A word with the capitals and the apostrophe of the one it is put in place of.
pub(crate) fn dressed(word: &str, was: &str) -> String {
    let long = was.chars().count();
    let out = if long > 2 && was.chars().all(|c| !c.is_lowercase()) {
        word.to_uppercase()
    } else if was.starts_with(char::is_uppercase) || word.starts_with("i'") {
        word.chars().take(1).flat_map(char::to_uppercase).chain(word.chars().skip(1)).collect()
    } else {
        word.to_string()
    };
    if was.contains('’') { out.replace('\'', "’") } else { out }
}

/// How many slips of the finger are between two words: a letter more, less or other, or two that
/// changed places.
pub(crate) fn apart(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            d[i][j] = if i * j == 0 {
                i + j
            } else {
                let mut n = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]));
                if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                    n = n.min(d[i - 2][j - 2] + 1);
                }
                n
            };
        }
    }
    d[a.len()][b.len()]
}

/// Roughly how a word sounds: its consonants, with the ones that are said alike written alike.
pub(crate) fn sound(word: &str) -> String {
    let mut w: String = word.chars().filter(char::is_ascii_lowercase).collect();
    for (a, b) in [("tion", "shn"), ("sion", "shn"), ("ough", "o"), ("augh", "o"), ("igh", "i"), ("ph", "f")] {
        w = w.replace(a, b);
    }
    for (a, b) in [("kn", "n"), ("wr", "r")] {
        if let Some(rest) = w.strip_prefix(a) {
            w = format!("{b}{rest}");
        }
    }
    w = w.replace("wh", "w").replace("ck", "k");
    for soft in ['e', 'i', 'y'] {
        w = w.replace(&format!("c{soft}"), &format!("s{soft}"));
    }
    w = w.replace(['c', 'q'], "k").replace('x', "ks").replace('z', "s").replace("dg", "j").replace("ge", "je").replace("gi", "ji");
    if let Some(rest) = w.strip_suffix("mb") {
        w = format!("{rest}m");
    }
    w = w.replace("th", "t").replace("gh", "");
    let mut out: Vec<char> = Vec::new();
    for (n, c) in w.chars().enumerate() {
        if (n == 0 || !matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y' | 'h' | 'w')) && out.last() != Some(&c) {
            out.push(c);
        }
    }
    out.into_iter().collect()
}

/// The layers, with every weight that is kept in four bits opened up. After the pieces themselves
/// they are given `places` lists of which pieces to answer for.
pub(crate) fn layers(mut file: &[u8], wide: usize, places: usize, stay_small: bool) -> Result<Arc<TypedRunnableModel>, String> {
    let why = |e: TractError| format!("{LAYERS}: {e}");
    let onnx = tract_onnx::onnx().with_ignore_value_info(true).with_ignore_output_shapes(true);
    let mut proto = onnx.proto_model_for_read(&mut file).map_err(why)?;
    let graph = proto.graph.as_mut().ok_or("the typing model is empty")?;
    let scales: HashMap<String, Vec<f32>> = graph
        .initializer
        .iter()
        .filter_map(|t| Some((t.name.strip_suffix(" scale")?.to_string(), t.raw_data.as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)).collect())))
        .collect();
    graph.initializer.retain(|t| !t.name.ends_with(" scale"));
    // A weight is four bits in the file and thirty-two when it runs. A number stands in the file for it,
    // each its own, so that the big weight is written down once and not twice.
    let mut small = Vec::new();
    for t in graph.initializer.iter_mut() {
        let Some(scale) = scales.get(&t.name) else { continue };
        let sides: Vec<usize> = t.dims.iter().map(|side| usize::try_from(*side)).collect::<Result<_, _>>().map_err(|e| e.to_string())?;
        if scale.is_empty() || t.raw_data.len() != sides.iter().product::<usize>().div_ceil(2) {
            return Err(format!("{LAYERS}: a weight of another size"));
        }
        let number = (small.len() as i64).to_le_bytes().to_vec();
        small.push((t.name.clone(), sides, std::mem::replace(&mut t.raw_data, number)));
        t.dims = vec![1];
        t.data_type = DataType::Int64 as i32;
    }
    let mut model = onnx.model_for_proto_model(&proto).map_err(why)?;
    drop(proto);
    let mut few = Vec::new();
    for (name, sides, fours) in small {
        let scale = &scales[&name];
        let at = model.node_by_name(&name).map_err(why)?.id;
        // A weight that a row of the model is multiplied with can stay as small as it is in the file.
        if stay_small && sides.len() == 2 && sides[0] % BLOCK == 0 && scale.len() == sides[1] {
            model.node_mut(at).op = Box::new(Source::new());
            model.set_outlet_fact(OutletId::new(at, 0), InferenceFact::dt_shape(f32::datum_type(), &sides)).map_err(why)?;
            let mut given = model.input_outlets().map_err(why)?.to_vec();
            given.push(OutletId::new(at, 0));
            model.set_input_outlets(&given).map_err(why)?;
            few.push((name, sides, fours));
            continue;
        }
        let long = sides.iter().product();
        let all: Vec<f32> = fours.iter().flat_map(|b| halves(*b)).take(long).enumerate().map(|(n, v)| v * scale[n % scale.len()]).collect();
        let weight = tract_ndarray::ArrayD::from_shape_vec(sides, all).map_err(|e| e.to_string())?.into_arc_tensor();
        let fact = TypedFact::try_from(weight.clone()).map_err(why)?;
        model.node_mut(at).op = Box::new(Const::new(weight).map_err(why)?);
        model.set_outlet_fact(OutletId::new(at, 0), fact.into()).map_err(why)?;
    }
    let long = model.symbols.sym("n");
    model.set_input_fact(0, InferenceFact::dt_shape(f32::datum_type(), tvec!(1.to_dim(), long.to_dim(), wide.to_dim()))).map_err(why)?;
    let asked = model.symbols.sym("k");
    for n in 1..=places {
        model.set_input_fact(n, InferenceFact::dt_shape(i64::datum_type(), tvec!(asked.to_dim()))).map_err(why)?;
    }
    let mut model = model.into_typed().map_err(why)?;
    // Before the model is tidied: tidying would shape a weight it took for something that is still to come.
    for (name, sides, fours) in few {
        kept_small(&mut model, &name, sides, &fours, &scales[&name]).map_err(|e| format!("{LAYERS}: {name}: {e}"))?;
    }
    model.declutter().map_err(why)?;
    let passes = Optimizer::codegen().passes.into_iter().map(|pass| Box::new(Few { pass, left: 0 }) as Box<dyn TypedPass>).collect();
    model.optimize_with_session(&mut Optimizer { passes, steps: None }.session()).map_err(why)?;
    model.into_runnable().map_err(why)
}

/// How many weights of a row have one scale, where they stay four bits each.
const BLOCK: usize = 32;

/// Puts a weight into the model as it is in the file: four bits each, and a scale for each output.
/// It is multiplied with as it is, a few numbers at a time, and is never written out in full.
fn kept_small(model: &mut TypedModel, name: &str, sides: Vec<usize>, fours: &[u8], scale: &[f32]) -> TractResult<()> {
    let from = model.node_by_name(name)?.id;
    let users = &model.node(from).outputs[0].successors;
    ensure!(users.len() == 1, "used in {} places", users.len());
    let (user, slot) = (model.node(users[0].node), users[0].slot);
    let op = user.op_as::<EinSum>().context("a small weight that nothing is multiplied with")?;
    ensure!(user.inputs.len() == 2);
    // The file has a row for each input and a column for each output.
    let (inputs, outputs) = (sides[0], sides[1]);
    let summed = op.axes.iter_all_axes().find(|axis| axis.inputs[slot][..] == [0usize] && axis.outputs[0].is_empty()).context("its rows are not summed")?.repr;
    let four = |n: usize| if n.is_multiple_of(2) { fours[n / 2] & 15 } else { fours[n / 2] >> 4 };
    // A browser has nothing quick for weights like these.
    if cfg!(target_family = "wasm") && last_for_last(op, 1 - slot, summed) {
        let whole = Whole::new(inputs, scale, |i, o| four(i * outputs + o)).context("not in sixteens")?;
        let mut patch = TypedModelPatch::default();
        let other = patch.tap_model(model, user.inputs[1 - slot])?;
        let out = patch.wire_node(&user.name, TimesWhole(Arc::new(whole)), &[other])?;
        patch.shunt_outside(model, user.id.into(), out[0])?;
        patch.apply(model)?;
        return without(model, from);
    }
    let axes = op.axes.clone().remove_axis_occurency(InOut::In(slot), 0)?.with_extra_axis_occurency(summed, InOut::In(slot), 1)?;
    let axes = axes.with_extra_axis('G', InOut::In(slot), 0)?;
    let turned: Vec<u8> = (0..outputs).flat_map(|o| (0..inputs).map(move |i| four(i * outputs + o))).collect();
    let scales: Vec<f32> = scale.iter().flat_map(|s| std::iter::repeat_n(*s, inputs / BLOCK)).collect();
    let kept = BlockQuantStorage::new(Box::new(Q4_0), outputs, inputs, Arc::new(Q4_0.pack_prequantized(&turned, &scales, outputs, inputs)?))?;
    let fact = Box::new(BlockQuantFact::new(Box::new(Q4_0), tvec!(1, outputs, inputs)));
    let mut patch = TypedModelPatch::default();
    let weight = patch.wire_node(format!("{name}.small"), Const::new_with_exotic_fact(Arc::new(kept.into_tensor_with_shape(f32::datum_type(), &[1, outputs, inputs])), fact)?, &[])?[0];
    let other = patch.tap_model(model, user.inputs[1 - slot])?;
    let both = if slot == 0 { [weight, other] } else { [other, weight] };
    let out = patch.wire_node(&user.name, EinSum { axes, ..op.clone() }, &both)?;
    patch.shunt_outside(model, user.id.into(), out[0])?;
    patch.apply(model)?;
    without(model, from)
}

/// The weight is in the model now, and is not given to it any more.
fn without(model: &mut TypedModel, weight: usize) -> TractResult<()> {
    let given: Vec<OutletId> = model.input_outlets()?.iter().copied().filter(|outlet| outlet.node != weight).collect();
    model.set_input_outlets(&given)
}

/// Whether each row of what comes in becomes a row of what goes out, and nothing else changes its place.
fn last_for_last(op: &EinSum, given: usize, summed: char) -> bool {
    let rank = op.axes.rank(InOut::In(given));
    rank == op.axes.rank(InOut::Out(0))
        && op.axes.iter_all_axes().all(|axis| match axis.inputs[given][..] {
            [at] if at + 1 == rank => axis.repr == summed,
            [at] => axis.outputs[0][..] == [at] && axis.inputs[1 - given].is_empty(),
            _ => axis.outputs[0][..] == [rank - 1],
        })
}

/// How many weights are made ready to run before the old ones are thrown away.
const FEW: usize = 4;

/// A step of getting a model ready, a few changes at a time. Getting a weight ready writes it down
/// again, and the first one is only thrown away when the step ends: all at once, that is the whole
/// model twice.
#[derive(Clone, Debug)]
struct Few {
    pass: Box<dyn TypedPass>,
    left: usize,
}

impl TypedPass for Few {
    fn reset(&mut self) -> TractResult<()> {
        self.left = FEW;
        self.pass.reset()
    }

    fn next(&mut self, session: &mut OptimizerSession, model: &TypedModel) -> TractResult<Option<TypedModelPatch>> {
        if self.left == 0 {
            return Ok(None);
        }
        self.left -= 1;
        self.pass.next(session, model)
    }

    fn run_direct(&mut self, model: &mut TypedModel) -> TractResult<bool> {
        self.pass.run_direct(model)
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_letters_are_put_right() {
        assert_eq!(core("(dont),"), Some((1, 5)));
        assert_eq!(core("don’t"), Some((0, "don’t".len())));
        for not in ["notes.md", "v2", "erle_core", "--", "a@b"] {
            assert_eq!(core(not), None, "{not}");
        }
    }

    #[test]
    fn a_word_keeps_its_capitals_and_its_apostrophe() {
        assert_eq!(dressed("they're", "Thier"), "They're");
        assert_eq!(dressed("don't", "DONT"), "DON'T");
        assert_eq!(dressed("it's", "it’"), "it’s");
        assert_eq!(dressed("i'm", "im"), "I'm");
        assert_eq!(dressed("Thursday", "thersday"), "Thursday");
    }

    #[test]
    fn words_that_are_said_alike_sound_alike() {
        for (a, b) in [("fone", "phone"), ("nife", "knife"), ("stashun", "station")] {
            assert_eq!(sound(a), sound(b));
        }
        assert_ne!(sound("cat"), sound("dog"));
        assert_eq!(apart("freind", "friend"), 1);
        assert_eq!(apart("definately", "definitely"), 1);
    }

    #[test]
    fn four_bits_come_back_as_they_were() {
        let mut file = 0.5f32.to_le_bytes().to_vec();
        file.extend([8 | (9 << 4), 1 | (15 << 4)]);
        let table = Fours::read(file, 1, 4).unwrap();
        assert_eq!(table.row(0).collect::<Vec<_>>(), [0.0, 0.5, -3.5, 3.5]);
        assert!(Fours::read(vec![0; 5], 1, 4).is_err());
    }
}
