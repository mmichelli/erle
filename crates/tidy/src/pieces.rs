//! Words cut into the pieces the model knows: byte pairs joined in the order they were learnt.

use serde::Deserialize;
use std::collections::HashMap;

pub struct Pieces {
    ids: HashMap<String, u32>,
    joins: HashMap<(String, String), usize>,
    special: HashMap<String, u32>,
    letters: Vec<char>,
}

#[derive(Deserialize)]
struct File {
    added_tokens: Vec<Added>,
    model: Learnt,
}
#[derive(Deserialize)]
struct Added {
    id: u32,
    content: String,
}
#[derive(Deserialize)]
struct Learnt {
    vocab: HashMap<String, u32>,
    merges: Vec<Join>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Join {
    Pair(String, String),
    Line(String),
}

impl Pieces {
    pub fn read(json: &str) -> Result<Pieces, String> {
        let file: File = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let mut joins = HashMap::with_capacity(file.model.merges.len());
        for (n, join) in file.model.merges.into_iter().enumerate() {
            let pair = match join {
                Join::Pair(a, b) => (a, b),
                Join::Line(line) => line.split_once(' ').map(|(a, b)| (a.to_string(), b.to_string())).ok_or("a join of one")?,
            };
            joins.insert(pair, n);
        }
        // Every byte has a letter that can be seen: its own if it has one, else the next one free.
        let seen = |b: u32| matches!(b, 33..=126 | 161..=172 | 174..=255);
        let mut free = 256;
        let letters = (0..256u32)
            .map(|b| {
                let n = if seen(b) { b } else { free };
                free += u32::from(!seen(b));
                char::from_u32(n).unwrap_or(' ')
            })
            .collect();
        Ok(Pieces { ids: file.model.vocab, joins, special: file.added_tokens.into_iter().map(|a| (a.content, a.id)).collect(), letters })
    }

    pub fn special(&self, name: &str) -> Result<u32, String> {
        self.special.get(name).copied().ok_or_else(|| format!("no piece called {name}"))
    }

    /// The pieces of one word. No space is put in front of it: the model was taught without.
    pub fn of(&self, word: &str) -> Vec<u32> {
        self.join(runs(word).into_iter().map(str::to_string))
    }

    /// The pieces of a word as it stands in a text: with the space before it, if there is one.
    pub fn after(&self, word: &str, space: bool) -> Vec<u32> {
        if !space {
            return self.of(word);
        }
        let kind = |c: char| (c.is_alphabetic(), c.is_numeric());
        let first = word.chars().next().map(kind);
        let (head, tail) = word.split_at(word.find(|c| Some(kind(c)) != first).unwrap_or(word.len()));
        self.join(std::iter::once(format!(" {head}")).chain(runs(tail).into_iter().map(str::to_string)))
    }

    fn join(&self, runs: impl Iterator<Item = String>) -> Vec<u32> {
        let mut out = Vec::new();
        for run in runs {
            let mut parts: Vec<String> = run.bytes().map(|b| self.letters[usize::from(b)].to_string()).collect();
            while let Some((_, at)) = (1..parts.len())
                .filter_map(|i| self.joins.get(&(parts[i - 1].clone(), parts[i].clone())).map(|rank| (*rank, i)))
                .min()
            {
                let tail = parts.remove(at);
                parts[at - 1].push_str(&tail);
            }
            out.extend(parts.iter().filter_map(|p| self.ids.get(p)));
        }
        out
    }
}

/// A word cut where letters, digits and signs meet, and before the end of "don't" and its like.
fn runs(word: &str) -> Vec<&str> {
    let kind = |c: char| if c.is_alphabetic() { 0 } else if c.is_numeric() { 1 } else { 2 };
    let mut out = Vec::new();
    let mut rest = word;
    while let Some(first) = rest.chars().next() {
        let short = ["'s", "'t", "'re", "'ve", "'m", "'ll", "'d"].iter().find(|s| rest.starts_with(**s)).map(|s| s.len());
        let end = short.unwrap_or_else(|| rest.find(|c| kind(c) != kind(first)).unwrap_or(rest.len()));
        out.push(&rest[..end]);
        rest = &rest[end..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_cut_where_its_kind_changes() {
        assert_eq!(runs("don't,"), ["don", "'t", ","]);
        assert_eq!(runs("9th."), ["9", "th", "."]);
        assert_eq!(runs("Bjørn"), ["Bjørn"]);
    }

    #[test]
    fn pairs_are_joined_in_the_order_they_were_learnt() {
        let json = r#"{"added_tokens":[{"id":9,"content":"[CLS]"}],
            "model":{"vocab":{"h":0,"e":1,"l":2,"o":3,"he":4,"ll":5,"hell":6},"merges":[["l","l"],["h","e"],"he ll"]}}"#;
        let pieces = Pieces::read(json).unwrap();
        assert_eq!(pieces.of("hello"), [6, 3]);
        assert_eq!(pieces.special("[CLS]"), Ok(9));
        assert!(pieces.special("[SEP]").is_err());
    }

    /// Every word in a list made with the model's own word cutter is cut the same here.
    #[test]
    #[ignore = "needs the model, and PIECES to be a list of words and their pieces"]
    fn as_the_model_was_taught() {
        let read = |f: String| std::fs::read_to_string(f).unwrap();
        let pieces = Pieces::read(&read(std::env::var("ERLE_TIDY").unwrap() + "/tokenizer.json")).unwrap();
        let list: Vec<(String, Vec<u32>)> = serde_json::from_str(&read(std::env::var("PIECES").unwrap())).unwrap();
        let other: Vec<_> = list.iter().filter(|(w, ids)| pieces.of(w) != *ids).map(|(w, _)| w).collect();
        assert!(other.is_empty(), "{other:?}");
    }
}
