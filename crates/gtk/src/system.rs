//! The desktop design system: the grid and the type, as values the window is built from.
//!
//! It follows Elg's: the type is the design and it is one scale, each size 1.2 times the last
//! from the 17 px that is read; text is set in one column and read down one left edge. And it
//! keeps Erle's own rule from the phone: whole pixels, on lines that are multiples of four.
//!
//! Nothing in the window has a size, a space or a colour that is not named here.

/// The grid's unit. Every size, space and line in the window is a whole number of these.
#[cfg_attr(not(test), allow(dead_code))]
pub const UNIT: i32 = 4;

/// One size of type: what it is for, its size and its line in pixels, its weight, and whether
/// it is set in the face of headings.
pub struct Type {
    #[cfg_attr(not(test), allow(dead_code))]
    pub name: &'static str,
    pub size: i32,
    pub line: i32,
    pub weight: i32,
    pub display: bool,
}

/// Three weights, each with a job.
pub const READS: i32 = 400;
pub const PRESSES: i32 = 600;
pub const HEADS: i32 = 700;

/// The scale: 14, 17, 20, 24, 29. Five sizes, and nothing is set in a sixth.
pub const ASIDE: Type = Type { name: "aside", size: 14, line: 20, weight: READS, display: false };
pub const PRESS: Type = Type { name: "press", size: 14, line: 20, weight: PRESSES, display: false };
pub const TEXT: Type = Type { name: "text", size: 17, line: 28, weight: READS, display: false };
pub const THIRD: Type = Type { name: "h3", size: 17, line: 28, weight: PRESSES, display: false };
pub const SECOND: Type = Type { name: "h2", size: 20, line: 28, weight: HEADS, display: true };
pub const FIRST: Type = Type { name: "h1", size: 24, line: 32, weight: HEADS, display: true };
pub const TITLE: Type = Type { name: "title", size: 29, line: 36, weight: HEADS, display: true };
#[cfg(test)]
pub const TYPE: [&Type; 7] = [&ASIDE, &PRESS, &TEXT, &THIRD, &SECOND, &FIRST, &TITLE];

/// The faces. Headings travel with the app (`packaging/fonts`); the rest is Inter where the
/// computer has it and the computer's own face where it has not.
pub const DISPLAY: &str = "\"Space Grotesk\", \"Inter\", sans-serif";
pub const BODY: &str = "\"Inter\", sans-serif";

/// Across the window: the list, then the page. On the page, a margin for marks and one column
/// of text, with at least `SIDE` of ground on either side.
pub const LIST: i32 = 240;
pub const COLUMN: i32 = 640;
pub const MARGIN: i32 = 24;
pub const SIDE: i32 = 48;
/// Down the window: a bar that says where you are and holds what is pressed, the page, and a
/// foot that says how the document stands. Bar and foot are the same height.
pub const BAR: i32 = 48;
/// The window as it opens: the list, and the column with room around it.
pub const WIDE: i32 = LIST + SIDE + MARGIN + COLUMN + MARGIN + SIDE + 96;
pub const TALL: i32 = 760;
/// Under this the bar shows what it does, and not the keys as well.
pub const TIGHT: i32 = WIDE - 16;
/// Under this the list lies over the page instead of beside it.
pub const NARROW: i32 = LIST + COLUMN + 2 * SIDE;
/// No smaller than this: a phone held upright.
pub const LEAST: (i32, i32) = (360, 360);

/// Space: how far apart things are says how much they have to do with each other.
pub const JOINED: i32 = 4; // a heading and what it heads
pub const CLOSE: i32 = 8; // one button and the next
pub const INSIDE: i32 = 12; // from the edge of a thing to what is in it; one paragraph and the next
pub const APART: i32 = 16; // before a third heading
pub const GROUP: i32 = 24; // before a second heading; the title and the document
pub const PART: i32 = 32; // before a first heading; the top of the page
/// In the list, the sign that says a folder is open, and how much further in each step is: a
/// document's name stands right under its folder's.
pub const SIGN: i32 = 16;
pub const IN: i32 = SIGN + JOINED;
/// What is pressed: a row in the list, a button.
pub const ROW: i32 = 36;
pub const BUTTON: i32 = 32;
/// Shape: a pill for what is offered, round for what is pressed, less for what is selected.
pub const PILL: i32 = 999;
pub const ROUND: i32 = 8;

/// The card over the bar: as wide as the column. A word on it with what it means, and the drawing
/// of that. Four words fit beside each other.
pub const CARD: i32 = COLUMN - 2 * INSIDE;
pub const TILE: i32 = 144;
pub const DRAWING: i32 = 56;

/// What the floating bar and the line above it cover at the bottom of the page.
pub const COVERED: i32 = 2 * BUTTON + GROUP + PART + 4 * JOINED + CLOSE;

pub struct Colours {
    pub ground: &'static str,
    pub sheet: &'static str,
    pub ink: &'static str,
    pub soft: &'static str,
    pub line: &'static str,
    pub good: &'static str,
    pub live: &'static str,
    /// Under a word: spelling, grammar, and commas and capitals. Told apart by whoever does not
    /// see red from green too, by how light they are.
    pub slips: [&'static str; 3],
}

const LIGHT: Colours = Colours { ground: "#F5F6F3", sheet: "#FFFFFF", ink: "#18233A", soft: "#5A6577", line: "#DCE1E6", good: "#1E7A4C", live: "#2F63B0", slips: ["#A8201A", "#BC7C00", "#6B4BB8"] };
const DARK: Colours = Colours { ground: "#12161E", sheet: "#1A2030", ink: "#EEF1F6", soft: "#A3ADBE", line: "#2B3446", good: "#6FD0A0", live: "#7AA7E8", slips: ["#F2705C", "#F0CB6A", "#B49AF5"] };

pub fn colours(dark: bool) -> &'static Colours {
    if dark { &DARK } else { &LIGHT }
}

fn face(t: &Type) -> String {
    format!("font-family: {}; font-size: {}px; font-weight: {}; line-height: {}px;", if t.display { DISPLAY } else { BODY }, t.size, t.weight, t.line)
}

/// The window's style sheet. GTK cannot ask for dark inside a style sheet, so the colours are
/// put in here.
pub fn css(dark: bool) -> String {
    let Colours { ground, sheet, ink, soft, line, good, live, .. } = colours(dark);
    let (aside, press, text, title, second, third) = (face(&ASIDE), face(&PRESS), face(&TEXT), face(&TITLE), face(&SECOND), face(&THIRD));
    // A row or a button is as tall as the grid says: its line, and the same above as below.
    let pad = |tall: i32, t: &Type| (tall - t.line) / 2;
    let (row, button) = (pad(ROW, &PRESS), pad(BUTTON, &PRESS));
    let edge = SIDE + MARGIN;
    format!(
        r#"
window {{ font-family: {BODY}; }}
window, .ground {{ background: {ground}; color: {ink}; }}
.sheet {{ background: {sheet}; }}
headerbar {{ min-height: {BAR}px; padding: 0 {INSIDE}px; background: {ground}; box-shadow: none; border-bottom: 1px solid {line}; }}
headerbar button {{ {press} min-height: {BUTTON}px; padding: 0 {INSIDE}px; border-radius: {ROUND}px; }}
headerbar .title {{ {press} margin: 0; }}
.sidebar {{ background: {ground}; border-right: 1px solid {line}; padding: {CLOSE}px; }}
.sidebar list {{ background: transparent; }}
textview.note, textview.note text {{ {text} background: {ground}; color: {ink}; }}
textview.note {{ padding: {INSIDE}px; border-radius: {ROUND}px; min-height: 280px; }}
.find {{ {aside} color: {soft}; background: {sheet}; border: 1px solid {line}; box-shadow: none; min-height: {BUTTON}px; margin: {CLOSE}px; padding: 0 {INSIDE}px; border-radius: {ROUND}px; }}
.sidebar row {{ {aside} min-height: {line20}px; padding: {row}px {INSIDE}px; border-radius: {ROUND}px; }}
.sidebar row.heading {{ color: {soft}; padding: {JOINED}px {INSIDE}px; }}
.sidebar row:selected {{ {press} background: {line}; color: {ink}; }}
.small {{ {aside} color: {soft}; }}
row:selected .small {{ color: inherit; }}
.page {{ padding: {PART}px {edge}px {SIDE}px {edge}px; }}
.title {{ {title} margin-bottom: {GROUP}px; }}
.meta {{ {aside} color: {soft}; }}
.part {{ {second} margin: {PART}px 0 {CLOSE}px 0; }}
.title + .part {{ margin-top: 0; }}
.third {{ {third} }}
.aside {{ {aside} }}
.card {{ background: {sheet}; color: {ink}; border-radius: {ROUND}px; padding: {INSIDE}px; box-shadow: 0 6px 24px rgba(0,0,0,0.16), 0 0 0 1px {line}; }}
.tile {{ color: {ink}; background: none; box-shadow: none; border: 1px solid {line}; border-radius: {ROUND}px; padding: {INSIDE}px; font-weight: {READS}; }}
.chip {{ {press} color: {ink}; min-height: {line20}px; min-width: 0; padding: {button}px {INSIDE}px; border: 1px solid {line}; border-radius: {PILL}px; background: none; box-shadow: none; }}
.tile:hover, .chip:hover {{ background: {line}; }}
.chip.on {{ background: {line}; }}
.card .ask {{ {aside} min-height: {ROW}px; border-radius: {ROUND}px; }}
.group {{ background: {sheet}; border: 1px solid {line}; border-radius: {ROUND}px; }}
.group > box {{ padding: {INSIDE}px {APART}px; }}
.group > box + box {{ border-top: 1px solid {line}; }}
.group > box.form {{ padding: {APART}px; }}
.choice {{ background: {line}; border-radius: {ROUND}px; padding: {JOINED}px; margin-bottom: {INSIDE}px; }}
.choice button {{ {press} min-height: {BUTTON}px; padding: 0 {APART}px; border-radius: {JOINED}px; background: none; box-shadow: none; }}
.choice button:checked {{ background: {ink}; color: {sheet}; }}
.form entry {{ {text} min-height: {ROW}px; }}
.good {{ color: {good}; }}
.foot {{ min-height: {BUTTON}px; }}
.floatbar {{ background: {sheet}; border-radius: {PILL}px; padding: {JOINED}px; box-shadow: 0 6px 24px rgba(0,0,0,0.16), 0 0 0 1px {line}; }}
.floatbar.foot {{ padding: {JOINED}px {JOINED}px {JOINED}px {APART}px; }}
.floatbar.two {{ padding: {JOINED}px {INSIDE}px {INSIDE}px {INSIDE}px; border-radius: {ROUND}px; }}
.floatbar.two .offer {{ padding: {button}px {INSIDE}px; }}
.floatbar button {{ {press} min-height: {BUTTON}px; padding: 0 {APART}px; border-radius: {PILL}px; background: none; }}
.floatbar button:hover {{ background: {line}; }}
.floatbar button.on {{ background: {ink}; color: {sheet}; }}
.floatbar button.round {{ min-width: {BUTTON}px; padding: 0; margin: 0 {CLOSE}px; background: {ink}; color: {sheet}; }}
.floatbar button.round:hover {{ background: {soft}; }}
.floatbar button.live, .floatbar button.live:hover {{ background: {live}; color: #FFFFFF; }}
.floatbar button.live label {{ color: #FFFFFF; }}
toast {{ margin-bottom: {COVERED}px; }}
.floatbar .keys {{ {aside} color: {soft}; }}
.floatbar button.on .keys {{ color: {sheet}; }}
.page {{ padding-bottom: {COVERED}px; }}
.blocks, .blocks row {{ background: transparent; }}
textview.writing, textview.writing text {{ {text} line-height: normal; background: {sheet}; color: {ink}; caret-color: {ink}; }}
.offer {{ {press} min-height: {line20}px; padding: {button}px {APART}px; border-radius: {PILL}px; }}
.welcome {{ {title} margin: {PART}px 0; }}
headerbar button.on {{ background: {ink}; color: {sheet}; }}
.bar {{ {aside} color: {soft}; background: {sheet}; border: 1px solid {line}; min-height: {BUTTON}px; min-width: {LIST}px; padding: 0 {APART}px; border-radius: {ROUND}px; }}
.footband {{ border-top: 1px solid {line}; }}
.palette .ask {{ {text} min-height: {BAR}px; margin: {CLOSE}px; border-radius: {ROUND}px; }}
.actions {{ background: transparent; padding: 0 {CLOSE}px {CLOSE}px {CLOSE}px; }}
.actions row {{ {press} min-height: {line20}px; padding: {row}px {INSIDE}px; border-radius: {ROUND}px; }}
.actions row:selected {{ background: {ink}; color: {sheet}; }}
.files {{ background: transparent; padding: 0 {CLOSE}px {CLOSE}px {CLOSE}px; }}
.files row {{ {aside} min-height: {line20}px; padding: {row}px {INSIDE}px; border-radius: {ROUND}px; }}
.files row:selected {{ background: {ink}; color: {sheet}; }}
.seek {{ padding: {JOINED}px {APART}px; }}
.seek entry, .foot entry {{ {aside} min-height: {BUTTON}px; background: none; outline: none; box-shadow: none; }}
dialog button {{ {press} }}
dialog button.suggested-action {{ background: {ink}; color: {sheet}; }}
.keys {{ {aside} font-family: monospace; opacity: 0.7; }}
.fill {{ {press} background: {ink}; color: {sheet}; min-height: {line20}px; padding: {row}px {GROUP}px; border-radius: {ROUND}px; }}
"#,
        line20 = PRESS.line,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_and_every_space_is_on_the_grid() {
        for t in TYPE {
            assert_eq!(t.line % UNIT, 0, "{}", t.name);
            assert!(t.line > t.size, "{}", t.name);
        }
        for space in [LIST, COLUMN, MARGIN, SIDE, BAR, WIDE, TALL, CARD, TILE, DRAWING, JOINED, CLOSE, INSIDE, APART, GROUP, PART, ROW, BUTTON, ROUND] {
            assert_eq!(space % UNIT, 0, "{space}");
        }
        // A row and a button sit centred on their line, in whole pixels.
        assert_eq!(((ROW - PRESS.line) % 2, (BUTTON - PRESS.line) % 2), (0, 0));
    }

    #[test]
    fn the_type_is_one_scale_from_the_size_that_is_read() {
        let mut sizes: Vec<i32> = TYPE.iter().map(|t| t.size).collect();
        sizes.dedup();
        assert_eq!(sizes, [14, 17, 20, 24, 29]);
        for pair in sizes.windows(2) {
            let step = f64::from(pair[1]) / f64::from(pair[0]);
            assert!((1.17..=1.23).contains(&step), "{pair:?} is {step:.3} apart");
        }
        // Reading text is set about 1.5 apart, headings 1.2 to 1.4, as Elg's are.
        assert!((1.45..=1.7).contains(&(f64::from(TEXT.line) / f64::from(TEXT.size))));
        for t in [&SECOND, &FIRST, &TITLE] {
            assert!((1.2..=1.4).contains(&(f64::from(t.line) / f64::from(t.size))), "{}", t.name);
            assert!(t.display && t.weight == HEADS);
        }
    }

    #[test]
    fn the_column_is_a_good_measure_and_the_window_holds_it() {
        // About 0.5 of the size per character in Inter: 60 to 80 characters to a line.
        let characters = f64::from(COLUMN) / (f64::from(TEXT.size) * 0.5);
        assert!((60.0..=80.0).contains(&characters), "{characters}");
        const { assert!(WIDE >= LIST + COLUMN + 2 * (SIDE + MARGIN)) };
    }

    /// GTK says nothing about a style that is not there: the words are drawn in the size and the
    /// space of whatever is around them.
    #[test]
    fn every_style_the_window_asks_for_is_in_the_design() {
        let css = css(false);
        let theirs = ["flat", "suggested-action", "circular", "dim-label"]; // libadwaita's own
        let sources = [include_str!("main.rs"), include_str!("files.rs"), include_str!("setup.rs"), include_str!("page.rs"), include_str!("seek.rs"), include_str!("tree.rs"), include_str!("writing.rs"), include_str!("cards.rs")];
        let (mut asked, mut missing) = (0, Vec::new());
        for line in sources.iter().flat_map(|s| s.lines()) {
            let named = line.split("add_css_class(\"").skip(1).filter_map(|rest| rest.split('"').next());
            let labels = line.split("label(").skip(1).filter_map(|rest| rest.split_once(", \"")).filter_map(|(_, class)| class.split_once("\")")).map(|(class, _)| class);
            for class in named.chain(labels).filter(|c| !c.contains(['"', ' ', '(']) && !theirs.contains(c)) {
                asked += 1;
                if ![" ", ",", ".", ":"].iter().any(|end| css.contains(&format!(".{class}{end}"))) {
                    missing.push(format!(".{class} in {}", line.trim()));
                }
            }
        }
        assert!(missing.is_empty(), "not in the design:\n{}", missing.join("\n"));
        assert!(asked > 30, "{asked}");
    }

    #[test]
    fn both_looks_set_every_style_the_window_uses_and_nothing_off_the_scale() {
        for dark in [false, true] {
            let css = css(dark);
            for class in ["title", "part", "third", "group", "choice", "form", "meta", "foot", "welcome", "fill", "sidebar", "page", "offer", "good", "live", "heading", "bar", "footband", "palette", "actions", "files", "seek", "small", "keys", "round", "find"] {
                assert!(css.contains(&format!(".{class}")), "{class}");
            }
            let sizes: Vec<&str> = css.split("font-size: ").skip(1).map(|rest| rest.split("px").next().unwrap()).collect();
            assert!(sizes.iter().all(|s| ["14", "17", "20", "24", "29"].contains(s)), "{sizes:?}");
        }
        assert_ne!(css(false), css(true));
    }
}
