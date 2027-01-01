//! Speech into written words, by leaving words out.
//!
//! The model is a small tagger. For every word it says whether to keep it, and which mark and
//! capital it wants. It cannot write a word, so what comes out is always words that were said.
//! What it may leave out is held back further by `hold`.
//!
//! The model is Erle's own, in the shape of Hex's, and `NOTICE.md` says what it is made from. Hex
//! also turns "eighteen thirty" into "18:30" and the like; that is writing, so it is left out here.

mod commas;
mod english;
mod hold;
mod marks;
mod mending;
mod model;
mod path;
mod pieces;
pub mod typing;
mod whole;

use serde::Deserialize;
use std::path::Path;

/// The files the model is, in the folder `Tidy::open` is given.
pub const FILES: [&str; 3] = [MODEL, WORDS, NUMBERS];
const MODEL: &str = "cleanup_tagger_v3.int8.onnx";
const WORDS: &str = "tokenizer.json";
const NUMBERS: &str = "runtime.json";

/// The most pieces of words it reads at once, and how many words two readings share.
const AT_ONCE: usize = 256;
const SHARED: usize = 16;

/// The model was taught the habits of three recognisers and two ways of writing. This is the one
/// that decides which words go: a recogniser that puts marks in itself, and somebody talking.
const CUTS: Ears = Ears { name: "qwen3", style: "casual" };
/// And this one puts marks in, for a recogniser that puts in none.
const MARKS: Ears = Ears { name: "parakeet", style: "prose" };

pub struct Ears {
    pub name: &'static str,
    pub style: &'static str,
}

pub struct Tidy {
    model: model::Model,
    pieces: pieces::Pieces,
    cuts: (Vec<u32>, path::Path, f64),
    marks: (Vec<u32>, marks::Marks),
    near: marks::Marks,
}

/// What the model says about one word.
#[derive(Clone)]
struct Said {
    act: Vec<f32>,
    left: Vec<f32>,
    right: Vec<f32>,
    case: Vec<f32>,
}

#[derive(Deserialize)]
struct Numbers {
    schema_version: u32,
    expected_folded_matmuls: usize,
    action_crf: path::Weights,
    punct_pair: marks::Weights,
    decode_by_asr: std::collections::HashMap<String, Sure>,
}

/// How sure it has to be, for this recogniser.
#[derive(Deserialize)]
struct Sure {
    keep_bias: f64,
    min_span_prob: f64,
    min_punct_edit_prob: f64,
    min_case_edit_prob: f64,
}

impl Tidy {
    pub fn open(folder: &Path) -> Result<Tidy, String> {
        Tidy::with(folder, CUTS, MARKS)
    }

    /// With other habits than the ones chosen here, to try them against each other.
    #[doc(hidden)]
    pub fn with(folder: &Path, cuts: Ears, bald: Ears) -> Result<Tidy, String> {
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).map_err(|e| format!("{name}: {e}"));
        let numbers: Numbers = serde_json::from_str(&read(NUMBERS)?).map_err(|e| format!("{NUMBERS}: {e}"))?;
        if numbers.schema_version != 3 {
            return Err(format!("{NUMBERS}: version {}, and this reads 3", numbers.schema_version));
        }
        let sure = |ears: &Ears| numbers.decode_by_asr.get(ears.name).ok_or_else(|| format!("{NUMBERS}: nothing about {}", ears.name));
        let pieces = pieces::Pieces::read(&read(WORDS)?).map_err(|e| format!("{WORDS}: {e}"))?;
        let before = |ears: &Ears| -> Result<Vec<u32>, String> {
            ["[CLS]", &format!("<asr:{}>", ears.name), &format!("<style:{}>", ears.style)].iter().map(|t| pieces.special(t)).collect()
        };
        let marks = |ears: &Ears| sure(ears).and_then(|s| marks::Marks::new(numbers.punct_pair.clone(), s.min_punct_edit_prob, s.min_case_edit_prob));
        Ok(Tidy {
            model: model::Model::open(&folder.join(MODEL), numbers.expected_folded_matmuls)?,
            cuts: (before(&cuts)?, path::Path::new(&numbers.action_crf, sure(&cuts)?.keep_bias)?, sure(&cuts)?.min_span_prob),
            near: marks(&cuts)?,
            marks: (before(&bald)?, marks(&bald)?),
            pieces,
        })
    }

    /// The words as they would be written. Every one of them was said, in the order it was said.
    pub fn tidy(&self, heard: &str) -> Result<String, String> {
        let words: Vec<&str> = heard.split_whitespace().collect();
        if words.is_empty() {
            return Ok(String::new());
        }
        let (before, path, sure) = &self.cuts;
        let said = self.read(&words, before)?;
        let acts: Vec<&[f32]> = said.iter().map(|s| &s.act[..]).collect();
        let english = english::english(&words);
        let mut path = path.best(&acts, *sure);
        path.iter_mut().zip(&english).filter(|(_, e)| !**e).for_each(|(p, _)| *p = path::KEEP);
        let out = hold::hold(&words, &path);
        // Where the recogniser put marks in, they stand, and only the places words went from are seen to.
        if words.iter().any(|w| ends(w) || w.ends_with(',')) {
            return Ok(self.near.write(&words, &said, &out, &english, false));
        }
        let (before, marks) = &self.marks;
        Ok(marks.write(&words, &self.read(&words, before)?, &out, &english, true))
    }

    /// Long speech is read in parts that overlap. A word is judged where it stands furthest from
    /// the edge of what was read with it.
    fn read(&self, words: &[&str], before: &[u32]) -> Result<Vec<Said>, String> {
        let after = self.pieces.special("[SEP]")?;
        let room = AT_ONCE - before.len() - 1;
        let cut: Vec<Vec<u32>> = words
            .iter()
            .map(|w| {
                let mut p = self.pieces.of(w);
                p.truncate(room);
                p
            })
            .collect();
        let mut said: Vec<Option<(usize, Said)>> = vec![None; words.len()];
        let mut from = 0;
        while from < words.len() {
            let (mut ids, mut first, mut to) = (before.to_vec(), Vec::new(), from);
            while to < words.len() && ids.len() + cut[to].len() < AT_ONCE {
                first.push(ids.len());
                ids.extend(&cut[to]);
                to += 1;
            }
            ids.push(after);
            for (n, one) in self.model.read(&ids, &first)?.into_iter().enumerate() {
                let edge = n.min(first.len() - 1 - n) + 1;
                let slot = &mut said[from + n];
                if slot.as_ref().is_none_or(|(e, _)| edge > *e) {
                    *slot = Some((edge, one));
                }
            }
            if to == words.len() {
                break;
            }
            from = (to - SHARED.min(to - from - 1)).max(from + 1);
        }
        said.into_iter().map(|s| s.map(|(_, one)| one).ok_or_else(|| "a word was not read".to_string())).collect()
    }
}

/// A word without the marks around it, in small letters.
fn bare(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase().replace('’', "'")
}

/// Whether a sentence ends with this word.
fn ends(word: &str) -> bool {
    word.trim_end_matches(['"', '\'', '”', '’', ')', ']']).ends_with(['.', '?', '!'])
}
