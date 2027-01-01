//! What is told of a text to a screen that is not written in Rust. Every place is counted in characters.

use crate::voice::{self, Passive};
use crate::{cause, meanings, others};
use erle_core::check::{self, Found};
use serde_json::{json, Value};

/// What was found (as `check::told` says it), and the sentences that could say who did it. A thing that was found has
/// `lit` too, the letters of its first offer that the reason is about, and `cards`, where what the words mean is known: one
/// for each offer and one for what was written.
pub fn told(text: &str, found: &[Found]) -> Value {
    let mut all = check::told(found);
    for (one, f) in all.as_array_mut().into_iter().flatten().zip(found) {
        if let Some(cause) = cause::of(text, f).filter(|c| !c.lit.is_empty()) {
            one["lit"] = json!(cause.lit);
        }
        let was: String = text.chars().skip(f.start).take(f.end - f.start).collect();
        if let Some(cards) = meanings::beside(&was, &f.offers) {
            one["cards"] = cards.iter().map(|m| m.map(|m| json!({"meaning": m.meaning, "example": m.example, "drawing": m.drawing}))).collect();
        }
    }
    json!({"found": all, "passives": voice::passives(text).iter().map(|p| passive(text, p)).collect::<Vec<_>>()})
}

/// A sentence that could say who did it. `start` and `end` are the sentence, `at` the words that say it was done, and
/// `who` who may have done it, the likeliest first, each with the sentence as it would read.
fn passive(text: &str, p: &Passive) -> Value {
    let who = p.who.clone().map_or_else(|| voice::likely(text, p), |who| vec![who]);
    json!({
        "start": p.start, "end": p.end, "at": [p.said.0, p.said.1], "asks": p.asks(),
        "who": who.iter().map(|who| json!({"name": who, "text": p.by(who)})).collect::<Vec<_>>(),
    })
}

/// The sentence at `place`, with `who` in it as the one who did it. Nothing if it can't be turned round.
pub fn turned(text: &str, place: usize, who: &str) -> Value {
    match voice::passive(text, place).filter(|_| !who.trim().is_empty()) {
        Some(p) => json!({"start": p.start, "end": p.end, "text": p.by(who)}),
        None => json!({}),
    }
}

/// Other words for the one from `start` to `end`. `puts` says for each offer what to change when it is taken: "a big day"
/// becomes "an important day".
pub fn others_told(text: &str, start: usize, end: usize) -> Value {
    let put = |offer: &String| {
        let put = others::put(text, start, end, offer);
        json!({"start": put.start, "end": put.end, "text": put.text})
    };
    let sense = |s: &others::Sense| json!({"says": s.says, "offers": s.offers, "puts": s.offers.iter().map(put).collect::<Vec<_>>()});
    json!({"senses": others::others(text, start, end).iter().map(sense).collect::<Vec<_>>()})
}

/// What is worth remembering of the words that were put right: pairs of what was written and what it is now.
pub fn learnt(pairs: &Value) -> Value {
    let pairs: Vec<(&str, &str)> = pairs.as_array().into_iter().flatten().filter_map(|p| Some((p[0].as_str()?, p[1].as_str()?))).collect();
    let word = |(word, lit): &(String, Vec<usize>)| json!({"word": word, "lit": lit});
    json!({"lessons": cause::learnt(pairs).iter().map(|l| json!({"name": l.name, "words": l.words.iter().map(word).collect::<Vec<_>>()})).collect::<Vec<_>>()})
}

#[cfg(test)]
mod tests {
    use super::*;
    use erle_core::check::Kind;

    #[test]
    fn a_screen_is_told_why_what_it_means_and_who_may_have_done_it() {
        let text = "🫐 Anna ran. The window was broken. I was runing over their.";
        let at = |word: &str| text[..text.find(word).unwrap()].chars().count();
        let one = |word: &str, to: &str, kind| Found { start: at(word), end: at(word) + word.len(), kind, why: String::new(), offers: vec![to.into()], sure: false };
        let said = told(text, &[one("runing", "running", Kind::Spelling), one("their", "there", Kind::Doubt)]);
        assert_eq!(said["found"][0]["lit"], json!([2, 3]));
        assert_eq!(said["found"][0]["cards"], Value::Null);
        assert_eq!((&said["found"][1]["kind"], &said["found"][1]["cards"][0]["meaning"], &said["found"][1]["cards"][1]["meaning"]), (&json!("doubt"), &json!("in that place"), &json!("it belongs to them")));
        let p = &said["passives"][0];
        assert_eq!((&p["at"], &p["asks"]), (&json!([at("was broken"), at("was broken") + 10]), &json!("Who broke the window?")));
        assert_eq!(p["who"][0], json!({"name": "Anna", "text": "Anna broke the window."}));
        assert_eq!(turned(text, at("window"), "Tom")["text"], json!("Tom broke the window."));
        assert_eq!(turned(text, at("ran"), "Tom"), json!({}));
        assert_eq!(others_told("It is able.", 6, 10)["senses"][0]["offers"][0], json!("capable"));
        assert_eq!(others_told("It is a big dog.", 8, 11)["senses"][0]["puts"][0]["start"], json!(8));
        assert_eq!(learnt(&json!([["runing", "running"], ["stoped", "stopped"], "x"]))["lessons"][0]["name"], json!("Double the letter"));
    }
}
