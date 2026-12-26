//! What the window says, worked out apart from the window so it can be tested.
use erle_core::check::Found;
use erle_core::spine::{Block, BlockId, Kind, Op, Spine};
use std::path::{Path, PathBuf};

/// The one line under a document: how long it is and whose it is. Said, tidied and written by
/// hand are all the writer's. Only what the editor suggested and the writer accepted is not.
pub fn whose(doc: &Spine) -> String {
    let count = |kind: Kind| doc.whose().iter().find(|(k, _)| *k == kind).map_or(0, |(_, n)| *n);
    let edited = count(Kind::Edited);
    let all = count(Kind::Said) + count(Kind::Repaired) + count(Kind::Hand) + edited;
    let words = |n: usize| if n == 1 { "1 word".to_string() } else { format!("{n} words") };
    match (all, edited) {
        (0, _) => "Nothing here yet".to_string(),
        (_, 0) => format!("{}, all yours", words(all)),
        _ => format!("{}, {edited} from the editor", words(all)),
    }
}

/// How a block is shown: the style it takes.
pub fn style(block: &Block) -> &'static str {
    match block.level {
        1 => "h1",
        2 => "h2",
        3 => "h3",
        _ if !block.prose() => "plain",
        _ if block.kind == Kind::Edited => "edited",
        _ => "text",
    }
}

/// A block's text for the screen, with what was found in it underlined. Places count characters.
pub fn marked(text: &str, spans: &[(usize, usize)]) -> String {
    let escape = |part: String| part.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let chars: Vec<char> = text.chars().collect();
    let (mut out, mut at) = (String::new(), 0);
    for (start, end) in spans.iter().copied().filter(|(start, end)| start < end && *end <= chars.len()) {
        if start < at {
            continue; // one inside another: the first is shown
        }
        out += &escape(chars[at..start].iter().collect());
        out += &format!("<span underline=\"error\">{}</span>", escape(chars[start..end].iter().collect()));
        at = end;
    }
    out + &escape(chars[at..].iter().collect())
}

/// The characters from `start` to `end`.
pub fn cut(text: &str, start: usize, end: usize) -> String {
    text.chars().skip(start).take(end.saturating_sub(start)).collect()
}

/// The words a finding is about, which is what "Keep mine" remembers.
pub fn about(text: &str, found: &Found) -> String {
    cut(text, found.start, found.end)
}

/// Moving a block one place up or down, as the change to ask for. Nothing at either end.
pub fn step(doc: &Spine, id: BlockId, up: bool) -> Option<Op> {
    let blocks = doc.blocks();
    let first = usize::from(doc.properties().is_some());
    let at = blocks.iter().position(|b| b.id == id).filter(|at| *at >= first)?;
    let after = if up {
        if at == first {
            return None;
        }
        (at >= first + 2).then(|| blocks[at - 2].id)
    } else {
        Some(blocks.get(at + 1)?.id)
    };
    Some(Op::Move { id, after })
}

/// The next level when "Heading" is pressed: text, then a heading of each size, then text again.
pub fn next_level(level: u8) -> u8 {
    (level + 1) % 4
}

/// What is said about the checks, and whether it is the good news.
pub fn found_line(count: usize) -> (String, bool) {
    match count {
        0 => ("nothing to fix".to_string(), true),
        n => (format!("{n} to look at"), false),
    }
}

/// Where the folder is remembered between runs.
pub fn remembered(config: &Path) -> PathBuf {
    config.join("erle").join("folder")
}

/// The folder to open: the one asked for, else the one remembered, if it is still there.
pub fn folder(asked: Option<String>, config: &Path) -> Option<PathBuf> {
    asked
        .or_else(|| std::fs::read_to_string(remembered(config)).ok())
        .map(|f| PathBuf::from(f.trim()))
        .filter(|f| f.is_dir())
}

/// The look, in Erle's colours. GTK has no way to ask for dark inside a style sheet, so the
/// colours are put in here.
pub fn css(dark: bool) -> String {
    let live = if dark { "#7AA7E8" } else { "#2F63B0" };
    let (ground, sheet, ink, soft, line, mark, good) = if dark {
        ("#12161E", "#1A2030", "#EEF1F6", "#A3ADBE", "#2B3446", "#4A3F2A", "#6FD0A0")
    } else {
        ("#F5F6F3", "#FFFFFF", "#18233A", "#5A6577", "#DCE1E6", "#EEDDC0", "#1E7A4C")
    };
    format!(
        r#"
window, .ground {{ background: {ground}; color: {ink}; }}
.sheet {{ background: {sheet}; }}
.sidebar {{ background: {ground}; border-right: 1px solid {line}; }}
.sidebar row {{ padding: 8px 12px; border-radius: 8px; font: 600 15px "Inter", sans-serif; }}
.sidebar row:selected {{ background: {ink}; color: {sheet}; }}
.page {{ padding: 32px 48px 48px 48px; }}
.title {{ font: 700 28px "Space Grotesk", sans-serif; letter-spacing: -0.025em; margin-bottom: 24px; }}
.h1 {{ font: 700 21px "Space Grotesk", sans-serif; margin-top: 32px; margin-bottom: 4px; }}
.h2 {{ font: 700 17px "Space Grotesk", sans-serif; margin-top: 24px; margin-bottom: 4px; }}
.h3 {{ font: 600 15px "Inter", sans-serif; color: {soft}; margin-top: 16px; margin-bottom: 4px; }}
.text, .edited {{ font: 400 17px "Inter", sans-serif; margin-top: 6px; margin-bottom: 6px; }}
.edited {{ border-left: 3px solid {mark}; padding-left: 12px; margin-left: -15px; }}
.plain {{ font: 400 14px monospace; color: {soft}; margin-bottom: 12px; }}
.meta {{ font: 400 15px "Inter", sans-serif; color: {soft}; }}
.foot {{ padding: 8px 48px; border-top: 1px solid {line}; min-height: 40px; }}
.good {{ color: {good}; }}
.live {{ background: {live}; color: #FFFFFF; }}
.blocks, .blocks row {{ background: transparent; }}
.blocks {{ margin-left: -12px; margin-right: -12px; }}
.blocks row {{ padding: 0 12px; border-radius: 8px; }}
.blocks row:selected {{ background: {ground}; color: {ink}; }}
.blocks textview, .blocks textview text {{ background: {ground}; color: {ink}; font: 400 17px "Inter", sans-serif; }}
.blocks textview {{ padding: 8px; border-radius: 8px; }}
.write {{ margin-top: 24px; }}
.offer {{ border-radius: 999px; padding: 4px 14px; font: 600 15px "Inter", sans-serif; }}
.welcome {{ font: 700 40px "Space Grotesk", sans-serif; letter-spacing: -0.035em; }}
.fill {{ background: {ink}; color: {sheet}; border-radius: 8px; padding: 12px 24px; font: 600 17px "Inter", sans-serif; }}
entry.new {{ margin: 12px; }}
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use erle_core::spine::apply;

    fn doc(blocks: &[(u8, &str, Kind)]) -> Spine {
        blocks.iter().fold(Spine::default(), |s, (level, text, kind)| {
            let after = s.blocks().last().map(|b| b.id);
            apply(&s, &Op::Add { after, level: *level, text: (*text).into(), kind: *kind }).unwrap()
        })
    }

    #[test]
    fn the_line_under_a_document_says_whose_it_is_and_little_else() {
        assert_eq!(whose(&Spine::default()), "Nothing here yet");
        assert_eq!(whose(&doc(&[(0, "one", Kind::Said)])), "1 word, all yours");
        let mine = doc(&[(1, "Ask", Kind::Hand), (0, "the list goes out friday", Kind::Said), (0, "It's a big list.", Kind::Repaired)]);
        assert_eq!(whose(&mine), "10 words, all yours");
        let edited = apply(&mine, &Op::Rework { id: 1, text: "the list goes out Monday".into(), kind: Kind::Edited }).unwrap();
        assert_eq!(whose(&edited), "10 words, 5 from the editor");
    }

    #[test]
    fn a_block_is_shown_as_what_it_is() {
        let d = doc(&[(1, "Ask", Kind::Hand), (2, "Why", Kind::Hand), (0, "said", Kind::Said), (0, "| a | b |", Kind::Hand), (0, "```\ncode\n```", Kind::Hand)]);
        let d = apply(&d, &Op::Rework { id: 2, text: "edited".into(), kind: Kind::Edited }).unwrap();
        assert_eq!(d.blocks().iter().map(style).collect::<Vec<_>>(), ["h1", "h2", "edited", "plain", "plain"]);
    }

    #[test]
    fn what_was_found_is_underlined_where_it_is_and_nothing_else_is_markup() {
        let f = |start: usize, end: usize| (start, end);
        assert_eq!(marked("a <b> & c", &[]), "a &lt;b&gt; &amp; c");
        assert_eq!(marked("I recieve é <x>", &[f(2, 9)]), "I <span underline=\"error\">recieve</span> é &lt;x&gt;");
        assert_eq!(marked("née recieve", &[f(4, 11), f(5, 8), f(0, 99)]), "née <span underline=\"error\">recieve</span>");
        assert_eq!(cut("née recieve", 4, 11), "recieve");
    }

    #[test]
    fn a_block_moves_one_place_and_never_above_the_properties() {
        let texts = |d: &Spine| d.blocks().iter().map(|b| b.text.clone()).collect::<Vec<_>>();
        let d = doc(&[(0, "a", Kind::Said), (0, "b", Kind::Said), (0, "c", Kind::Said)]);
        assert_eq!(step(&d, 0, true), None);
        assert_eq!(step(&d, 2, false), None);
        assert_eq!(step(&d, 9, true), None);
        assert_eq!(texts(&apply(&d, &step(&d, 2, true).unwrap()).unwrap()), ["a", "c", "b"]);
        assert_eq!(texts(&apply(&d, &step(&d, 1, true).unwrap()).unwrap()), ["b", "a", "c"]);
        assert_eq!(texts(&apply(&d, &step(&d, 0, false).unwrap()).unwrap()), ["b", "a", "c"]);
        let p = apply(&Spine::default(), &Op::Absorb { markdown: "---\na: b\n---\n\none\n\ntwo\n".into() }).unwrap();
        let (props, one, two) = (p.blocks()[0].id, p.blocks()[1].id, p.blocks()[2].id);
        assert_eq!((step(&p, props, false), step(&p, one, true)), (None, None));
        let moved = apply(&p, &step(&p, two, true).unwrap()).unwrap();
        assert_eq!(moved.blocks().iter().map(|b| b.id).collect::<Vec<_>>(), [props, two, one]);
        assert_eq!((0..5).map(next_level).collect::<Vec<_>>(), [1, 2, 3, 0, 1]);
        assert_eq!((found_line(0), found_line(2)), (("nothing to fix".into(), true), ("2 to look at".into(), false)));
    }

    #[test]
    fn the_folder_is_the_one_asked_for_or_the_one_remembered_if_it_is_still_there() {
        let disk = tempfile::tempdir().unwrap();
        let (config, notes) = (disk.path().join("config"), disk.path().join("Notes"));
        std::fs::create_dir_all(&notes).unwrap();
        assert_eq!(folder(None, &config), None);
        assert_eq!(folder(Some(notes.display().to_string()), &config), Some(notes.clone()));
        std::fs::create_dir_all(remembered(&config).parent().unwrap()).unwrap();
        std::fs::write(remembered(&config), format!("{}\n", notes.display())).unwrap();
        assert_eq!(folder(None, &config), Some(notes.clone()));
        std::fs::remove_dir(&notes).unwrap();
        assert_eq!(folder(None, &config), None, "a folder that has gone is asked for again");
    }

    #[test]
    fn both_looks_set_every_style_the_window_uses() {
        for dark in [false, true] {
            let css = css(dark);
            for class in ["h1", "h2", "h3", "text", "edited", "plain", "title", "meta", "foot", "welcome", "fill", "sidebar", "page"] {
                assert!(css.contains(&format!(".{class}")), "{class}");
            }
        }
        assert_ne!(css(false), css(true));
    }
}
