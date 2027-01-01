//! Whatever is written is checked to the end. A check that stops halfway prints why, and that can have the words in it.

use erle_core::names::Table;
use erle_tidy::typing::{Fix, Slip};
use erle_writing::{learnt, others_told, told, turned, Reads, Writing};
use serde_json::json;

const SLIPS: [Slip; 16] = [
    Slip::Spelling, Slip::Alike, Slip::Other, Slip::Space, Slip::Mark, Slip::Comma, Slip::NoComma, Slip::Ask, Slip::Stop, Slip::One,
    Slip::Missing, Slip::Extra, Slip::Agree, Slip::Doubt, Slip::Guess, Slip::Name,
];

/// Words and signs as they come, with letters that are longer than one byte among them.
const PARTS: &[&str] = &[
    "the", "I", "was", "broken", "by", "window", "teh", "mustnt", "ísnt", "Ørjan", "🫐", "hypotenson", "its", "5", "’", "'", "\"", ".", ",", "?", ";", "-", "a", "an", "able",
    "İstanbul", "ß", "don;t", "is", "been", "They", "cleaned", "NRK", "e.g", "M&S", "\n", "\t", "  ", "\u{301}", "中文", "i.e.", "runing", "has", "@", "http://x.no/é", "color", "I phone",
];

/// A number from 0 up to `most`. The same every time.
fn next(seed: &mut u64, most: usize) -> usize {
    *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
    (*seed >> 33) as usize % most
}

/// A model that says anything at all.
struct Any(u64);

impl Reads for Any {
    fn read(&self, text: &str) -> Option<Vec<Fix>> {
        let mut seed = self.0;
        let (mut at, mut out) = (0, Vec::new());
        for word in text.split(' ') {
            let long = word.chars().count();
            if long > 0 && next(&mut seed, 3) == 0 {
                let to = PARTS[next(&mut seed, PARTS.len())].to_string();
                let or = (0..next(&mut seed, 3)).map(|_| PARTS[next(&mut seed, PARTS.len())].to_string()).collect();
                out.push(Fix { start: at, end: at + long, to, slip: SLIPS[next(&mut seed, SLIPS.len())], or });
            }
            at += long + 1;
        }
        Some(out)
    }
}

#[test]
fn no_text_stops_a_check() {
    let mut writing = Writing::default();
    let mut seed = 7;
    for turn in 0..120 {
        let text: String = (0..1 + next(&mut seed, 14)).map(|_| PARTS[next(&mut seed, PARTS.len())].to_string() + if next(&mut seed, 5) == 0 { "" } else { " " }).collect();
        let long = text.chars().count();
        let model = Any(turn);
        let (found, _) = writing.check(&text, &Table::default(), (turn % 2 == 0).then_some(&model as &dyn Reads));
        for f in &found {
            assert!(f.start <= f.end && f.end <= long, "{text:?} {f:?}");
            assert!(!f.sure || !f.offers.is_empty(), "{text:?} {f:?}");
        }
        told(&text, &found);
        let (place, end) = (next(&mut seed, long + 3), next(&mut seed, long + 3));
        turned(&text, place, PARTS[next(&mut seed, PARTS.len())]);
        others_told(&text, place, end);
        learnt(&json!([[PARTS[next(&mut seed, PARTS.len())], PARTS[next(&mut seed, PARTS.len())]], ["", "x"]]));
    }
}
