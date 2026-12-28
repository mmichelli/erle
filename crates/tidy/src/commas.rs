//! Whether a comma is missing between two words, by what the typing model knows of the place.
//!
//! The model reads the line as it does for typing. What is added here is small enough to be a part
//! of the program: `commas.bin`, made by `scripts/commas.py` for `erle-typing-1` and no other.

const FILE: &[u8] = include_bytes!("commas.bin");
/// How many numbers there are about a place, and how many are made of them.
const SEES: usize = 768;
const MADE: usize = 256;

/// What `erle-typing-1` adds to "it is right". Another model has another number, and is not understood here.
const OF: f32 = -5.618_367;

/// A comma too many is worse than one too few.
const SURE: f32 = 0.93;
/// After a word that mostly has one.
const LIKELY: f32 = 0.6;
/// In a count that has a comma further on: "one two, three".
const COUNTED: f32 = 0.2;

/// Whoever writes "Hi Anna" means it so.
const GREETINGS: &[&str] = &["hi", "hey", "hello", "dear", "thanks"];
/// Whether a comma goes before these is a matter of taste.
const JOINS: &[&str] = &["and", "or", "nor"];
/// Words that answer before a sentence begins.
const ANSWERS: &[&str] = &["yes", "yeah", "no", "ok", "okay", "sorry", "well"];
const COUNT: &[&str] = &["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];

pub struct Commas {
    /// For each number that is made: its scale, what is added, and how much it weighs.
    made: Vec<[f32; 3]>,
    lean: f32,
    weights: &'static [u8],
}

impl Commas {
    /// None beside another typing model: then no comma is missed.
    pub fn of(keep_lean: f32) -> Option<Commas> {
        if keep_lean != OF {
            return None;
        }
        let (head, weights) = FILE.split_at((3 * MADE + 1) * 4);
        let head: Vec<f32> = head.as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
        assert_eq!(weights.len(), SEES * MADE);
        Some(Commas {
            made: (0..MADE).map(|n| [head[n], head[MADE + n], head[2 * MADE + n]]).collect(),
            lean: head[3 * MADE],
            weights,
        })
    }

    /// Whether one is missing after `word`, by what the model `sees` between it and `next`.
    pub fn missing(&self, word: &str, next: &str, sees: &[f32]) -> bool {
        let counted = is(COUNT, word) && next.ends_with(',') && is(COUNT, next);
        let enough = if counted {
            COUNTED
        } else if is(ANSWERS, word) {
            LIKELY
        } else {
            SURE
        };
        may(word, next) && self.likely(sees) > enough
    }

    fn likely(&self, sees: &[f32]) -> f32 {
        let sum: f32 = self.weights.as_chunks::<SEES>().0.iter().zip(&self.made).map(|(row, [scale, lean, weighs])| {
            let all: f32 = row.iter().zip(sees).map(|(w, x)| f32::from(w.cast_signed()) * x).sum();
            (all * scale + lean).max(0.0) * weighs
        }).sum();
        1.0 / (1.0 + (-sum - self.lean).exp())
    }
}

fn is(some: &[&str], word: &str) -> bool {
    some.contains(&&crate::bare(word)[..])
}

/// Whether a comma could stand there at all, and is not a matter of taste.
fn may(word: &str, next: &str) -> bool {
    let numbered = |word: &str| word.contains(|c: char| c.is_ascii_digit());
    word.ends_with(char::is_alphanumeric) && next.starts_with(char::is_alphanumeric) && !is(GREETINGS, word) && !is(JOINS, next) && !numbered(word) && !numbered(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_matter_of_taste_is_left_alone() {
        assert!(may("rains", "we"));
        for (word, next) in [("rains,", "we"), ("Hi", "Anna"), ("bread", "and"), ("rains", "(we"), ("3", "November"), ("yes!", "I")] {
            assert!(!may(word, next), "{word} {next}");
        }
    }

    #[test]
    fn the_numbers_are_all_there() {
        assert!(Commas::of(-5.0).is_none(), "beside another model it says nothing");
        let commas = Commas::of(OF).unwrap();
        assert!(commas.made.iter().flatten().all(|n| n.is_finite()));
        assert!((0.0..=1.0).contains(&commas.likely(&[0.0; SEES])));
    }
}
