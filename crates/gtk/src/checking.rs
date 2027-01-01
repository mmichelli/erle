//! The dictionary and the rules, on a thread of their own. One strange word can take them seconds,
//! and no key may wait for that.
use erle_core::check::Found;
use erle_core::names::Table;
use std::sync::{mpsc, Arc};

struct Asked {
    text: String,
    names: Arc<Table>,
    answer: mpsc::Sender<Vec<Found>>,
}

/// The way to the thread. The rules are loaded there, once, when the first words come.
pub struct Checking(mpsc::Sender<Asked>);

impl Default for Checking {
    fn default() -> Self {
        let (to, asked) = mpsc::channel::<Asked>();
        std::thread::spawn(move || {
            let mut writing = erle_writing::Writing::default();
            for Asked { text, names, answer } in asked {
                // Nobody waits for it any more: then it is nothing.
                let _ = answer.send(writing.check(&text, &names, None).0);
            }
        });
        Checking(to)
    }
}

impl Checking {
    /// What is found in these words. Nothing if the thread is gone.
    pub async fn check(&self, text: String, names: Arc<Table>) -> Option<Vec<Found>> {
        let (answer, heard) = mpsc::channel();
        self.0.send(Asked { text, names, answer }).ok()?;
        gtk::gio::spawn_blocking(move || heard.recv().ok()).await.ok().flatten()
    }
}

/// What was found in `old`, where it stands in `new`, until that has been checked. What touches the
/// words that were changed is left out.
pub fn carried(old: &str, new: &str, found: &[Found]) -> Vec<Found> {
    let (a, b): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let after = a[same..].iter().rev().zip(b[same..].iter().rev()).take_while(|(x, y)| x == y).count();
    // Also the word that the change stands right beside: "the" with an n behind it is another word.
    let (from, to) = (same, a.len() - after);
    found.iter().filter_map(|f| {
        if f.end < from {
            return Some(f.clone());
        }
        (f.start > to).then(|| Found { start: f.start + b.len() - a.len(), end: f.end + b.len() - a.len(), ..f.clone() })
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use erle_core::check::Kind;

    fn at(text: &str, word: &str) -> Found {
        let start = text[..text.find(word).unwrap()].chars().count();
        Found { start, end: start + word.chars().count(), kind: Kind::Spelling, why: String::new(), offers: Vec::new(), sure: true }
    }

    #[test]
    fn what_was_found_goes_along_when_something_beside_it_changes() {
        let old = "🫐 Teh dog was runing to teh shop.";
        let all = [at(old, "Teh"), at(old, "runing"), at(old, "teh")];
        for new in ["🫐 Teh dog was running to teh shop.", "🫐 Teh dog was to teh shop.", "🫐 Teh dog was run to teh shop."] {
            assert_eq!(carried(old, new, &all), [at(new, "Teh"), at(new, "teh")], "{new}");
        }
        assert_eq!(carried(old, old, &all).len(), 3, "nothing changed");
        assert_eq!(carried(old, &old.replace("teh", "tehn"), &all).len(), 2, "it is another word now");
        assert!(carried(old, "", &all).is_empty());
    }
}
