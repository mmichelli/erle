//! One text changed in two places at once: typed on the laptop while the phone, or Obsidian,
//! wrote into the same note. What each side changed is kept. Where both changed the same words,
//! both stand, one after the other: nothing anybody wrote is lost.

use std::collections::HashSet;

/// Where one text differs from another. Places count characters of the text that is changed.
#[derive(Debug, Clone, PartialEq)]
pub struct Edit {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

/// More work than this to compare two stretches, and they are taken as wholly different.
const ENOUGH: usize = 4_000_000;

fn lines(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').collect()
}

/// Words, and each space or line break on its own.
fn words(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    for (at, c) in text.char_indices().filter(|(_, c)| c.is_whitespace()) {
        if from < at {
            out.push(&text[from..at]);
        }
        from = at + c.len_utf8();
        out.push(&text[at..from]);
    }
    if from < text.len() {
        out.push(&text[from..]);
    }
    out
}

/// For each piece of `a`, the piece of `b` it still stands as, if it does: the longest run of
/// pieces the two have in common, in order.
fn same(a: &[&str], b: &[&str]) -> Vec<Option<usize>> {
    let mut found = vec![None; a.len()];
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    for (at, place) in found.iter_mut().enumerate().take(head) {
        *place = Some(at);
    }
    for back in 1..=tail {
        found[a.len() - back] = Some(b.len() - back);
    }
    let (x, y) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    if x.is_empty() || y.is_empty() || x.len() * y.len() > ENOUGH {
        return found;
    }
    // How much is in common from here on, for every pair of places. Words come before all the
    // spaces and empty lines between them: two texts are lined up by what they say.
    let weight = |piece: &str| if piece.trim().is_empty() { 1 } else { 10_000 };
    let wide = y.len() + 1;
    let mut common = vec![0u32; (x.len() + 1) * wide];
    for i in (0..x.len()).rev() {
        for j in (0..y.len()).rev() {
            common[i * wide + j] = if x[i] == y[j] { common[(i + 1) * wide + j + 1] + weight(x[i]) } else { common[(i + 1) * wide + j].max(common[i * wide + j + 1]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < x.len() && j < y.len() {
        if x[i] == y[j] {
            found[head + i] = Some(head + j);
            i += 1;
            j += 1;
        } else if common[(i + 1) * wide + j] >= common[i * wide + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    found
}

/// Bring two changes to the same pieces together. `clash` settles a stretch both changed.
fn three(base: &[&str], ours: &[&str], theirs: &[&str], clash: &dyn Fn(&str, &str, &str) -> Option<String>) -> Option<String> {
    let (in_ours, in_theirs) = (same(base, ours), same(base, theirs));
    let mut out = String::new();
    let (mut b, mut o, mut t) = (0, 0, 0);
    loop {
        // The next piece that stands in all three, and what stands before it in each.
        let next = (b..base.len()).find_map(|at| Some((at, in_ours[at]?, in_theirs[at]?)));
        let (to_b, to_o, to_t) = next.unwrap_or((base.len(), ours.len(), theirs.len()));
        let (was, mine, other) = (&base[b..to_b], &ours[o..to_o], &theirs[t..to_t]);
        if mine == was {
            out.extend(other.iter().copied());
        } else if other == was || other == mine {
            out.extend(mine.iter().copied());
        } else {
            out += &clash(&was.concat(), &mine.concat(), &other.concat())?;
        }
        if next.is_none() {
            return Some(out);
        }
        out += base[to_b];
        (b, o, t) = (to_b + 1, to_o + 1, to_t + 1);
    }
}

/// Both, one after the other, as parts of their own.
fn both(mine: &str, other: &str) -> String {
    if mine.trim().is_empty() {
        return other.to_string();
    }
    if other.trim().is_empty() {
        return mine.to_string();
    }
    format!("{}\n\n{}", mine.trim_end_matches('\n'), other)
}

/// The lines to keep. The empty line after one that goes, goes with it, if there is one before.
fn only(text: &str, keep: &dyn Fn(&str) -> bool) -> String {
    let (mut out, mut gone) = (String::new(), false);
    for line in lines(text) {
        let empty = line.trim().is_empty();
        if !empty && !keep(line.trim_end()) {
            gone = true;
        } else if !(empty && gone && (out.is_empty() || out.ends_with("\n\n"))) {
            out += line;
            gone = false;
        }
    }
    out
}

/// Two stretches that cannot be brought together word by word: both, but not what one side cut or
/// changed and the other left alone, and not twice what stands in both. A line that stands more
/// than once anywhere (a bracket in a program) is left where it is.
fn apart(was: &str, mine: &str, other: &str) -> String {
    let times = |text: &str, line: &str| lines(text).into_iter().filter(|l| l.trim_end() == line).count();
    let ours = only(mine, &|line| {
        let (before, here, there) = (times(was, line), times(mine, line), times(other, line));
        here > 1 || before > 1 || there > 1 || before + there == 0
    });
    let theirs = only(other, &|line| times(other, line) > 1 || times(was, line) != 1 || times(mine, line) > 0);
    both(&ours, &theirs)
}

/// `ours` and `theirs` were both `base`. What each changed since, together: line by line, then
/// word by word in a line both changed, and where they changed the same words, both.
pub fn merge(base: &str, ours: &str, theirs: &str) -> String {
    let in_words = |was: &str, mine: &str, other: &str| {
        let together = three(&words(was), &words(mine), &words(other), &|_, _, _| None);
        Some(together.unwrap_or_else(|| apart(was, mine, other)))
    };
    let together = three(&lines(base), &lines(ours), &lines(theirs), &in_words).unwrap_or_else(|| both(ours, theirs));
    parted(&together, &[ours, theirs])
}

/// The empty line before a line that had one wherever it stood. One side may have written over the
/// place where the other began a new paragraph, and two paragraphs are not to become one.
fn parted(text: &str, sides: &[&str]) -> String {
    let (mut begins, mut goes_on) = (HashSet::new(), HashSet::new());
    for side in sides {
        let mut before = "";
        for line in lines(side) {
            let which = if before.trim().is_empty() { &mut begins } else { &mut goes_on };
            which.insert(line.trim_end());
            before = line;
        }
    }
    let mut out = String::new();
    let mut before = "";
    for line in lines(text) {
        let words = line.trim_end();
        if !before.trim().is_empty() && !words.is_empty() && begins.contains(words) && !goes_on.contains(words) {
            out += "\n";
        }
        out += line;
        before = line;
    }
    out
}

/// What to change in `from` for it to read as `to`, first to last, touching nothing else: so
/// a cursor in it stays in the word it is in.
pub fn edits(from: &str, to: &str) -> Vec<Edit> {
    let mut out: Vec<Edit> = Vec::new();
    between(&lines(from), &lines(to), 0, &mut |was, now, start| {
        between(&words(was), &words(now), start, &mut |was, now, start| {
            out.push(Edit { start, end: start + was.chars().count(), text: now.to_string() });
        });
    });
    out
}

/// Each stretch where `from` and `to` differ: what it was, what it is now, and where it starts.
fn between(from: &[&str], to: &[&str], start: usize, differs: &mut dyn FnMut(&str, &str, usize)) {
    let stands = same(from, to);
    let mut place = start;
    let (mut a, mut b) = (0, 0);
    loop {
        let next = (a..from.len()).find_map(|at| Some((at, stands[at]?)));
        let (to_a, to_b) = next.unwrap_or((from.len(), to.len()));
        if a < to_a || b < to_b {
            let was = from[a..to_a].concat();
            differs(&was, &to[b..to_b].concat(), place);
            place += was.chars().count();
        }
        if next.is_none() {
            return;
        }
        place += from[to_a].chars().count();
        (a, b) = (to_a + 1, to_b + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "# Plan\n\nFirst this.\n\nThen that.\n";

    #[test]
    fn what_each_side_changed_is_kept() {
        let ours = NOTE.replace("First this.", "First of all this.");
        let theirs = format!("{NOTE}\nSaid on a walk.\n");
        assert_eq!(merge(NOTE, &ours, &theirs), "# Plan\n\nFirst of all this.\n\nThen that.\n\nSaid on a walk.\n");
        assert_eq!(merge(NOTE, &theirs, &ours), merge(NOTE, &ours, &theirs));
        assert_eq!(merge(NOTE, NOTE, &theirs), theirs);
        assert_eq!(merge(NOTE, &ours, NOTE), ours);
        assert_eq!(merge(NOTE, &ours, &ours), ours);
        assert_eq!(merge("", "mine", ""), "mine");
    }

    #[test]
    fn a_line_both_changed_is_brought_together_word_by_word() {
        let ours = NOTE.replace("Then that.", "Then that, and more.");
        let theirs = NOTE.replace("Then that.", "And then that.");
        assert_eq!(merge("Then we go home.\n", "Then we all go home.\n", "Then we go home soon.\n"), "Then we all go home soon.\n");
        // Something said at the end while the last line is being written.
        assert_eq!(merge(NOTE, &ours, &format!("{NOTE}\nSaid.\n")), format!("{ours}\nSaid.\n"));
        let all = merge(NOTE, &ours, &theirs);
        assert!(all.contains("more.") && all.contains("And then"), "{all}");
    }

    #[test]
    fn where_both_changed_the_same_words_both_stand() {
        let (ours, theirs) = (NOTE.replace("First this.", "First mine."), NOTE.replace("First this.", "First theirs."));
        assert_eq!(merge(NOTE, &ours, &theirs), "# Plan\n\nFirst mine.\n\nFirst theirs.\n\nThen that.\n");
        // Taken out by one and written on by the other: it stays.
        let gone = NOTE.replace("First this.\n\n", "");
        assert!(merge(NOTE, &gone, &theirs).contains("First theirs."));
        assert!(merge(NOTE, &ours, &gone).contains("First mine."));
    }

    #[test]
    fn two_paragraphs_do_not_become_one() {
        // The empty line between them was the end of the note, and one side wrote over it.
        assert_eq!(merge("One.\n\n", "One.\n\nNew here.\n", "Changed there.\n"), "Changed there.\n\nNew here.\n");
        assert_eq!(merge("One.\n\n", "Changed here.\n", "One.\n\nNew there.\n"), "Changed here.\n\nNew there.\n");
        // Joined by one of them, or lines of one paragraph: they stay so.
        assert_eq!(merge("One.\n\nTwo.\n", "One.\nTwo.\n", "One!\n\nTwo.\n"), "One!\nTwo.\n");
        assert_eq!(merge("- a\n- b\n", "- a\n- b\n- c\n", "- A\n- b\n"), "- A\n- b\n- c\n");
    }

    #[test]
    fn what_one_side_cut_and_the_other_left_alone_does_not_come_back_beside_a_clash() {
        // The first part is changed on both sides, the second cut on one, and the third changed
        // on the other.
        let now = merge("one two\n\ncut me\n\nthree\n", "one uno two\n\ncut me\n\nthree tre\n", "another\n\nthree\n");
        assert_eq!(now.matches("cut me").count(), 0, "{now}");
        for words in ["one uno two", "another", "three tre"] {
            assert!(now.lines().any(|line| line == words), "{words}: {now}");
        }
        // The other way round it is the same words.
        let back = merge("one two\n\ncut me\n\nthree\n", "another\n\nthree\n", "one uno two\n\ncut me\n\nthree tre\n");
        let sorted = |text: &str| { let mut all: Vec<_> = text.lines().filter(|l| !l.is_empty()).map(str::to_string).collect(); all.sort(); all };
        assert_eq!(sorted(&now), sorted(&back));
        // What was written the same on both sides stands once.
        assert_eq!(apart("a\n", "b\n\nnew\n", "c\n\nnew\n"), "b\n\nc\n\nnew\n");
        // A list does not run into the text after it.
        assert_eq!(only("- a\n- b\n\nand\n", &|line| line != "- b"), "- a\n\nand\n");
        assert_eq!(only("a\n\nb\n\nc\n", &|line| line != "b"), "a\n\nc\n");
    }

    #[test]
    fn no_word_either_side_wrote_is_ever_lost() {
        // Every pair of small changes to a small note, each marked with words of its own.
        let changes = |mark: &str| {
            let parts: Vec<&str> = NOTE.split_inclusive(' ').collect();
            (0..=parts.len()).flat_map(|at| [0, 1, 2].map(|gone| {
                let end = (at + gone).min(parts.len());
                format!("{}{mark} {}", parts[..at].concat(), parts[end..].concat())
            })).collect::<Vec<_>>()
        };
        for ours in changes("MINE") {
            for theirs in changes("THEIRS") {
                let all = merge(NOTE, &ours, &theirs);
                assert!(all.contains("MINE") && all.contains("THEIRS"), "{ours:?} and {theirs:?} came to {all:?}");
            }
        }
    }

    #[test]
    fn edits_make_one_text_the_other_and_touch_no_more_than_they_must() {
        let made = |from: &str, to: &str| {
            let mut chars: Vec<char> = from.chars().collect();
            for edit in edits(from, to).iter().rev() {
                chars.splice(edit.start..edit.end, edit.text.chars());
            }
            chars.into_iter().collect::<String>()
        };
        let texts = ["", "é", NOTE, "# Plan\n\nThen that.\n\nFirst this.\n", "Blåbær grows\nby the bridge", "Blåbær never grows\n\nby a bridge\n"];
        for from in texts {
            for to in texts {
                assert_eq!(made(from, to), to);
            }
        }
        assert_eq!(edits("Blåbær grows here.", "Blåbær never grows here."), [Edit { start: 7, end: 7, text: "never ".into() }]);
        assert_eq!(edits(NOTE, NOTE), []);
    }

    #[test]
    fn a_page_begun_on_a_phone_with_no_laptop_and_the_note_of_that_name_are_both_kept() {
        let both = merge("", "Said on the phone.\n\nAnd this.\n", "# Today\n\nWritten at the desk.\n");
        for line in ["Said on the phone.", "And this.", "# Today", "Written at the desk."] {
            assert_eq!(both.lines().filter(|l| *l == line).count(), 1, "{both}");
        }
    }

    #[test]
    fn two_long_texts_with_nothing_in_common_do_not_take_long() {
        let long = |word: &str| (0..5000).map(|n| format!("{word}{n}\n")).collect::<String>();
        let (a, b) = (long("a"), long("b"));
        assert_eq!(edits(&a, &b).len(), 1);
        assert_eq!(merge(&a, &b, &a), b);
    }
}
