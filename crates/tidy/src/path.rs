//! The likeliest reading of a whole line, not of each word by itself: a correction needs both the
//! words that were wrong and the "no, wait" that says so.

use serde::Deserialize;

/// What a word is, in the order the model was taught. The ones below are all this needs to name.
pub const KEEP: usize = 0;
const OPENER: std::ops::RangeInclusive<usize> = 1..=2;
pub const FILLER: std::ops::RangeInclusive<usize> = 3..=6;
pub const RESTART: std::ops::RangeInclusive<usize> = 7..=10;
pub const WRONG: std::ops::RangeInclusive<usize> = 11..=12;
const N: usize = 15;
const NEVER: f64 = f64::NEG_INFINITY;

#[derive(Deserialize)]
pub struct Weights {
    start: Vec<f64>,
    end: Vec<f64>,
    trans: Vec<Vec<f64>>,
}

pub struct Path {
    start: Vec<f64>,
    end: Vec<f64>,
    step: Vec<Vec<f64>>,
}

fn begins(to: usize) -> bool {
    matches!(to, 0 | 1 | 3 | 4 | 7 | 8 | 11)
}

/// What may follow what. A filler or restart that has begun has to end, and what was wrong has to
/// be followed by the words that take it back.
fn may(from: usize, to: usize) -> bool {
    match from {
        4 | 5 => matches!(to, 5 | 6),
        8 | 9 => matches!(to, 9 | 10),
        11 | 12 => matches!(to, 12 | 13),
        1 | 2 => to == 2 || begins(to),
        13 | 14 => to == 14 || begins(to),
        _ => begins(to),
    }
}

impl Path {
    /// `keeping` is what it costs to stop keeping words.
    pub fn new(w: &Weights, keeping: f64) -> Result<Path, String> {
        if w.start.len() != N || w.end.len() != N || w.trans.len() != N || w.trans.iter().any(|r| r.len() != N) {
            return Err("the numbers for the path are of another size".into());
        }
        let cost = |to: usize| if to == KEEP { 0.0 } else { keeping };
        // "So" and "well" at the start of a sentence are how somebody talks. They stay.
        let ok = |from: usize, to: usize| may(from, to) && !OPENER.contains(&to);
        Ok(Path {
            start: (0..N).map(|j| if ok(KEEP, j) { w.start[j] - cost(j) } else { NEVER }).collect(),
            end: (0..N).map(|j| if matches!(j, 4 | 5 | 8 | 9 | 11 | 12) { NEVER } else { w.end[j] }).collect(),
            step: (0..N)
                .map(|i| (0..N).map(|j| if ok(i, j) { w.trans[i][j] - if i == KEEP { cost(j) } else { 0.0 } } else { NEVER }).collect())
                .collect(),
        })
    }

    /// What each word is. A stretch that is not to be kept has to be `sure` enough as a whole.
    pub fn best(&self, words: &[&[f32]], sure: f64) -> Vec<usize> {
        let n = words.len();
        if n == 0 {
            return Vec::new();
        }
        let at = |t: usize, j: usize| f64::from(words[t][j]);
        let first: Vec<f64> = (0..N).map(|j| self.start[j] + at(0, j)).collect();
        // The one best path.
        let (mut score, mut back) = (first.clone(), vec![[0usize; N]; n]);
        for (t, back) in back.iter_mut().enumerate().skip(1) {
            score = (0..N)
                .map(|j| {
                    back[j] = best((0..N).map(|i| score[i] + self.step[i][j]));
                    score[back[j]] + self.step[back[j]][j] + at(t, j)
                })
                .collect();
        }
        let mut path = vec![best((0..N).map(|j| score[j] + self.end[j])); n];
        for t in (1..n).rev() {
            path[t - 1] = back[t][path[t]];
        }
        // How much of all there could be lies on paths that leave out the same stretch.
        let on = |t: usize, prev: &[f64]| -> Vec<f64> { (0..N).map(|j| at(t, j) + sum((0..N).map(|i| prev[i] + self.step[i][j]))).collect() };
        let mut ahead = vec![first];
        for t in 1..n {
            ahead.push(on(t, &ahead[t - 1]));
        }
        let mut behind = vec![self.end.clone(); n];
        for t in (0..n - 1).rev() {
            behind[t] = (0..N).map(|i| sum((0..N).map(|j| self.step[i][j] + at(t + 1, j) + behind[t + 1][j]))).collect();
        }
        let all = sum((0..N).map(|j| ahead[n - 1][j] + self.end[j]));
        let mut a = 0;
        while a < n {
            if path[a] == KEEP {
                a += 1;
                continue;
            }
            let b = (a..n).find(|&t| path[t] == KEEP).unwrap_or(n);
            let mut out = ahead[a].clone();
            out[KEEP] = NEVER;
            for t in a + 1..b {
                out = on(t, &out);
                out[KEEP] = NEVER;
            }
            let share = (sum((0..N).map(|j| out[j] + behind[b - 1][j])) - all).exp();
            // Not a number is not sure either.
            if share.is_nan() || share < sure {
                path[a..b].fill(KEEP);
            }
            a = b;
        }
        path
    }
}

fn best(of: impl Iterator<Item = f64>) -> usize {
    of.enumerate().fold((0, NEVER), |top, one| if one.1 > top.1 { one } else { top }).0
}

/// The logarithm of a sum, from logarithms.
fn sum(of: impl Iterator<Item = f64>) -> f64 {
    of.fold(NEVER, |a, b| {
        let (high, low) = (a.max(b), a.min(b));
        if low == NEVER { high } else { high + (low - high).exp().ln_1p() }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(keeping: f64) -> Path {
        Path::new(&Weights { start: vec![0.0; N], end: vec![0.0; N], trans: vec![vec![0.0; N]; N] }, keeping).unwrap()
    }
    fn says(list: &[(usize, f32)]) -> Vec<Vec<f32>> {
        list.iter().map(|&(j, by)| (0..N).map(|k| if k == j { by } else { 0.0 }).collect()).collect()
    }
    fn best(path: &Path, list: &[(usize, f32)], sure: f64) -> Vec<usize> {
        let said = says(list);
        path.best(&said.iter().map(|s| &s[..]).collect::<Vec<_>>(), sure)
    }

    #[test]
    fn what_was_wrong_needs_the_words_that_take_it_back() {
        // "Tuesday" called wrong, and nothing after it that says so.
        assert_eq!(best(&path(0.0), &[(0, 9.0), (11, 9.0), (0, 20.0)], 0.5), [0, 0, 0]);
        assert_eq!(best(&path(0.0), &[(0, 9.0), (11, 9.0), (13, 9.0), (0, 9.0)], 0.5), [0, 11, 13, 0]);
    }

    #[test]
    fn a_guess_is_not_enough() {
        let guess = [(0, 9.0), (3, 1.5), (0, 9.0)];
        assert_eq!(best(&path(0.0), &guess, 0.3), [0, 3, 0]);
        assert_eq!(best(&path(0.0), &guess, 0.95), [0, 0, 0]);
        assert_eq!(best(&path(9.0), &guess, 0.0), [0, 0, 0], "keeping costs nothing, the rest does");
    }

    #[test]
    fn the_way_somebody_begins_is_theirs() {
        assert_eq!(best(&path(0.0), &[(1, 9.0), (0, 9.0)], 0.0), [0, 0]);
    }
}
