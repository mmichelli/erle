//! The second model for typing, which says more than which word was meant.
//!
//! Of every word it says whether it stands, is one too many, is one word with the next, was meant
//! to be another, or is two; and which sign or small word is missing after it. What it says is
//! believed only where it is sure, and a word only where it is spelt or sounds nearly like the
//! one that stands there, or is another form of it.
//!
//! What it wants done to a line is done, and the line is read again, a few times over. Every word
//! remembers which of the written ones it came from, so what is told is what to change in the text.

use crate::pieces::Pieces;
use crate::whole::Ready;
use crate::typing::{self as shared, Fix, Fours, Slip, AT_ONCE, PASSES, SPOKEN, WORDS};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use tract_linalg::multithread::{multithread_tract_scope, Executor};
use tract_onnx::prelude::*;

/// How sure it has to be.
///
/// Of another word where a word stands that exists, where none does, of a small word for a small
/// one, of another form of the same word, and of a word that only sounds like what is written.
const KNOWN: f32 = 0.9;
const NEW: f32 = 0.5;
const SMALL: f32 = 0.96;
const FORM: f32 = 0.96;
const AGREES: f32 = 0.8;
const HEARD: f32 = 0.8;
/// Where it is not that sure, and at least this sure, the writer is asked: "Are you sure?" Of a small word it is hardly
/// ever right to ask. Chosen on one half of pupils' texts and of right ones, and checked on the other.
const ASK_KNOWN: f32 = 0.3;
const ASK_FORM: f32 = 0.7;
const NEVER: f32 = 1.0;
/// What is no word, and is less likely than this to be the likeliest one: it is a guess, and Fix all leaves it.
const GUESS: f32 = 0.7;
/// How sure it is of a word with a capital that no mistake is in it. In right texts 743 of 743 such words that no
/// dictionary had were names, and in pupils' texts 140 of 160.
const NAME: f32 = 0.98;
/// How likely another word has to be, beside the likeliest, for the writer to be asked which, and how many are shown. Of
/// the words that pupils wrote, the likeliest was right in fewer than half of these. After the third it is hardly ever right.
const OR: f32 = 0.1;
const OTHERS: usize = 2;
/// Whatever stands there, its word is at least this likely.
const LEAST: f32 = 0.2;
const LEAST_DOUBT: f32 = 0.05;
/// Two words written as one, how likely the two are at least, and one word written as two.
const TWO: f32 = 0.6;
const BOTH: f32 = 0.35;
const ONE: f32 = 0.8;
const ONE_WORD: f32 = 0.3;
/// A word too many: when it is the one before it again, and when not.
const TWICE: f32 = 0.6;
const EXTRA: f32 = 0.7;
/// What is missing after a word, or is a comma too many, or a comma where a sentence ends.
const COMMA: f32 = 0.8;
const STOP: f32 = 0.9;
const ASK: f32 = 0.7;
const ADD: f32 = 0.85;
/// A small word that may be missing is asked about.
const ASK_ADD: f32 = 0.7;
const NO_COMMA: f32 = 0.97;
const SPLICE: f32 = 0.7;

/// What it says of a word: it stands, is too much, is one with the next, is another, is two.
const WHAT: usize = 5;
/// The answers of the first and the second word that are looked at, the likeliest first.
const FIRST: usize = 8;
const SECOND: usize = 3;
/// What it calls a comma that should not be there.
const NOT_A_COMMA: &str = "no,";
/// Small words that are missed at the end of a line too: "I'll tell".
const AT_THE_END: &[&str] = &["it", "you", "me"];

pub struct Mending {
    pieces: Pieces,
    layers: Arc<TypedRunnableModel>,
    hands: Executor,
    table: Fours,
    /// The row of the table that each answer has: "it is right" first, and then the words.
    rows: Vec<usize>,
    lean: Vec<f32>,
    rules: Rules,
    /// What was read before, and what came of it.
    kept: Mutex<HashMap<Part, Vec<Now>>>,
    /// How many of those to keep. None, unless it is asked for: they hold what somebody wrote.
    most: usize,
    /// How many pieces of words to read at once.
    at_once: usize,
}

/// When what it says is believed.
struct Rules {
    /// The words it can answer with. The first is none: "it is right".
    words: Vec<String>,
    place: HashMap<String, usize>,
    alike: HashMap<String, HashSet<String>>,
    /// Forms of a word that no rule makes: "went" for "go".
    kin: HashMap<String, HashSet<String>>,
    /// What can be missing after a word: nothing, a sign, "no,", and the small words.
    signs: Vec<String>,
}

#[derive(Deserialize)]
struct File {
    wide: usize,
    rows: usize,
    keep: usize,
    words: Vec<(String, usize, f32)>,
    keep_lean: f32,
    alike: HashMap<String, HashSet<String>>,
    kin: HashMap<String, HashSet<String>>,
    signs: Vec<String>,
    pieces: serde_json::Value,
}

/// A word as it is now, and the written ones it came from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Now {
    word: String,
    /// Other words that were nearly as likely, without the signs around them.
    or: Vec<String>,
    /// It stands for something that is no word, and is a guess.
    guess: bool,
    /// It has a capital, and is surely no mistake.
    name: bool,
    /// What it may have to be, while it stands as it was written: likelier than not, and not sure enough to say so.
    doubt: Vec<String>,
    from: usize,
    to: usize,
}

/// All that an answer hangs on: the words, whether they begin the line, and the word after them.
#[derive(PartialEq, Eq, Hash)]
struct Part {
    words: Vec<Now>,
    begins: bool,
    beyond: Option<String>,
}

/// What the model says of one word.
struct Says {
    what: Vec<f32>,
    sign: Vec<f32>,
    /// The likeliest words with how likely each is, where they are needed.
    first: Vec<(f32, usize)>,
    second: Vec<(f32, usize)>,
}

/// A written word and where it stands, in characters.
struct Written<'a> {
    start: usize,
    end: usize,
    word: &'a str,
}

impl Mending {
    pub fn of(layers: &[u8], table: Vec<u8>, words: &[u8], small: bool) -> Result<Mending, String> {
        let file: File = serde_json::from_slice(words).map_err(|e| format!("{WORDS}: {e}"))?;
        let table = Fours::read(table, file.rows, file.wide)?;
        if !file.wide.is_multiple_of(16) || file.keep >= file.rows || file.words.iter().any(|w| w.1 >= file.rows) || file.signs.is_empty() {
            return Err(format!("{WORDS}: a word outside the table"));
        }
        Ok(Mending {
            pieces: Pieces::read(&file.pieces.to_string()).map_err(|e| format!("{WORDS}: {e}"))?,
            layers: shared::layers(layers, file.wide, 3, small)?,
            hands: Executor::multithread_with_name(shared::threads(), "typing"),
            table,
            rows: std::iter::once(file.keep).chain(file.words.iter().map(|w| w.1)).collect(),
            lean: std::iter::once(file.keep_lean).chain(file.words.iter().map(|w| w.2)).collect(),
            rules: Rules {
                place: file.words.iter().enumerate().map(|(n, w)| (w.0.to_lowercase(), n + 1)).collect(),
                words: std::iter::once(String::new()).chain(file.words.into_iter().map(|w| w.0)).collect(),
                alike: file.alike,
                kin: file.kin,
                signs: file.signs,
            },
            kept: Mutex::default(),
            most: 0,
            at_once: AT_ONCE,
        })
    }

    /// What to put right in `text`, in the order it stands. Lines are read apart.
    pub fn fixes(&self, text: &str) -> Result<Vec<Fix>, String> {
        let mut out = Vec::new();
        let mut at = 0;
        for line in text.split('\n') {
            let written = written(line, at);
            let mut now: Vec<Now> = Vec::new();
            for (n, w) in written.iter().enumerate() {
                let word = w.word.replace('’', "'");
                let word = shared::apart_at_a_stop(&word, |w| self.rules.place.contains_key(w)).unwrap_or(word);
                now.extend(word.split(' ').map(|word| Now { word: word.into(), or: Vec::new(), guess: false, name: false, doubt: Vec::new(), from: n, to: n + 1 }));
            }
            for _ in 0..PASSES {
                let next = self.pass(&now)?;
                if next == now {
                    break;
                }
                now = next;
            }
            out.extend(self.rules.told(&written, &now));
            at += line.chars().count() + 1;
        }
        Ok(out)
    }

    /// The line as the model wants it, read once.
    fn pass(&self, now: &[Now]) -> Result<Vec<Now>, String> {
        let mut out = Vec::with_capacity(now.len());
        let mut from = 0;
        while from < now.len() {
            let to = self.reach(now, from);
            let first = now[from].from;
            let moved = |n: &Now, by: usize| Now { from: n.from + by, to: n.to + by, ..n.clone() };
            let words = now[from..to].iter().map(|n| Now { from: n.from - first, to: n.to - first, ..n.clone() }).collect();
            let part = Part { words, begins: from == 0, beyond: now.get(to).map(|n| n.word.clone()) };
            out.extend(self.read(part)?.iter().map(|n| moved(n, first)));
            from = to;
        }
        Ok(out)
    }

    /// One part, or what came of it the last time.
    fn read(&self, part: Part) -> Result<Vec<Now>, String> {
        if let Some(before) = self.kept.lock().unwrap_or_else(|e| e.into_inner()).get(&part) {
            return Ok(before.clone());
        }
        let words: Vec<&str> = part.words.iter().map(|n| &n.word[..]).collect();
        let done = self.rules.judge(&part.words, &self.ask(&words)?, part.begins, part.beyond.as_deref());
        if self.most > 0 {
            let mut kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
            if kept.len() >= self.most {
                kept.clear();
            }
            kept.insert(part, done.clone());
        }
        Ok(done)
    }

    /// Keeps what was read, up to so many parts, so that the same is not read twice. With smaller parts less is read
    /// again when somebody writes on, and the model sees less around each word.
    pub fn remember(&mut self, most: usize, at_once: usize) {
        self.most = most;
        self.at_once = at_once.clamp(8, AT_ONCE);
    }

    /// How far can be read at once: to the end of a sentence, if there is one in the second half.
    fn reach(&self, now: &[Now], from: usize) -> usize {
        let (mut long, mut to) = (2, from);
        while to < now.len() {
            long += shared::cut(&self.pieces, &now[to].word, to > from).0.len();
            if long > self.at_once && to > from {
                let ends = |n: &usize| now[*n].word.ends_with(['.', '?', '!']);
                return (from + (to - from) / 2..to).rev().find(ends).map_or(to, |n| n + 1);
            }
            to += 1;
        }
        to
    }

    /// What is said of the beginning of the line, and then of each word.
    fn ask(&self, words: &[&str]) -> Result<Vec<Says>, String> {
        let (mut ids, mut first, mut last) = (vec![self.pieces.special("[CLS]")?], vec![0i64], vec![0i64]);
        for (n, word) in words.iter().enumerate() {
            let (mut cut, at) = shared::cut(&self.pieces, word, n > 0);
            // One word can be longer than all that is read at once.
            cut.truncate(self.at_once - 2);
            if cut.is_empty() {
                cut.push(self.pieces.special("[UNK]")?);
            }
            first.push((ids.len() + at.min(cut.len() - 1)) as i64);
            ids.extend(cut);
            last.push(ids.len() as i64 - 1);
        }
        let after: Vec<i64> = first.iter().skip(1).copied().chain([ids.len() as i64]).collect();
        ids.push(self.pieces.special("[SEP]")?);

        let wide = self.table.wide;
        let mut x = Vec::with_capacity(ids.len() * wide);
        ids.iter().for_each(|&i| x.extend(self.table.row(i as usize)));
        let x = tract_ndarray::Array3::from_shape_vec((1, ids.len(), wide), x).map_err(|e| e.to_string())?;
        let at = |of: Vec<i64>| TValue::from(tract_ndarray::Array1::from_vec(of).into_tensor());
        let asked = tvec![x.into_tensor().into(), at(first), at(last), at(after)];
        let out = multithread_tract_scope(self.hands.clone(), || self.layers.run(asked)).map_err(|e| e.to_string())?;
        let answer = |n: usize, wide: usize| -> Result<Vec<Vec<f32>>, String> {
            let all = out[n].try_as_plain_ram().and_then(|p| p.as_slice::<f32>()).map_err(|e| e.to_string())?;
            if all.len() != (words.len() + 1) * wide || all.iter().any(|v| !v.is_finite()) {
                return Err("the typing model answered something else".into());
            }
            Ok(all.chunks_exact(wide).map(<[f32]>::to_vec).collect())
        };
        let (what, sign) = (answer(0, WHAT)?, answer(1, self.rules.signs.len())?);
        let (one, two) = (answer(2, wide)?, answer(3, wide)?);
        let mut says: Vec<Says> = what
            .into_iter()
            .zip(sign)
            .map(|(what, sign)| Says { what: shares(what), sign: shares(sign), first: Vec::new(), second: Vec::new() })
            .collect();
        // Going through all the words takes longest, and most words simply stand.
        let first: Vec<usize> = (1..says.len()).filter(|&n| says[n].wants_a_word()).collect();
        let second: Vec<usize> = first.iter().copied().filter(|&n| says[n].what[4] > TWO).collect();
        let states: Vec<&[f32]> = first.iter().map(|&n| &one[n][..]).chain(second.iter().map(|&n| &two[n][..])).collect();
        let mut likely = self.likely(&states).into_iter();
        for n in first {
            says[n].first = likely.next().unwrap_or_default();
        }
        for n in second {
            says[n].second = likely.next().unwrap_or_default().into_iter().take(SECOND).collect();
        }
        Ok(says)
    }

    /// The likeliest answers for each of these states.
    fn likely(&self, states: &[&[f32]]) -> Vec<Vec<(f32, usize)>> {
        if states.is_empty() {
            return Vec::new();
        }
        let ready: Vec<Ready> = states.iter().filter_map(|state| Ready::of(state)).collect();
        let part = self.rows.len().div_ceil(shared::threads());
        let score = |some: (&[usize], &[f32])| -> Vec<Vec<f32>> {
            ready.iter().map(|state| some.0.iter().zip(some.1).map(|(&row, lean)| self.table.times(row, state) + lean).collect()).collect()
        };
        let parts = self.rows.chunks(part).zip(self.lean.chunks(part));
        // A browser has no other thread to give it to.
        let parts: Vec<Vec<Vec<f32>>> = if part >= self.rows.len() {
            parts.map(score).collect()
        } else {
            std::thread::scope(|work| {
                let at_work: Vec<_> = parts.map(|some| work.spawn(move || score(some))).collect();
                at_work.into_iter().map(|w| w.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
            })
        };
        (0..states.len())
            .map(|n| {
                let p = shares(parts.iter().flat_map(|part| part[n].iter().copied()).collect());
                let mut order: Vec<usize> = (0..p.len()).collect();
                order.select_nth_unstable_by(FIRST, |&x, &y| p[y].total_cmp(&p[x]));
                order.truncate(FIRST);
                order.sort_by(|&x, &y| p[y].total_cmp(&p[x]));
                order.into_iter().map(|n| (p[n], n)).collect()
            })
            .collect()
    }

}

impl Rules {
    /// The words as they are to be. `beyond` is the word after the last of them, if there is one.
    fn judge(&self, now: &[Now], says: &[Says], begins: bool, beyond: Option<&str>) -> Vec<Now> {
        let word = |n: usize| now.get(n).map(|n| &n.word[..]);
        let mut out: Vec<Now> = now.to_vec();
        let mut capitals = Vec::new();
        for (i, say) in says.iter().skip(1).enumerate() {
            if out[i].word.is_empty() {
                continue;
            }
            out[i].doubt.clear();
            out[i].name = false;
            if let Some(w) = Core::of(&now[i].word) {
                out[i].name = say.what[0] > NAME && w.bare.starts_with(char::is_uppercase) && w.bare.contains(char::is_lowercase);
                let next = now.get(i + 1).and_then(|n| Core::of(&n.word));
                let before = i.checked_sub(1).and_then(|n| Core::of(&now[n].word));
                if let Some(done) = self.reword(&w, say, before.as_ref(), next.as_ref(), i) {
                    match done {
                        Done::Gone => {
                            if !w.tail.is_empty() {
                                out[i - 1].word.push_str(w.tail);
                                out[i - 1].to = out[i].to;
                            }
                            out[i].word.clear();
                            continue;
                        }
                        Done::WithTheNext(one) => {
                            out[i].word = one;
                            out[i].to = out[i + 1].to;
                            out[i + 1].word.clear();
                            continue;
                        }
                        Done::Two(two) => {
                            out[i].word = two;
                            continue;
                        }
                        Done::Another(one, or, guess) => {
                            out[i].word = one;
                            out[i].guess = guess;
                            out[i].or = or;
                        }
                        Done::Doubted(words) => out[i].doubt = words,
                    }
                }
            }
            let next = word(i + 1).or(beyond.filter(|_| i + 1 == now.len()));
            if let Some((with, ends)) = self.signed(&out[i].word, say, next) {
                out[i].word = with;
                if ends {
                    capitals.push(i + 1);
                }
            } else if out[i].word == now[i].word && out[i].doubt.is_empty() {
                out[i].doubt.extend(self.may_lack(&now[i].word, say, next));
            }
        }
        for i in capitals {
            // The stop and the capital after it are one thing to put right.
            if let Some([end, next]) = out.get_mut(i - 1..=i) {
                next.word = capital(&next.word);
                (end.to, next.from) = (end.to.max(next.to), next.from.min(end.from));
            }
        }
        if let Some(small) = says.first().filter(|_| begins).and_then(|say| self.missing(say)) {
            let starts = |w: &str, of: fn(char) -> bool| w.chars().next().is_some_and(of);
            let first = &out[0].word;
            out[0].word = if starts(&now[0].word, char::is_uppercase) {
                let is_i = first.strip_prefix('I').is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'));
                format!("{} {}", capital(small), if is_i { first.clone() } else { uncapital(first) })
            } else {
                format!("{small} {first}")
            };
        }
        out.into_iter()
            .flat_map(|n| n.word.split_whitespace().map(|word| Now { word: word.into(), or: n.or.clone(), guess: n.guess, name: n.name, doubt: n.doubt.clone(), from: n.from, to: n.to }).collect::<Vec<_>>())
            .collect()
    }

    /// What to do with a word, if anything.
    fn reword(&self, w: &Core, say: &Says, before: Option<&Core>, next: Option<&Core>, at: usize) -> Option<Done> {
        let bare = w.bare.to_lowercase();
        let bare = bare.trim_end_matches('\'');
        let stands = self.place.get(bare).copied();
        let bald = bare.replace('\'', "");
        let again = before.is_some_and(|b| b.bare.to_lowercase() == bare);
        let doubled = again && before.is_some_and(|b| b.tail.is_empty());
        let enough = if doubled { TWICE } else { EXTRA };
        if at > 0 && say.what[1] > enough && (again || self.is_small(bare)) {
            return Some(Done::Gone);
        }
        if let Some(next) = next.filter(|_| say.what[2] > ONE && w.tail.is_empty()) {
            let both = format!("{bare}{}", next.bare.to_lowercase()).replace('\'', "");
            let one = say.first.iter().find(|(p, n)| *n > 0 && *p > ONE_WORD && shared::apart(&both, &self.words[*n].to_lowercase().replace('\'', "")) <= 1);
            if let Some((_, n)) = one.filter(|_| next.lead.is_empty()) {
                return Some(Done::WithTheNext(format!("{}{}{}", w.lead, cased(&self.words[*n], w.bare), next.tail)));
            }
        }
        if say.what[4] > TWO && stands.is_none() && bare.chars().count() > 2 {
            let ways = say.first.iter().take(3).flat_map(|x| say.second.iter().take(2).map(move |y| (x, y)));
            let near = |a: usize, b: usize| {
                let two = format!("{}{}", self.words[a], self.words[b]).to_lowercase().replace('\'', "");
                shared::apart(&bald, &two) <= (bare.chars().count() / 4).max(1)
            };
            let two = ways.filter(|(x, y)| x.1 > 0 && y.1 > 0 && x.0 * y.0 > BOTH).find(|(x, y)| near(x.1, y.1));
            if let Some((x, y)) = two {
                return Some(Done::Two(format!("{}{} {}{}", w.lead, cased(&self.words[x.1], w.bare), self.words[y.1], w.tail)));
            }
        }
        let right = say.what[0] + stands.map_or(0.0, |s| say.what[3] * say.first.iter().filter(|(_, n)| *n == s).map(|(p, _)| p).sum::<f32>());
        let (p, meant, (enough, ask)) = say.first.iter().find_map(|&(p, n)| {
            let meant = &self.words[n];
            let small = meant.to_lowercase();
            let enough = (n > 0 && small != bare).then(|| self.enough(bare, &small, stands.is_some(), w.bare))??;
            Some((p * say.what[3], meant, enough))
        })?;
        let part = p / (p + right + 1e-9);
        let sure = part > enough && p > LEAST;
        if !sure && (part <= ask || p <= LEAST_DOUBT) {
            return None;
        }
        let mut or = Vec::new();
        if !shared::agrees(bare, &meant.to_lowercase()) {
            let likely = say.first.iter().filter(|(q, n)| *n > 0 && q * say.what[3] > OR * p).map(|(_, n)| &self.words[*n]);
            let others = likely.filter(|other| {
                let small = other.to_lowercase();
                small != bare && small != meant.to_lowercase() && self.enough(bare, &small, stands.is_some(), w.bare).is_some()
            });
            or.extend(others.take(OTHERS).map(|other| cased(other, w.bare)));
        }
        if !sure {
            or.insert(0, cased(meant, w.bare));
            return Some(Done::Doubted(or));
        }
        Some(Done::Another(format!("{}{}{}", w.lead, cased(meant, w.bare), w.tail), or, stands.is_none() && p < GUESS))
    }

    /// How sure it has to be to put `b` for `a`, and how sure to ask, or nothing if it never may.
    fn enough(&self, a: &str, b: &str, stands: bool, written: &str) -> Option<(f32, f32)> {
        let (x, y) = (a.replace('\'', ""), b.replace('\'', ""));
        if SPOKEN.iter().any(|&(p, q)| (x == p && y == q) || (x == q && y == p)) {
            return None;
        }
        if shared::agrees(a, b) {
            return Some((AGREES, NEVER));
        }
        let or_new = |known| if stands { known } else { (NEW, NEVER) };
        if self.is_form(a, b) {
            // What is no word is only misspelt.
            Some(or_new((FORM, ASK_FORM)))
        } else if shared::close(&self.alike, a, b) {
            Some(or_new((KNOWN, ASK_KNOWN)))
        } else if self.is_small(a) && self.is_small(b) {
            Some(or_new((SMALL, NEVER)))
        } else if !stands && written.chars().all(|c| !c.is_uppercase()) && heard(&x, b) {
            Some((HEARD, NEVER))
        } else {
            None
        }
    }

    /// The word with what is missing after it, and whether a sentence ends there now.
    fn signed(&self, word: &str, say: &Says, next: Option<&str>) -> Option<(String, bool)> {
        let (p, sign) = self.most(&say.sign);
        let ends = |sign: &str| matches!(sign, "." | "?" | "!");
        let open = word.ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '\''));
        let letter = next.is_some_and(|w| w.starts_with(char::is_alphabetic));
        let short = word.strip_suffix(',');
        if !(open || sign == "?" && word.ends_with('.') || short.is_some() && (ends(sign) || sign == NOT_A_COMMA)) {
            return None;
        }
        match sign {
            _ if ends(sign) && short.is_some() => (letter && p > SPLICE).then(|| (format!("{}{sign}", short.unwrap_or(word)), true)),
            "," => (letter && p > COMMA).then(|| (format!("{word},"), false)),
            "?" => (p > ASK).then(|| (format!("{}?", word.trim_end_matches('.')), false)),
            "." | "!" => (next.is_some() && p > STOP).then(|| (format!("{word}{sign}"), false)),
            NOT_A_COMMA => short.filter(|_| p > NO_COMMA).map(|w| (w.to_string(), false)),
            _ => (p > ADD && (next.is_some() || AT_THE_END.contains(&sign))).then(|| (format!("{word} {}", if sign == "i" { "I".into() } else { cased(sign, "a") }), false)),
        }
    }

    /// The word with a small one after it that may be missing.
    fn may_lack(&self, word: &str, say: &Says, next: Option<&str>) -> Option<String> {
        let (p, small) = self.most(&say.sign);
        let bare = Core::of(word).filter(|w| w.tail.is_empty())?.bare;
        let there = next.is_some_and(|w| w.starts_with(char::is_alphabetic) && w.to_lowercase() != small) || next.is_none() && AT_THE_END.contains(&small);
        (p > ASK_ADD && self.is_small(small) && there).then(|| format!("{bare} {}", if small == "i" { "I".into() } else { cased(small, "a") }))
    }

    /// The small word that is missing before the first.
    fn missing(&self, say: &Says) -> Option<&str> {
        let n = (0..say.sign.len()).rev().max_by(|&x, &y| say.sign[x].total_cmp(&say.sign[y]))?;
        Some(&self.signs[n][..]).filter(|w| self.is_small(w) && say.sign[n] > ADD)
    }

    /// The likeliest of what can be missing, other than nothing.
    fn most(&self, p: &[f32]) -> (f32, &str) {
        (1..p.len()).rev().max_by(|&x, &y| p[x].total_cmp(&p[y])).map_or((0.0, ""), |n| (p[n], &self.signs[n]))
    }

    fn is_small(&self, word: &str) -> bool {
        word != NOT_A_COMMA && word.starts_with(char::is_alphabetic) && self.signs.iter().any(|s| s == word)
    }

    /// Whether both are forms of the same word: "decide" and "decided", "go" and "went".
    fn is_form(&self, a: &str, b: &str) -> bool {
        if let Some(kin) = self.kin.get(a) {
            return kin.contains(b);
        }
        let known = |w: &str| self.place.contains_key(w);
        if b == a || b.chars().count() < 3 || !known(b) || a.chars().count() < 4 && !["ask", "use", "try", "run"].contains(&a) {
            return false;
        }
        let without_last = |w: &str| w.chars().take(w.chars().count().saturating_sub(1)).collect::<String>();
        let mut roots = vec![a.to_string()];
        for end in ["ing", "ed", "es", "s", "d", "ly"] {
            let Some(root) = a.strip_suffix(end).filter(|r| r.chars().count() > 2) else { continue };
            let mut back = root.chars().rev();
            if back.next() == back.next() {
                roots.push(without_last(root));
            }
            roots.extend([root.to_string(), format!("{root}e")]);
        }
        if a.ends_with("ies") || a.ends_with("ied") {
            roots.push(format!("{}y", &a[..a.len() - 3]));
        }
        roots.iter().filter(|r| known(r)).any(|root| {
            let last: String = root.chars().rev().take(1).collect();
            let short = without_last(root);
            let ends = ["", "s", "es", "ed", "d", "ing"].iter().any(|end| b.strip_prefix(&root[..]) == Some(end));
            let twice = ["ed", "ing"].iter().any(|end| b == format!("{root}{last}{end}"));
            ends || twice || b == format!("{short}ing") || last == "y" && (b == format!("{short}ies") || b == format!("{short}ied"))
        })
    }

    /// What is different now from what was written.
    fn told(&self, written: &[Written], now: &[Now]) -> Vec<Fix> {
        let mut out = Vec::new();
        let (mut at, mut n) = (0, 0);
        while at < written.len() {
            // The words that came from the same ones are one thing to put right.
            let (from, mut to) = (n, at + 1);
            while n < now.len() && now[n].from < to {
                to = to.max(now[n].to);
                n += 1;
            }
            let is: Vec<&str> = now[from..n].iter().map(|n| &n.word[..]).collect();
            let was = &written[at..to];
            if was.iter().map(|w| w.word.replace('’', "'")).ne(is.iter().map(|w| w.to_string())) {
                let (before, after) = (at.checked_sub(1).map(|n| &written[n]), written.get(to));
                let mut fix = self.fix(was, &is, before, after);
                if let (1, [Now { word, or, guess, .. }]) = (was.len(), &now[from..n]) {
                    if let Some(core) = Core::of(word) {
                        // The same signs stand around them.
                        let others = or.iter().map(|or| self.fix(was, &[&format!("{}{or}{}", core.lead, core.tail)], before, after));
                        if *guess && fix.slip == Slip::Spelling {
                            fix.slip = Slip::Guess;
                        }
                        fix.or = others.filter(|o| (o.start, o.end) == (fix.start, fix.end) && o.to != fix.to).map(|o| o.to).collect();
                    }
                }
                out.push(fix);
            } else if let (1, [Now { word, doubt, name, .. }]) = (was.len(), &now[from..n]) {
                let (before, after) = (at.checked_sub(1).map(|n| &written[n]), written.get(to));
                if let Some(core) = Core::of(word) {
                    let mut others = doubt.iter().map(|or| self.fix(was, &[&format!("{}{or}{}", core.lead, core.tail)], before, after));
                    if let Some(first) = others.next() {
                        let or = others.filter(|o| (o.start, o.end) == (first.start, first.end)).map(|o| o.to).collect();
                        out.push(Fix { slip: Slip::Doubt, or, ..first });
                    } else if *name {
                        let start = was[0].start + core.lead.chars().count();
                        out.push(Fix { start, end: start + core.bare.chars().count(), to: core.bare.into(), slip: Slip::Name, or: Vec::new() });
                    }
                }
            }
            at = to;
        }
        out
    }

    fn fix(&self, was: &[Written], is: &[&str], before: Option<&Written>, after: Option<&Written>) -> Fix {
        let (mut start, mut end) = (was[0].start, was[was.len() - 1].end);
        if is.is_empty() {
            // The space beside it goes with it.
            match (before, after) {
                (Some(before), _) => start = before.end,
                (None, Some(after)) => end = after.start,
                (None, None) => {}
            }
            return Fix { start, end, to: String::new(), slip: Slip::Extra, or: Vec::new() };
        }
        let words: Vec<&str> = was.iter().map(|w| w.word).collect();
        let slip = self.slip(&words, is);
        // The space may have been another, or more than one, so only one word is cut to its letters.
        let curly = words.iter().any(|w| w.contains('’'));
        let mut to = is.join(" ");
        if curly {
            to = to.replace('\'', "’");
        }
        let sign = |c: &char| !c.is_alphanumeric();
        let (first, last) = (words[0], words[words.len() - 1]);
        let lead = first.chars().zip(to.chars()).take_while(|(a, b)| a == b && sign(a)).count();
        let long = to.chars().count();
        let room = long.min(end - start) - lead;
        let tail = last.chars().rev().zip(to.chars().rev()).take(room).take_while(|(a, b)| a == b && sign(a)).count();
        Fix { start: start + lead, end: end - tail, to: to.chars().skip(lead).take(long - lead - tail).collect(), slip, or: Vec::new() }
    }

    fn slip(&self, was: &[&str], is: &[&str]) -> Slip {
        let bare = |w: &str| Core::of(&w.replace('’', "'")).map_or_else(|| w.to_lowercase(), |c| c.bare.to_lowercase());
        let bald = |words: &[&str]| words.iter().map(|w| bare(w).replace('\'', "")).collect::<String>();
        let (a, b): (Vec<String>, Vec<String>) = (was.iter().map(|w| bare(w)).collect(), is.iter().map(|w| bare(w)).collect());
        if is.len() < was.len() {
            return if b.iter().all(|w| a.contains(w)) { Slip::Extra } else { Slip::One };
        }
        if is.len() > was.len() {
            // "went home" has its own word still, and "alot" is in two.
            let added = b.iter().filter(|w| !a.contains(w)).all(|w| self.is_small(w)) && a.iter().any(|w| b.contains(w));
            let (x, y) = (bald(was), bald(is));
            let parted = x == y || !added && shared::apart(&x, &y) <= (x.chars().count() / 4).max(1);
            return if parted { Slip::Space } else { Slip::Missing };
        }
        if was.iter().zip(is).any(|(x, y)| x.ends_with(',') && y.ends_with(['.', '?', '!'])) {
            return Slip::Stop;
        }
        if a == b {
            let sign = |words: &[&str]| words.iter().map(|w| w.chars().rev().find(|c| !matches!(c, '"' | '”' | ')'))).collect::<Vec<_>>();
            let changed = sign(was).into_iter().zip(sign(is)).find(|(x, y)| x != y);
            return match changed {
                Some((_, Some(','))) => Slip::Comma,
                Some((_, Some('?'))) => Slip::Ask,
                Some((_, Some('.' | '!'))) => Slip::Stop,
                Some((Some(','), _)) => Slip::NoComma,
                _ => Slip::Other,
            };
        }
        if bald(was) == bald(is) {
            return Slip::Mark;
        }
        let other = a.iter().zip(&b).find(|(x, y)| x != y);
        match other {
            Some((x, y)) if shared::agrees(x, y) => Slip::Agree,
            Some((x, y)) if self.alike.get(x).is_some_and(|words| words.contains(y)) => Slip::Alike,
            Some((x, _)) if self.place.contains_key(x) => Slip::Other,
            _ => Slip::Spelling,
        }
    }
}

impl Says {
    /// Whether anything it can say of this word needs one from the table.
    fn wants_a_word(&self) -> bool {
        self.what[2] > ONE || self.what[3] > LEAST || self.what[4] > TWO
    }
}

/// What is done to a word.
enum Done {
    Gone,
    WithTheNext(String),
    Two(String),
    /// The likeliest, and those that are nearly as likely.
    Another(String, Vec<String>, bool),
    /// It stands, and the writer is asked whether it was one of these.
    Doubted(Vec<String>),
}

/// A word between its signs: letters, with an apostrophe between them or at the end.
struct Core<'a> {
    lead: &'a str,
    bare: &'a str,
    tail: &'a str,
}

impl Core<'_> {
    fn of(word: &str) -> Option<Core<'_>> {
        let inside = |c: char| c.is_alphanumeric() || c == '_';
        let from = word.find(inside)?;
        let last = word.rfind(inside)?;
        let to = last + word[last..].chars().next()?.len_utf8();
        let letters = word[from..to].split('\'').all(|part| !part.is_empty() && part.chars().all(char::is_alphabetic));
        let to = to + usize::from(word[to..].starts_with('\''));
        letters.then(|| Core { lead: &word[..from], bare: &word[from..to], tail: &word[to..] })
    }
}

/// The words of a line, with where they stand.
fn written(line: &str, from: usize) -> Vec<Written<'_>> {
    let mut at = from;
    let mut out = Vec::new();
    for word in line.split(char::is_whitespace) {
        let long = word.chars().count();
        if long > 0 {
            out.push(Written { start: at, end: at + long, word });
        }
        at += long + 1;
    }
    out
}

/// Each number as its share of the whole.
fn shares(mut of: Vec<f32>) -> Vec<f32> {
    let most = of.iter().copied().fold(f32::MIN, f32::max);
    of.iter_mut().for_each(|v| *v = (*v - most).exp());
    let all: f32 = of.iter().sum();
    of.iter_mut().for_each(|v| *v /= all);
    of
}

/// Written as it sounds: it starts with the same sound, and is not another word altogether.
fn heard(a: &str, b: &str) -> bool {
    let b = b.replace(['\'', ' '], "");
    let (long, wide) = (a.chars().count(), b.chars().count());
    long > 2 && shared::sound(a).chars().next() == shared::sound(&b).chars().next() && shared::apart(a, &b) as f32 / long.max(wide) as f32 <= 0.67
}

/// A word with the capitals of the one it is put in place of.
fn cased(word: &str, was: &str) -> String {
    if word == "i" { "I".into() } else { shared::dressed(word, was) }
}

fn capital(word: &str) -> String {
    word.chars().take(1).flat_map(char::to_uppercase).chain(word.chars().skip(1)).collect()
}

fn uncapital(word: &str) -> String {
    word.chars().take(1).flat_map(char::to_lowercase).chain(word.chars().skip(1)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_told_from_the_signs_around_it() {
        let core = |w| Core::of(w).map(|c| (c.lead.to_string(), c.bare.to_string(), c.tail.to_string()));
        assert_eq!(core("(don't),"), Some(("(".into(), "don't".into(), "),".into())));
        assert_eq!(core("dogs'."), Some((String::new(), "dogs'".into(), ".".into())));
        for not in ["notes.md", "v2", "erle_core", "--", "don''t"] {
            assert_eq!(core(not), None, "{not}");
        }
    }

    fn rules() -> Rules {
        let words = ["", "the", "to", "two", "went", "shop", "home", "football", "a", "lot", "friend", "she", "shot"].map(String::from).to_vec();
        Rules {
            place: words.iter().enumerate().skip(1).map(|(n, w)| (w.clone(), n)).collect(),
            words,
            alike: HashMap::from([("to".into(), HashSet::from(["two".into()]))]),
            kin: HashMap::new(),
            signs: ["", ",", ".", "?", "!", NOT_A_COMMA, "the", "to", "a"].map(String::from).to_vec(),
        }
    }

    fn says(what: usize, sign: usize, first: &[usize], second: &[usize]) -> Says {
        let sure = |n: usize, of: usize| (0..of).map(|x| f32::from(u8::from(x == n))).collect();
        let of = |some: &[usize]| some.iter().map(|&n| (1.0, n)).collect();
        Says { what: sure(what, WHAT), sign: sure(sign, 9), first: of(first), second: of(second) }
    }

    /// What is told of a line, when this is said of its beginning and of each of its words.
    fn told(line: &str, all: &[Says]) -> Vec<(usize, usize, String, Slip)> {
        let written = written(line, 0);
        let now: Vec<Now> = written.iter().enumerate().map(|(n, w)| Now { word: w.word.into(), or: Vec::new(), guess: false, name: false, doubt: Vec::new(), from: n, to: n + 1 }).collect();
        let rules = rules();
        rules.told(&written, &rules.judge(&now, all, true, None)).into_iter().map(|f| (f.start, f.end, f.to, f.slip)).collect()
    }

    #[test]
    fn each_kind_of_slip_is_told_where_it_stands() {
        let ok = || says(0, 0, &[], &[]);
        let one = |start, end, to: &str, slip| vec![(start, end, to.to_string(), slip)];
        assert_eq!(told("went home", &[ok(), ok(), ok()]), []);
        assert_eq!(told("went home", &[ok(), says(0, 7, &[], &[]), ok()]), one(0, 4, "went to", Slip::Missing));
        assert_eq!(told("to the  the shop", &[ok(), ok(), ok(), says(1, 0, &[], &[]), ok()]), one(6, 11, "", Slip::Extra));
        assert_eq!(told("(foot ball)", &[ok(), says(2, 0, &[7], &[]), ok()]), one(1, 10, "football", Slip::One));
        assert_eq!(told("alot.", &[ok(), says(4, 0, &[8], &[9])]), one(0, 4, "a lot", Slip::Space));
        assert_eq!(told("to shop", &[ok(), says(3, 0, &[3], &[]), ok()]), one(0, 2, "two", Slip::Alike));
        assert_eq!(told("Freind went", &[ok(), says(3, 0, &[10], &[]), ok()]), one(0, 6, "Friend", Slip::Spelling));
        assert_eq!(told("went home, she went", &[ok(), ok(), says(0, 2, &[], &[]), ok(), ok()]), one(5, 14, "home. She", Slip::Stop));
        assert_eq!(told("went, home", &[ok(), says(0, 5, &[], &[]), ok()]), one(0, 5, "went", Slip::NoComma));
        assert_eq!(told("went home", &[ok(), ok(), says(0, 3, &[], &[])]), one(5, 9, "home?", Slip::Ask));
        assert_eq!(told("Shop", &[says(0, 6, &[], &[]), ok()]), one(0, 4, "The shop", Slip::Missing));
    }

    #[test]
    fn the_writer_is_asked_when_two_words_are_nearly_as_likely() {
        let rules = rules();
        let which = |second: f32| {
            let mut say = says(3, 0, &[5, 12], &[]);
            say.first[1].0 = second;
            let line = written("(shos) went", 0);
            let now: Vec<Now> = line.iter().enumerate().map(|(n, w)| Now { word: w.word.into(), or: Vec::new(), guess: false, name: false, doubt: Vec::new(), from: n, to: n + 1 }).collect();
            rules.told(&line, &rules.judge(&now, &[says(0, 0, &[], &[]), say, says(0, 0, &[], &[])], true, None)).remove(0)
        };
        let (close, clear) = (which(0.5), which(0.05));
        assert_eq!((close.start, close.end, &close.to[..], close.sure()), (1, 5, "shop", false));
        assert_eq!(close.or, ["shot"]);
        assert_eq!((&clear.to[..], clear.sure(), clear.or.len()), ("shop", true, 0));
        let mut say = says(3, 0, &[10], &[]);
        say.first[0].0 = 0.6;
        assert_eq!(told("Freind went", &[says(0, 0, &[], &[]), say, says(0, 0, &[], &[])])[0].3, Slip::Guess);
    }

    #[test]
    fn a_name_that_no_dictionary_has_is_said_to_stand() {
        let named = |line: &str, sure: f32| {
            let mut say = says(0, 0, &[], &[]);
            say.what[0] = sure;
            told(line, &[says(0, 0, &[], &[]), say, says(0, 0, &[], &[])])
        };
        assert_eq!(named("(Yanni) went", 0.99), [(1, 6, "Yanni".to_string(), Slip::Name)]);
        assert_eq!(named("(Yanni) went", 0.9), []);
        assert_eq!(named("(yanni) went", 0.99), []);
    }

    #[test]
    fn a_word_that_may_be_right_is_asked_about() {
        let rules = rules();
        let asked = |stands: f32| {
            let mut say = says(3, 0, &[5, 12], &[]);
            say.first[0].0 = 1.0 - stands;
            say.first[1].0 = stands;
            let line = written("(shot) went", 0);
            let now: Vec<Now> = line.iter().enumerate().map(|(n, w)| Now { word: w.word.into(), or: Vec::new(), guess: false, name: false, doubt: Vec::new(), from: n, to: n + 1 }).collect();
            rules.told(&line, &rules.judge(&now, &[says(0, 0, &[], &[]), say, says(0, 0, &[], &[])], true, None))
        };
        assert_eq!(asked(0.4), [Fix { start: 1, end: 5, to: "shop".into(), slip: Slip::Doubt, or: Vec::new() }]);
        assert!(!asked(0.4)[0].sure());
        assert_eq!(asked(0.8), []);
        assert_eq!(asked(0.05)[0].slip, Slip::Other);
    }

    #[test]
    fn a_small_word_that_may_be_missing_is_asked_about() {
        let rules = rules();
        let asked = |p: f32| {
            let mut say = says(0, 7, &[], &[]);
            (say.sign[0], say.sign[7]) = (1.0 - p, p);
            let line = written("went home", 0);
            let now: Vec<Now> = line.iter().enumerate().map(|(n, w)| Now { word: w.word.into(), or: Vec::new(), guess: false, name: false, doubt: Vec::new(), from: n, to: n + 1 }).collect();
            rules.told(&line, &rules.judge(&now, &[says(0, 0, &[], &[]), say, says(0, 0, &[], &[])], true, None))
        };
        assert_eq!(asked(0.6), []);
        assert_eq!(asked(0.8), [Fix { start: 0, end: 4, to: "went to".into(), slip: Slip::Doubt, or: Vec::new() }]);
        assert_eq!(asked(0.9)[0].slip, Slip::Missing);
    }

    #[test]
    fn a_verb_that_does_not_go_with_who_does_it_is_asked_about() {
        assert!(shared::agrees("don't", "doesn’t") && shared::agrees("were", "was") && !shared::agrees("me", "my"));
        let mut rules = rules();
        rules.words = ["", "they", "was", "were"].map(String::from).to_vec();
        rules.place = rules.words.iter().enumerate().skip(1).map(|(n, w)| (w.clone(), n)).collect();
        assert_eq!(rules.slip(&["was"], &["were"]), Slip::Agree);
        assert!(!Slip::Agree.sure());
    }

    #[test]
    fn a_word_that_is_not_like_it_is_never_put_there() {
        let ok = || says(0, 0, &[], &[]);
        assert_eq!(told("went home", &[ok(), says(3, 0, &[5], &[]), ok()]), []);
        assert_eq!(told("went home", &[ok(), says(1, 0, &[], &[]), says(1, 0, &[], &[])]), []);
    }

    #[test]
    fn shares_are_shares() {
        let p = shares(vec![0.0, 0.0, f32::MIN]);
        assert_eq!(p, [0.5, 0.5, 0.0]);
    }

    #[test]
    fn a_place_is_counted_in_characters() {
        let places: Vec<_> = written("  blåbær 🫐 og", 5).iter().map(|w| (w.start, w.end)).collect();
        assert_eq!(places, [(7, 13), (14, 15), (16, 18)]);
    }
}
