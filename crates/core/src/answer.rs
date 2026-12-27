//! An answer of the editor's to what the writer asked, put into the text it is about.

use crate::spine::{BlockId, Op, Spine};

/// `text` with an answer taken: what stands from character `start` to `end` goes to stand before
/// `to`, or else `offer` stands there instead, and with nothing in it the words are left out.
pub fn taken(text: &str, start: usize, end: usize, to: Option<usize>, offer: &str) -> String {
    let (before, was, after) = (cut(text, 0, start), cut(text, start, end), cut(text, end, usize::MAX));
    let Some(to) = to else {
        return if offer.is_empty() { without(&before, &after) } else { before + offer + &after };
    };
    let rest = without(&before, &after);
    // Counted in what is left when it is gone.
    let to = if to > start { to.saturating_sub(long(text.trim_end()) - long(rest.trim_end())) } else { to };
    let (above, below) = (cut(&rest, 0, to), cut(&rest, to, usize::MAX));
    let (above, below) = (above.trim_end_matches('\n'), below.trim_start_matches('\n'));
    [above, was.trim_matches('\n'), below].into_iter().filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join("\n\n")
}

fn long(text: &str) -> usize {
    text.chars().count()
}

fn cut(text: &str, from: usize, to: usize) -> String {
    text.chars().take(to).skip(from).collect()
}

/// What stood on both sides of some words that are gone.
fn without(before: &str, after: &str) -> String {
    let (opens, ends) = (before.is_empty() || before.ends_with('\n'), after.is_empty() || after.starts_with('\n'));
    if opens && ends {
        // All of a paragraph, and the empty line it had.
        // One line of a list leaves the list whole.
        let gap = if before.ends_with("\n\n") || after.starts_with("\n\n") { "\n\n" } else { "\n" };
        let (before, after) = (before.trim_end_matches('\n'), after.trim_start_matches('\n'));
        return if before.is_empty() || after.is_empty() { format!("{before}{after}") } else { format!("{before}{gap}{after}") };
    }
    if opens || before.ends_with(' ') && after.starts_with(' ') {
        return before.to_string() + after.trim_start_matches(' ');
    }
    if ends || after.starts_with(['.', ',', ';', ':', '!', '?']) {
        return before.trim_end_matches(' ').to_string() + after;
    }
    before.to_string() + after
}

/// One part of a note and where it stands in it, in characters: from the sign of a heading, from
/// its words, and to where they end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub id: BlockId,
    pub from: usize,
    pub words: usize,
    pub end: usize,
}

/// Where every part stands.
pub fn places(doc: &Spine) -> Vec<Place> {
    let blocks = doc.blocks();
    let mut at = long(&doc.markdown()) - blocks.iter().map(|b| sign(b.level) + long(&b.text) + long(&b.gap)).sum::<usize>();
    blocks
        .iter()
        .map(|b| {
            let (from, words) = (at, at + sign(b.level));
            let end = words + long(&b.text);
            at = end + long(&b.gap);
            Place { id: b.id, from, words, end }
        })
        .collect()
}

fn sign(level: u8) -> usize {
    if level > 0 { usize::from(level) + 1 } else { 0 }
}

/// Where the note's words begin: after its properties.
pub fn head(doc: &Spine) -> usize {
    let properties = doc.blocks().first().is_some_and(|b| b.level == 0 && b.text.starts_with("---\n"));
    let places = places(doc);
    if properties { places.get(1).map_or(places[0].end, |p| p.from) } else { places.first().map_or(0, |p| p.from) }
}

/// The change that takes an answer about a note, its places counted in all of it. It is one
/// change, to be taken back as one. In one part it is that part that reads otherwise.
pub fn change(doc: &Spine, start: usize, end: usize, to: Option<usize>, offer: &str) -> Op {
    let (text, head) = (doc.markdown(), head(doc));
    let ends = long(text.trim_end_matches('\n'));
    let body = taken(&cut(&text, head, ends), start.saturating_sub(head), end.saturating_sub(head), to.map(|to| to.saturating_sub(head)), offer);
    let inside = places(doc).into_iter().find(|p| to.is_none() && p.words <= start && end <= p.end);
    if let Some((place, block)) = inside.and_then(|p| Some((p, doc.blocks().iter().find(|b| b.id == p.id)?))) {
        let now = taken(&block.text, start - place.words, end - place.words, None, offer);
        // Unless it is a part no more, or more than one.
        if !now.trim().is_empty() && !now.contains("\n\n") && (block.level > 0 || !now.starts_with('#')) {
            return Op::Rework { id: place.id, text: now, kind: crate::spine::Kind::Edited };
        }
    }
    Op::Answer { markdown: cut(&text, 0, head) + body.trim_end_matches('\n') + &cut(&text, ends, usize::MAX) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spine::{apply, Kind};

    const NOTE: &str = "---\ntags: [x]\n---\n\n# A plan\n\nWe walk in the rain.\n\nWe meet on Friday, again.\n\n## Rain\nIt was warm.\n";

    fn doc() -> Spine {
        apply(&Spine::default(), &Op::Absorb { markdown: NOTE.into() }).unwrap()
    }

    fn place(words: &str) -> usize {
        long(&NOTE[..NOTE.find(words).unwrap()])
    }

    /// The note with an answer about these words taken, and it is the same again when that is
    /// taken back.
    fn after(words: &str, to: Option<usize>, offer: &str) -> Spine {
        let (doc, start) = (doc(), place(words));
        let now = apply(&doc, &change(&doc, start, start + long(words), to, offer)).unwrap();
        let back = apply(&now, &Op::Undo).unwrap();
        assert_eq!((back.markdown().as_str(), back.blocks()), (NOTE, doc.blocks()));
        now
    }

    #[test]
    fn an_answer_is_taken_as_it_is_on_the_phone() {
        // The Android app reads the same cases. "to" is what it goes to stand before, or the end.
        let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!("../tests/cases/taken.json")).unwrap();
        for case in cases {
            let (text, was) = (case["text"].as_str().unwrap(), case["was"].as_str().unwrap());
            let place = |words: &str| long(&text[..text.find(words).unwrap()]);
            let to = case["to"].as_str().map(|to| if to.is_empty() { long(text) } else { place(to) });
            let now = taken(text, place(was), place(was) + long(was), to, case["offer"].as_str().unwrap_or(""));
            assert_eq!(now, case["now"].as_str().unwrap(), "{case}");
        }
    }

    #[test]
    fn every_part_is_where_it_says() {
        let doc = doc();
        for (place, block) in places(&doc).iter().zip(doc.blocks()) {
            assert_eq!(cut(NOTE, place.words, place.end), block.text);
        }
        assert_eq!(cut(NOTE, head(&doc), head(&doc) + 8), "# A plan");
    }

    #[test]
    fn an_answer_in_one_part_changes_that_part_alone() {
        let now = after("walk in the rain", None, "get wet");
        assert_eq!(now.markdown(), NOTE.replace("walk in the rain", "get wet"));
        assert_eq!((now.blocks()[2].id, now.blocks()[2].kind), (doc().blocks()[2].id, Kind::Edited));
        assert_eq!(after(", again", None, "").markdown(), NOTE.replace(", again", ""));
        assert_eq!(after("plan", None, "walk").markdown(), NOTE.replace("plan", "walk"));
    }

    #[test]
    fn a_part_that_reads_otherwise_is_still_that_part_and_can_be_moved() {
        let now = after("We walk in the rain.", None, "We got wet.");
        assert_eq!((now.blocks()[2].id, now.blocks()[2].text.as_str()), (doc().blocks()[2].id, "We got wet."));
        assert_eq!(after("We walk in the rain.", None, "## Wet").blocks()[2].level, 2);
    }

    #[test]
    fn an_answer_over_several_parts_is_one_change() {
        let now = after("We walk in the rain.\n\nWe meet on Friday, again.", None, "We walk on Friday.");
        assert_eq!(now.markdown(), NOTE.replace("We walk in the rain.\n\nWe meet on Friday, again.", "We walk on Friday."));
        assert_eq!(now.blocks()[2].kind, Kind::Edited);
        assert!(now.blocks().iter().filter(|b| b.text != "We walk on Friday.").all(|b| b.kind == Kind::Hand));
        // One part made two, and a part left out.
        assert_eq!(after("We walk in the rain.", None, "We walk.\n\nIt rains.").blocks().len(), 7);
        assert_eq!(after("We meet on Friday, again.", None, "").markdown(), NOTE.replace("We meet on Friday, again.\n\n", ""));
    }

    #[test]
    fn a_part_is_moved_and_no_word_with_it() {
        let last = after("We walk in the rain.", Some(long(NOTE)), "");
        assert!(last.markdown().ends_with("It was warm.\n\nWe walk in the rain.\n"));
        let first = after("## Rain\nIt was warm.", Some(place("# A plan")), "");
        assert!(first.markdown().starts_with("---\ntags: [x]\n---\n\n## Rain\nIt was warm.\n\n# A plan\n\nWe walk"));
        for now in [last, first] {
            let sorted = |doc: &Spine| { let mut all: Vec<_> = doc.blocks().iter().map(|b| (b.id, b.kind, b.text.clone())).collect(); all.sort_by_key(|b| b.0); all };
            assert_eq!(sorted(&now), sorted(&doc()));
        }
    }
}
