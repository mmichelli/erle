//! Everything the app can be asked to do, by name, and the keys for each in three habits: VS
//! Code's, Vim's and Emacs's. The actions bar lists these; the keyboard runs them.
//!
//! A document here is a list of parts, so the keys are the ones each habit uses for lines:
//! Alt+Up moves a line in VS Code, `dd` deletes one in Vim, `M-<up>` moves a heading in Emacs's
//! Org. Nobody has to learn a fourth set.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Actions,
    Speak,
    Order,
    Editor,
    Ask,
    Next,
    Previous,
    MoveUp,
    MoveDown,
    Heading,
    Rewrite,
    Write,
    Cut,
    Undo,
    Redo,
    /// Other words for the one the cursor is in.
    Others,
    /// Who did what the sentence says was done.
    Who,
    /// What is worth remembering of the words that were put right.
    Learnt,
    /// Put right everything that is sure.
    FixAll,
    Accept,
    Dismiss,
    Files,
    NewDocument,
    Seek,
    SeekNext,
    SeekPrevious,
    Side,
    NextDocument,
    PreviousDocument,
    NewKind,
    Whose,
    Setup,
    Folder,
    KeysVsCode,
    KeysVim,
    KeysEmacs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Habit {
    VsCode,
    Vim,
    Emacs,
}

impl Habit {
    pub fn name(self) -> &'static str {
        match self {
            Habit::VsCode => "vscode",
            Habit::Vim => "vim",
            Habit::Emacs => "emacs",
        }
    }
    pub fn named(name: &str) -> Habit {
        match name.trim() {
            "vim" => Habit::Vim,
            "emacs" => Habit::Emacs,
            _ => Habit::VsCode,
        }
    }
}

pub struct Action {
    pub act: Act,
    /// What it is called in the actions bar. A group, a colon, and what it does.
    pub name: &'static str,
    /// Its keys in VS Code's, Vim's and Emacs's habit: presses apart by a space, each press
    /// its modifiers and a key. A line stands between two ways to ask, the first of which is
    /// shown. Empty where a habit has none.
    keys: [&'static str; 3],
    /// Whether it runs while words are being written in a field that is not the document.
    pub anywhere: bool,
}

const fn action(act: Act, name: &'static str, keys: [&'static str; 3], anywhere: bool) -> Action {
    Action { act, name, keys, anywhere }
}

pub const ACTIONS: &[Action] = &[
    action(Act::Actions, "Show all actions", ["Ctrl+Shift+p", ":", "Alt+x"], true),
    action(Act::Speak, "Document: Start or stop speaking", ["Ctrl+Shift+Space", "Space", "Ctrl+c Ctrl+Space"], true),
    action(Act::Files, "Files: Open or search", ["Ctrl+p | Ctrl+Shift+f", "Ctrl+p | g /", "Ctrl+x Ctrl+f | Ctrl+x b | Ctrl+x p f | Ctrl+x p g"], false),
    action(Act::Seek, "Find: Search this document", ["Ctrl+f", "/", "Ctrl+s"], false),
    action(Act::SeekNext, "Find: Next", ["F3", "n", "F3"], false),
    action(Act::SeekPrevious, "Find: Previous", ["Shift+F3", "Shift+n", "Ctrl+r | Shift+F3"], false),
    action(Act::Side, "Sidebar: Show or hide", ["Ctrl+b | F9", "g b | F9", "Ctrl+x d | F9"], false),
    action(Act::Order, "Document: Start or stop reordering", ["Ctrl+Shift+o", "g o", "Ctrl+c Ctrl+o"], true),
    action(Act::Editor, "Document: Suggest changes", ["Ctrl+Shift+e", "g e", "Ctrl+c Ctrl+e"], true),
    action(Act::Ask, "Document: Ask for a change", ["Ctrl+i", "g a", "Ctrl+c Ctrl+a"], true),
    action(Act::Next, "Go: Next line", ["", "j", "Ctrl+n"], false),
    action(Act::Previous, "Go: Previous line", ["", "k", "Ctrl+p"], false),
    action(Act::NextDocument, "Go: Next document", ["Ctrl+Page_Down", "g t", "Ctrl+x Right"], false),
    action(Act::PreviousDocument, "Go: Previous document", ["Ctrl+Page_Up", "g Shift+t", "Ctrl+x Left"], false),
    action(Act::MoveUp, "Paragraph: Move up", ["Alt+Up", "Shift+k", "Alt+Up"], false),
    action(Act::MoveDown, "Paragraph: Move down", ["Alt+Down", "Shift+j", "Alt+Down"], false),
    action(Act::Heading, "Paragraph: Change heading level", ["Ctrl+Shift+h", "g h", "Alt+Right"], false),
    action(Act::Rewrite, "Go: Back to writing", ["Ctrl+1", "i", "Ctrl+c Ctrl+c"], false),
    action(Act::Write, "Paragraph: Add one below", ["Ctrl+Return", "o", "Alt+Return"], false),
    action(Act::Cut, "Paragraph: Cut", ["Ctrl+Shift+k", "d d", "Ctrl+Shift+BackSpace"], false),
    action(Act::Undo, "Undo", ["Ctrl+z", "u", "Ctrl+/"], false),
    action(Act::Redo, "Redo", ["Ctrl+Shift+z", "Ctrl+r", "Ctrl+?"], false),
    action(Act::Others, "Word: Other words", ["Shift+F7", "z o | Shift+F7", "Ctrl+c w | Shift+F7"], false),
    action(Act::Who, "Sentence: Say who did it", ["Ctrl+Shift+y", "g w", "Ctrl+c Ctrl+w"], false),
    action(Act::Learnt, "Document: Worth remembering", ["", "", ""], false),
    action(Act::FixAll, "Document: Fix all", ["Ctrl+Alt+.", "g =", "Ctrl+c Ctrl+f"], false),
    action(Act::Accept, "Suggestion: Accept", ["Ctrl+.", "z =", "Alt+$"], false),
    action(Act::Dismiss, "Suggestion: Keep what I wrote", ["Ctrl+Shift+. | Ctrl+> | Ctrl+:", "z g", "Ctrl+c Ctrl+k"], false),
    action(Act::NewDocument, "New document", ["Ctrl+n", "Ctrl+n", "Ctrl+x Ctrl+n"], false),
    action(Act::NewKind, "New template", ["", "", ""], false),
    action(Act::Whose, "Document: Count who wrote what", ["", "", ""], true),
    action(Act::Setup, "Erle: Settings", ["Ctrl+,", "g ,", "Ctrl+c ,"], false),
    action(Act::Folder, "Erle: Choose your notes folder", ["", "", ""], false),
    action(Act::KeysVsCode, "Shortcuts: VS Code keys", ["", "", ""], false),
    action(Act::KeysVim, "Shortcuts: Vim keys", ["", "", ""], false),
    action(Act::KeysEmacs, "Shortcuts: Emacs keys", ["", "", ""], false),
];

impl Action {
    fn ways(&self, habit: Habit) -> impl Iterator<Item = Vec<&'static str>> {
        self.keys[habit as usize].split(" | ").map(|way| way.split_whitespace().collect::<Vec<_>>()).filter(|way| !way.is_empty())
    }

    fn presses(&self, habit: Habit) -> Vec<&'static str> {
        self.ways(habit).next().unwrap_or_default()
    }

    /// Its keys as that habit writes them: `Ctrl+Shift+P`, `dd`, `C-x C-f`.
    pub fn shown(&self, habit: Habit) -> String {
        let presses = self.presses(habit);
        let key = |k: &str| match k {
            "Return" => "Enter".to_string(),
            "Page_Down" => "PgDn".to_string(),
            "Page_Up" => "PgUp".to_string(),
            one if one.chars().count() == 1 => one.to_uppercase(),
            other => other.to_string(),
        };
        let parts = |press: &'static str| {
            let mut mods: Vec<&str> = press.split('+').filter(|p| !p.is_empty()).collect();
            // "Ctrl++" would be a plus key; none is bound, so the last piece is the key.
            let last = mods.pop().unwrap_or("");
            (mods, last)
        };
        match habit {
            Habit::VsCode => presses.iter().map(|p| { let (mods, k) = parts(p); mods.iter().map(|m| format!("{m}+")).collect::<String>() + &key(k) }).collect::<Vec<_>>().join(" "),
            Habit::Vim => presses
                .iter()
                .map(|p| {
                    let (mods, k) = parts(p);
                    match (mods.as_slice(), k) {
                        ([], "Space") => "Space".to_string(),
                        ([], k) => k.to_string(),
                        (["Shift"], k) if k.chars().count() == 1 => k.to_uppercase(),
                        (["Ctrl"], k) => format!("<C-{k}>"),
                        _ => (*p).to_string(),
                    }
                })
                .collect(),
            Habit::Emacs => presses
                .iter()
                .map(|p| {
                    let (mods, k) = parts(p);
                    let k = match k { "Return" => "RET".to_string(), "Space" => "SPC".to_string(), "Up" | "Down" | "Left" | "Right" => format!("<{}>", k.to_lowercase()), k => k.to_string() };
                    mods.iter().map(|m| match *m { "Ctrl" => "C-", "Alt" => "M-", _ => "S-" }).collect::<String>() + &k
                })
                .collect::<Vec<_>>()
                .join(" "),
        }
    }
}

/// One press as the bindings write it: `Ctrl+Shift+p`, `Shift+j`, `:`, `Down`. A letter is
/// written small with Shift named; a sign that takes Shift to type is written as the sign.
pub fn press(ctrl: bool, alt: bool, shift: bool, typed: Option<char>, name: &str) -> String {
    let (key, shift) = match typed.filter(|c| !c.is_control() && *c != ' ') {
        Some(c) if c.is_alphabetic() => (c.to_lowercase().to_string(), shift),
        Some(c) => (c.to_string(), shift && c.is_ascii_digit()),
        None => (if name == "space" { "Space".to_string() } else { name.to_string() }, shift),
    };
    format!("{}{}{}{key}", if ctrl { "Ctrl+" } else { "" }, if alt { "Alt+" } else { "" }, if shift { "Shift+" } else { "" })
}

/// Where the words typed now would go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Writing {
    Nothing,
    /// The open document.
    Page,
    /// Some other field: a name, a setting.
    Field,
}

#[derive(Debug, PartialEq)]
pub enum Heard {
    /// The keys so far are an action's.
    Run(Act),
    /// They begin one; the next press may finish it.
    More,
    /// They are nobody's. The press is left for the window.
    Nothing,
}

/// Take one more press. `so_far` holds the presses of a binding not yet finished, and is
/// emptied when they run something or turn out to be nothing.
pub fn hear(habit: Habit, so_far: &mut Vec<String>, pressed: String, writing: Writing) -> Heard {
    so_far.push(pressed);
    // While words are being written a bare key is a letter. Only keys held with Ctrl or Alt run,
    // and those that write nothing.
    let held = |way: &[&str]| way.first().is_some_and(|p| p.starts_with("Ctrl+") || p.starts_with("Alt+") || p.ends_with("F3") || p.ends_with("F7") || p.ends_with("F9"));
    let fits = |(a, way): &(&Action, Vec<&str>)| (writing == Writing::Nothing || (held(way) && (a.anywhere || writing == Writing::Page))) && way.len() >= so_far.len() && way.iter().zip(so_far.iter()).all(|(want, got)| want == got);
    let mut begun = ACTIONS.iter().flat_map(|a| a.ways(habit).map(move |way| (a, way))).filter(fits).peekable();
    if begun.peek().is_none() {
        // A press that finishes nothing may still begin something.
        let last = so_far.pop().expect("just pushed");
        let alone = so_far.is_empty();
        so_far.clear();
        return if alone { Heard::Nothing } else { hear(habit, so_far, last, writing) };
    }
    if let Some(done) = begun.find(|(_, way)| way.len() == so_far.len()) {
        so_far.clear();
        return Heard::Run(done.0.act);
    }
    Heard::More
}

/// Whether every word typed is somewhere in `name`.
pub fn asks_for(typed: &str, name: &str) -> bool {
    typed.split_whitespace().all(|w| name.to_lowercase().contains(&w.to_lowercase()))
}

impl Act {
    /// Whether it asks the AI. Without one it is not offered.
    pub fn asks_ai(self) -> bool {
        matches!(self, Act::Editor | Act::Ask)
    }

    /// Its keys, the way this habit writes them.
    pub fn shown(self, habit: Habit) -> String {
        ACTIONS.iter().find(|a| a.act == self).expect("it is an action").shown(habit)
    }
}

/// The actions the words typed in the bar ask for: every word typed is somewhere in the name.
/// `ai` is whether there is one to ask.
pub fn matching(typed: &str, ai: bool) -> Vec<&'static Action> {
    let words: Vec<String> = typed.split_whitespace().map(str::to_lowercase).collect();
    ACTIONS.iter().filter(|a| a.act != Act::Actions && (ai || !a.act.asks_ai()) && words.iter().all(|w| a.name.to_lowercase().contains(w))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(habit: Habit, presses: &[&str]) -> Vec<Heard> {
        let mut so_far = Vec::new();
        presses.iter().map(|p| hear(habit, &mut so_far, (*p).to_string(), Writing::Nothing)).collect()
    }

    #[test]
    fn no_two_actions_share_keys_and_none_hides_behind_another() {
        for habit in [Habit::VsCode, Habit::Vim, Habit::Emacs] {
            let all: Vec<Vec<&str>> = ACTIONS.iter().flat_map(|a| a.ways(habit)).collect();
            for (i, a) in all.iter().enumerate() {
                for (j, b) in all.iter().enumerate() {
                    assert!(i == j || !b.starts_with(a), "{habit:?}: {a:?} would run before {b:?} could be typed");
                }
            }
        }
    }

    #[test]
    fn every_action_that_changes_something_has_keys_in_every_habit() {
        for a in ACTIONS.iter().filter(|a| !matches!(a.act, Act::Folder | Act::Whose | Act::Learnt | Act::NewKind | Act::KeysVsCode | Act::KeysVim | Act::KeysEmacs)) {
            for habit in [Habit::VsCode, Habit::Vim, Habit::Emacs] {
                // The arrows go from line to line without being asked for.
                let arrows = habit == Habit::VsCode && matches!(a.act, Act::Next | Act::Previous);
                assert!(arrows || !a.presses(habit).is_empty(), "{} in {habit:?}", a.name);
            }
        }
    }

    #[test]
    fn what_a_button_says_finds_what_it_does() {
        for (says, act) in [("speak", Act::Speak), ("order", Act::Order), ("suggest", Act::Editor), ("files", Act::Files), ("other words", Act::Others), ("fix all", Act::FixAll)] {
            assert!(matching(says, true).iter().any(|a| a.act == act), "{says}");
        }
    }

    #[test]
    fn what_needs_an_ai_is_offered_only_with_one() {
        assert_eq!(matching("", true).len() - matching("", false).len(), 2);
        assert!(matching("", false).iter().all(|a| !a.act.asks_ai()));
        assert!(matching("suggestion", false).iter().any(|a| a.act == Act::Accept), "the dictionary suggests too");
    }

    #[test]
    fn each_habit_runs_its_own_keys() {
        assert_eq!(run(Habit::VsCode, &["Alt+Up", "Ctrl+Shift+k", "Ctrl+Shift+p"]), [Heard::Run(Act::MoveUp), Heard::Run(Act::Cut), Heard::Run(Act::Actions)]);
        assert_eq!(run(Habit::Vim, &["j", "d", "d", "Shift+j", "g", "Shift+t", ":"]), [
            Heard::Run(Act::Next), Heard::More, Heard::Run(Act::Cut), Heard::Run(Act::MoveDown), Heard::More, Heard::Run(Act::PreviousDocument), Heard::Run(Act::Actions),
        ]);
        assert_eq!(run(Habit::Emacs, &["Ctrl+n", "Ctrl+x", "Ctrl+f", "Alt+x", "Ctrl+c", "Ctrl+c"]), [
            Heard::Run(Act::Next), Heard::More, Heard::Run(Act::Files), Heard::Run(Act::Actions), Heard::More, Heard::Run(Act::Rewrite),
        ]);
        // Each finds with what the hand knows, and there can be more than one way.
        assert_eq!(run(Habit::VsCode, &["Ctrl+p", "Ctrl+Shift+f", "Ctrl+f", "F3", "Shift+F3", "Ctrl+b"]), [Act::Files, Act::Files, Act::Seek, Act::SeekNext, Act::SeekPrevious, Act::Side].map(Heard::Run));
        assert_eq!(run(Habit::Vim, &["Ctrl+p", "/", "n", "Shift+n", "F9"]), [Act::Files, Act::Seek, Act::SeekNext, Act::SeekPrevious, Act::Side].map(Heard::Run));
        assert_eq!(run(Habit::Emacs, &["Ctrl+x", "p", "g", "Ctrl+s", "Ctrl+r"]), [Heard::More, Heard::More, Heard::Run(Act::Files), Heard::Run(Act::Seek), Heard::Run(Act::SeekPrevious)]);
        // Vim's keys mean nothing in VS Code's habit.
        assert_eq!(run(Habit::VsCode, &["j", "d", "d"]), [Heard::Nothing, Heard::Nothing, Heard::Nothing]);
    }

    #[test]
    fn a_wrong_second_press_is_let_go_and_may_begin_again() {
        assert_eq!(run(Habit::Vim, &["d", "x", "d", "d"]), [Heard::More, Heard::Nothing, Heard::More, Heard::Run(Act::Cut)]);
        assert_eq!(run(Habit::Vim, &["d", "j"]), [Heard::More, Heard::Run(Act::Next)], "the j is its own key");
        assert_eq!(run(Habit::Vim, &["g", "d", "d"]), [Heard::More, Heard::More, Heard::Run(Act::Cut)]);
    }

    #[test]
    fn while_writing_only_what_runs_anywhere_is_heard() {
        let mut so_far = Vec::new();
        for (habit, key) in [(Habit::Vim, "j"), (Habit::Vim, "d"), (Habit::VsCode, "Ctrl+z"), (Habit::Emacs, "Ctrl+Shift+BackSpace"), (Habit::Vim, ":"), (Habit::Vim, "Space")] {
            assert_eq!(hear(habit, &mut so_far, key.into(), Writing::Field), Heard::Nothing, "{key} is typed, not run");
        }
        assert_eq!(hear(Habit::VsCode, &mut so_far, "Ctrl+Shift+p".into(), Writing::Field), Heard::Run(Act::Actions));
        assert_eq!(hear(Habit::VsCode, &mut so_far, "Ctrl+Shift+e".into(), Writing::Field), Heard::Run(Act::Editor));
        // In the document itself every held key is Erle's, and a bare one is still a letter.
        for (habit, key, heard) in [(Habit::VsCode, "Ctrl+z", Heard::Run(Act::Undo)), (Habit::VsCode, "Alt+Up", Heard::Run(Act::MoveUp)), (Habit::Emacs, "Ctrl+n", Heard::Run(Act::Next)), (Habit::Vim, "j", Heard::Nothing), (Habit::VsCode, "Down", Heard::Nothing), (Habit::VsCode, "F3", Heard::Run(Act::SeekNext)), (Habit::Vim, "n", Heard::Nothing)] {
            assert_eq!(hear(habit, &mut so_far, key.into(), Writing::Page), heard, "{key}");
        }
    }

    #[test]
    fn a_press_is_written_the_way_the_bindings_are() {
        assert_eq!(press(true, false, true, Some('P'), "P"), "Ctrl+Shift+p");
        assert_eq!(press(false, false, true, Some('J'), "J"), "Shift+j");
        assert_eq!(press(false, false, true, Some(':'), "colon"), ":");
        assert_eq!(press(false, true, true, Some('$'), "dollar"), "Alt+$");
        assert_eq!(press(false, true, false, None, "Up"), "Alt+Up");
        assert_eq!(press(true, false, true, Some(' '), "space"), "Ctrl+Shift+Space");
        assert_eq!(press(true, false, false, Some('/'), "slash"), "Ctrl+/");
        assert_eq!(press(true, false, true, Some('>'), "greater"), "Ctrl+>");
    }

    /// With Shift held a sign arrives as the other one on its key, which is not the same one on
    /// every keyboard.
    #[test]
    fn every_binding_can_be_pressed() {
        let sign = |press: &&str| press.contains("Shift+") && press.chars().last().is_some_and(|c| !c.is_alphanumeric());
        for one in ACTIONS {
            for habit in [Habit::VsCode, Habit::Vim, Habit::Emacs] {
                let ways: Vec<_> = one.ways(habit).collect();
                assert!(ways.is_empty() || ways.iter().any(|way| !way.iter().any(sign)), "{}", one.name);
            }
        }
    }

    #[test]
    fn keys_are_shown_the_way_each_habit_writes_them() {
        let of = |act: Act| ACTIONS.iter().find(|a| a.act == act).unwrap();
        assert_eq!(of(Act::Actions).shown(Habit::VsCode), "Ctrl+Shift+P");
        assert_eq!(of(Act::Cut).shown(Habit::Vim), "dd");
        assert_eq!(of(Act::MoveDown).shown(Habit::Vim), "J");
        assert_eq!(of(Act::PreviousDocument).shown(Habit::Vim), "gT");
        assert_eq!(of(Act::NewDocument).shown(Habit::Vim), "<C-n>");
        assert_eq!(of(Act::NewDocument).shown(Habit::Emacs), "C-x C-n");
        assert_eq!(of(Act::Actions).shown(Habit::Emacs), "M-x");
        assert_eq!(of(Act::MoveUp).shown(Habit::Emacs), "M-<up>");
        assert_eq!(of(Act::Write).shown(Habit::Emacs), "M-RET");
        assert_eq!(of(Act::Folder).shown(Habit::Vim), "");
    }

    #[test]
    fn the_bar_finds_actions_by_any_words_of_their_names() {
        let names = |typed: &str| matching(typed, true).iter().map(|a| a.act).collect::<Vec<_>>();
        assert_eq!(names("move"), [Act::MoveUp, Act::MoveDown]);
        assert_eq!(names("paragraph cut"), [Act::Cut]);
        assert_eq!(names("KEYS vim"), [Act::KeysVim]);
        assert_eq!(names("zzz"), []);
        assert_eq!(matching("", true).len(), ACTIONS.len() - 1, "everything but the bar itself");
        assert_eq!((Habit::named("vim\n"), Habit::named("emacs"), Habit::named("?")), (Habit::Vim, Habit::Emacs, Habit::VsCode));
    }
}
