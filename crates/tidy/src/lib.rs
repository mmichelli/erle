//! Speech into written words, by leaving words out.
//!
//! The model is a small tagger. For every word it says whether to keep it, and which mark and
//! capital it wants. It cannot write a word, so what comes out is always words that were said.
//! What it may leave out is held back further by `hold`.
//!
//! The model is Hex's, and `NOTICE.md` says whose the ideas are. Hex also turns "eighteen thirty"
//! into "18:30" and the like; that is writing, so it is left out here.

mod hold;
mod marks;
mod model;
mod path;
mod pieces;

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

/// Which recogniser the words come from: the model was taught each one's habits.
const EARS: &str = "parakeet";

pub struct Tidy {
    model: model::Model,
    pieces: pieces::Pieces,
    before: Vec<u32>,
    path: path::Path,
    marks: marks::Marks,
    sure: f64,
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
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).map_err(|e| format!("{name}: {e}"));
        let numbers: Numbers = serde_json::from_str(&read(NUMBERS)?).map_err(|e| format!("{NUMBERS}: {e}"))?;
        if numbers.schema_version != 3 {
            return Err(format!("{NUMBERS}: version {}, and this reads 3", numbers.schema_version));
        }
        let sure = numbers.decode_by_asr.get(EARS).ok_or_else(|| format!("{NUMBERS}: nothing about {EARS}"))?;
        let pieces = pieces::Pieces::read(&read(WORDS)?).map_err(|e| format!("{WORDS}: {e}"))?;
        let before = ["[CLS]", &format!("<asr:{EARS}>"), "<style:prose>"].iter().map(|t| pieces.special(t)).collect::<Result<_, _>>()?;
        Ok(Tidy {
            model: model::Model::open(&folder.join(MODEL), numbers.expected_folded_matmuls)?,
            path: path::Path::new(numbers.action_crf, sure.keep_bias)?,
            marks: marks::Marks::new(numbers.punct_pair, sure.min_punct_edit_prob, sure.min_case_edit_prob)?,
            sure: sure.min_span_prob,
            before,
            pieces,
        })
    }

    /// The words as they would be written. Every one of them was said, in the order it was said.
    pub fn tidy(&self, heard: &str) -> Result<String, String> {
        let words: Vec<&str> = heard.split_whitespace().collect();
        if words.is_empty() {
            return Ok(String::new());
        }
        let said = self.read(&words)?;
        let acts: Vec<&[f32]> = said.iter().map(|s| &s.act[..]).collect();
        let out = hold::hold(&words, &self.path.best(&acts, self.sure));
        Ok(self.marks.write(&words, &said, &out))
    }

    /// Long speech is read in parts that overlap. A word is judged where it stands furthest from
    /// the edge of what was read with it.
    fn read(&self, words: &[&str]) -> Result<Vec<Said>, String> {
        let after = self.pieces.special("[SEP]")?;
        let room = AT_ONCE - self.before.len() - 1;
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
            let (mut ids, mut first, mut to) = (self.before.clone(), Vec::new(), from);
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
