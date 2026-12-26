//! Finding in the open document. The line for it stands over the bar while it is used.

use crate::keys::Habit;
use crate::{system, Ui};
use adw::prelude::*;
use erle_core::find::{pattern, Looking};
use gtk::{gdk, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct Seek {
    pub bar: gtk::Box,
    field: gtk::Entry,
    count: gtk::Label,
    /// Where the caret was when the looking began.
    from: Cell<usize>,
    /// What was last looked for.
    last: RefCell<String>,
}

impl Seek {
    pub fn new() -> Seek {
        let field = gtk::Entry::builder().placeholder_text("Find").has_frame(false).width_chars(28).build();
        let count = gtk::Label::new(None);
        count.add_css_class("keys");
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, system::CLOSE);
        bar.add_css_class("floatbar");
        bar.add_css_class("seek");
        bar.set_halign(gtk::Align::Center);
        bar.set_visible(false);
        bar.append(&field);
        bar.append(&count);
        Seek { bar, field, count, from: Cell::new(0), last: RefCell::default() }
    }
}

/// In Vim what is typed after the slash is always an expression. Elsewhere it is between slashes.
fn looking(typed: &str, habit: Habit) -> Option<Looking> {
    let vim = (habit == Habit::Vim && pattern(typed).is_none() && !typed.is_empty()).then(|| Looking::pattern(typed)).flatten();
    vim.or_else(|| Looking::of(typed))
}

/// Which of these to go to from `caret`, and all of it begins again at the other end. `by` is 0
/// for the one at the caret or after it.
fn which(all: &[(usize, usize)], caret: usize, by: i32) -> Option<usize> {
    let next = match by {
        0 => all.iter().position(|p| p.0 >= caret),
        1.. => all.iter().position(|p| p.0 > caret),
        _ => return all.iter().rposition(|p| p.0 < caret).or(all.len().checked_sub(1)),
    };
    next.or((!all.is_empty()).then_some(0))
}

/// Places in bytes as places in characters, which the page counts in.
fn in_characters(text: &str, places: Vec<std::ops::Range<usize>>) -> Vec<(usize, usize)> {
    let (mut byte, mut character) = (0, 0);
    let mut to = |place: usize| {
        character += text[byte..place].chars().count();
        byte = place;
        character
    };
    places.into_iter().map(|p| (to(p.start), to(p.end))).collect()
}

impl Ui {
    /// Open the line, or, if it is open, go to the next.
    pub fn seek(self: &Rc<Self>) {
        if self.open.borrow().is_none() {
            return;
        }
        if !self.seek.bar.is_visible() {
            self.seek.from.set(self.sheet.cursor());
            self.seek.field.set_text("");
            self.seek.count.set_label("");
            self.seek.bar.set_visible(true);
        }
        self.seek.field.grab_focus();
        self.seek.field.select_region(0, -1);
    }

    /// Go to what is looked for: 0 the first from the caret, 1 the next, -1 the one before.
    pub fn seek_by(self: &Rc<Self>, by: i32) {
        let shown = self.seek.bar.is_visible();
        let mut typed = self.seek.field.text().to_string();
        if !shown || (typed.is_empty() && by != 0) {
            typed = self.seek.last.borrow().clone();
            if typed.is_empty() {
                return self.seek();
            }
            if shown {
                // Asked for again, before anything else was: the same once more, as in Emacs.
                return self.seek.field.set_text(&typed);
            }
        }
        let all = looking(&typed, self.habit.get()).map(|l| { let text = self.sheet.text(); in_characters(&text, l.places(&text)) }).unwrap_or_default();
        let at = which(&all, if by == 0 { self.seek.from.get() } else { self.sheet.cursor() }, by);
        self.seek.count.set_label(&match at {
            Some(at) => format!("{} of {}", at + 1, all.len()),
            None if typed.is_empty() => String::new(),
            None => "None".into(),
        });
        let here = at.map(|at| all[at]);
        self.sheet.sought(if shown { &all } else { &[] }, here.filter(|_| shown));
        if let Some((start, _)) = here {
            self.sheet.go(start);
        }
        if !typed.is_empty() {
            self.seek.last.replace(typed);
        }
    }

    /// A document was opened for the words in it: go to them, and the next key goes on.
    pub fn seek_from_here(self: &Rc<Self>, typed: &str) {
        let text = self.sheet.text();
        let first = Looking::of(typed).map(|l| l.marks(&text)).and_then(|m| m.into_iter().next());
        if let Some(first) = first {
            self.seek.last.replace(typed.into());
            self.sheet.go(text[..first.start].chars().count());
        }
    }

    /// Close the line. The caret stays at what was found, or goes `back` to where it was.
    pub fn sought(&self, back: bool) {
        if !self.seek.bar.is_visible() {
            return;
        }
        self.seek.bar.set_visible(false);
        self.sheet.sought(&[], None);
        if back {
            self.sheet.go(self.seek.from.get());
        }
        self.sheet.view.grab_focus();
    }

    pub fn listen_seek(self: &Rc<Self>) {
        let on = self.clone();
        self.seek.field.connect_changed(move |_| {
            if on.seek.bar.is_visible() {
                on.seek_by(0);
            }
        });
        let arrows = gtk::EventControllerKey::new();
        arrows.set_propagation_phase(gtk::PropagationPhase::Capture);
        let on = self.clone();
        arrows.connect_key_pressed(move |_, key, _, held| {
            let ctrl = held.contains(gdk::ModifierType::CONTROL_MASK);
            let shift = held.contains(gdk::ModifierType::SHIFT_MASK);
            match key {
                gdk::Key::Return | gdk::Key::KP_Enter if on.habit.get() != Habit::VsCode => on.sought(false),
                gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::F3 => on.seek_by(if shift { -1 } else { 1 }),
                gdk::Key::Down => on.seek_by(1),
                gdk::Key::Up => on.seek_by(-1),
                gdk::Key::s | gdk::Key::n if ctrl => on.seek_by(1),
                gdk::Key::r | gdk::Key::p if ctrl => on.seek_by(-1),
                gdk::Key::g if ctrl => on.sought(true),
                gdk::Key::Escape => on.sought(on.habit.get() == Habit::Vim),
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        self.seek.field.add_controller(arrows);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_round_at_both_ends() {
        let all = [(2, 4), (8, 9), (20, 21)];
        assert_eq!([which(&all, 8, 0), which(&all, 8, 1), which(&all, 8, -1)], [Some(1), Some(2), Some(0)]);
        assert_eq!([which(&all, 21, 0), which(&all, 20, 1), which(&all, 2, -1)], [Some(0), Some(0), Some(2)]);
        assert_eq!([which(&[], 0, 0), which(&[], 0, 1), which(&[], 0, -1)], [None; 3]);
    }

    #[test]
    fn places_are_counted_in_characters_and_vim_types_expressions() {
        let of = |typed: &str, habit| looking(typed, habit).map(|l| in_characters("Ærlig øl. Øl!", l.places("Ærlig øl. Øl!"))).unwrap_or_default();
        assert_eq!(of("øl", Habit::VsCode), [(6, 8), (10, 12)]);
        assert_eq!(of("øl.", Habit::VsCode), [(6, 9)]);
        assert_eq!(of("øl.", Habit::Vim), [(6, 9), (10, 13)]);
        assert_eq!(of("/øl./", Habit::Emacs), [(6, 9), (10, 13)]);
        assert!(of("(", Habit::Vim).is_empty() && of("", Habit::Vim).is_empty());
    }
}
