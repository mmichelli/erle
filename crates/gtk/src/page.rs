//! The page a document is written on: one field that holds the note's Markdown, every character
//! of it, and shows it as it reads. The signs show on the line the cursor is on.
use crate::marks::{self, Line, Look, Row, Stroke};
use crate::system::{self, Type};
use erle_core::check::Kind as Slip;
use erle_core::merge;
use gtk::prelude::*;
use gtk::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gdk, glib, graphene, pango};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// From the edge of the field to the words.
const EDGE: i32 = system::SIDE + system::MARGIN;

type Paint = Box<dyn Fn(&gtk::Snapshot)>;

mod imp {
    use gtk::glib;
    use gtk::subclass::prelude::*;
    use std::cell::RefCell;

    /// A text field that also paints what stands behind the words: bullets, rules, code's ground.
    #[derive(Default)]
    pub struct Sheet {
        pub paint: RefCell<Option<super::Paint>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Sheet {
        const NAME: &'static str = "ErleSheet";
        type Type = super::Sheet;
        type ParentType = gtk::TextView;
    }

    impl ObjectImpl for Sheet {}
    impl WidgetImpl for Sheet {}
    impl TextViewImpl for Sheet {
        fn snapshot_layer(&self, layer: gtk::TextViewLayer, snapshot: gtk::Snapshot) {
            if layer == gtk::TextViewLayer::BelowText {
                if let Some(paint) = &*self.paint.borrow() {
                    paint(&snapshot);
                }
            }
        }
    }
}

glib::wrapper! {
    pub struct Sheet(ObjectSubclass<imp::Sheet>)
        @extends gtk::TextView, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Scrollable;
}

struct Tags {
    /// How a whole line is set.
    heads: [gtk::TextTag; 3],
    code: gtk::TextTag,
    gap: gtk::TextTag,
    under: gtk::TextTag,
    /// The first line has no space above it.
    first: gtk::TextTag,
    bold: gtk::TextTag,
    italic: gtk::TextTag,
    struck: gtk::TextTag,
    inline_code: gtk::TextTag,
    link: gtk::TextTag,
    sign: gtk::TextTag,
    hidden: gtk::TextTag,
    bullet: gtk::TextTag,
    /// What was found, the one that is offered on now, and what the editor's words are.
    found: [gtk::TextTag; 4],
    /// What was done, where the sentence could say who did it. That is no mistake.
    passive: gtk::TextTag,
    offered: gtk::TextTag,
    edited: gtk::TextTag,
    /// What is looked for, and the one the caret is at.
    sought: gtk::TextTag,
    here: gtk::TextTag,
}

impl Tags {
    /// The tags that say how a line reads. The rest are put on and taken off on their own.
    fn dress(&self) -> Vec<&gtk::TextTag> {
        let [a, b, c] = &self.heads;
        vec![a, b, c, &self.code, &self.gap, &self.under, &self.first, &self.bold, &self.italic, &self.struck, &self.inline_code, &self.link, &self.sign, &self.hidden, &self.bullet]
    }
}

type Told = RefCell<Option<Box<dyn Fn()>>>;
type Pressed = Box<dyn Fn(usize)>;
type Follow = Box<dyn Fn(String)>;

pub struct Page {
    pub view: Sheet,
    pub scroll: gtk::ScrolledWindow,
    buffer: gtk::TextBuffer,
    rows: RefCell<Vec<Row>>,
    tags: Tags,
    /// A line whose wrapped lines stand under its words and not under its sign, by the sign.
    hangs: RefCell<HashMap<(String, Line), gtk::TextTag>>,
    /// The line whose signs are shown.
    lit: Cell<Option<usize>>,
    /// How the words are marked that are on offer.
    mark: Cell<Mark>,
    /// How much of the bottom is covered by what floats there.
    covered: Cell<i32>,
    /// Where a paragraph on offer would go to.
    goes: Cell<Option<usize>>,
    /// Whether the writer has been in the document since it was opened. Until then it is read.
    touched: Cell<bool>,
    /// The text is being changed by the window, not by the writer.
    quiet: Cell<bool>,
    /// It is one of many changes. The page is drawn after the last.
    many: Cell<bool>,
    /// Where the cursor stood after the last change. Coming there is part of the change.
    changed_to: Cell<Option<usize>>,
    /// Signs are being put together into a letter: Enter is for that.
    composing: Cell<bool>,
    colours: Cell<&'static system::Colours>,
    typed: Told,
    moved: Told,
    follow: RefCell<Option<Follow>>,
    pressed_at: RefCell<Option<Pressed>>,
}

fn font(t: &Type) -> pango::FontDescription {
    let mut font = pango::FontDescription::new();
    font.set_family(&(if t.display { system::DISPLAY } else { system::BODY }).replace('"', ""));
    font.set_absolute_size(f64::from(t.size * pango::SCALE));
    font.set_weight(match t.weight {
        system::HEADS => pango::Weight::Bold,
        system::PRESSES => pango::Weight::Semibold,
        _ => pango::Weight::Normal,
    });
    font
}

fn mono() -> pango::FontDescription {
    let mut font = pango::FontDescription::new();
    font.set_family("monospace");
    font.set_absolute_size(f64::from(system::ASIDE.size * pango::SCALE));
    font
}

/// The mark under the words that the window is about now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    /// What the checker found.
    Slip(Slip),
    /// What the editor suggests, which is no slip.
    #[default]
    Editor,
    /// What was done, and somebody did it.
    Passive,
    /// A word that is right, and others are asked for.
    Word,
}

/// Which of the colours a slip has. A name spelled another way than yours is spelling. What may be
/// right has none: it is grey.
fn hue(kind: Slip) -> usize {
    match kind {
        Slip::Spelling | Slip::Yours => 0,
        Slip::Grammar => 1,
        Slip::Marks => 2,
        Slip::Doubt => 3,
    }
}

/// How far up from the foot of its line a word's mark is drawn, as a part of the line's height.
const LOW: f32 = 0.04;

/// A thin wave from `from` to `to`, about the height `y`.
fn wave(snapshot: &gtk::Snapshot, from: f32, to: f32, y: f32, colour: &gdk::RGBA, thick: f32) {
    let (half, rise) = (3.0_f32, 2.5_f32);
    let path = gtk::gsk::PathBuilder::new();
    path.move_to(from, y);
    let (mut x, mut up) = (from, true);
    while x < to {
        path.quad_to(x + half / 2.0, if up { y - rise } else { y + rise }, x + half, y);
        x += half;
        up = !up;
    }
    snapshot.push_clip(&graphene::Rect::new(from, y - rise, to - from, 2.0 * rise));
    snapshot.append_stroke(&path.to_path(), &gtk::gsk::Stroke::new(thick), colour);
    snapshot.pop();
}

/// Dashes under a word that can be right, or dots, or one line, each drawn on whole pixels: `long`
/// of it, and then `apart` of nothing. Only what is wrong has a wave.
fn dashes(snapshot: &gtk::Snapshot, from: f32, to: f32, y: f32, colour: &gdk::RGBA, (long, apart, thick): (f32, f32, f32)) {
    let mut x = from.round();
    while x < to {
        snapshot.append_color(colour, &graphene::Rect::new(x, (y - thick / 2.0).round(), long.min(to - x), thick));
        x += long + apart;
    }
}

fn rgba(colour: &str) -> gdk::RGBA {
    gdk::RGBA::parse(colour).expect("a colour of the system's")
}

impl Page {
    pub fn new(dark: bool) -> Rc<Page> {
        let view: Sheet = glib::Object::new();
        view.add_css_class("writing");
        view.set_wrap_mode(gtk::WrapMode::WordChar);
        view.set_left_margin(EDGE);
        view.set_right_margin(EDGE);
        view.set_top_margin(system::PART);
        view.set_bottom_margin(system::COVERED);
        view.set_accepts_tab(false);
        let buffer = view.buffer();
        buffer.set_enable_undo(true);
        let tag = || {
            let tag = gtk::TextTag::new(None);
            buffer.tag_table().add(&tag);
            tag
        };
        let tags = Tags {
            heads: [tag(), tag(), tag()], code: tag(), gap: tag(), under: tag(), first: tag(), bold: tag(), italic: tag(), struck: tag(),
            inline_code: tag(), link: tag(), sign: tag(), hidden: tag(), bullet: tag(), found: [tag(), tag(), tag(), tag()], passive: tag(), offered: tag(), edited: tag(), sought: tag(), here: tag(),
        };
        tags.bold.set_weight(system::HEADS);
        tags.italic.set_style(pango::Style::Italic);
        tags.struck.set_strikethrough(true);
        tags.inline_code.set_family(Some("monospace"));
        tags.inline_code.set_scale(0.9);
        tags.hidden.set_invisible(true);
        // All but clear: wholly clear is taken as no colour at all, and the sign shows.
        tags.bullet.set_foreground_rgba(Some(&gdk::RGBA::new(0.0, 0.0, 0.0, 0.004)));
        tags.link.set_underline(pango::Underline::Single);

        // As wide as the column and its margins, in the middle.
        let clamp = adw::ClampScrollable::builder().maximum_size(system::COLUMN + 2 * EDGE).tightening_threshold(system::COLUMN + 2 * EDGE).child(&view).build();
        let scroll = gtk::ScrolledWindow::builder().child(&clamp).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build();
        scroll.add_css_class("sheet");

        let page = Rc::new(Page {
            view, scroll, buffer, rows: RefCell::new(marks::rows("")), tags, hangs: RefCell::default(), lit: Cell::new(None), mark: Cell::default(), covered: Cell::new(system::COVERED), goes: Cell::new(None), touched: Cell::new(false),
            quiet: Cell::new(false), many: Cell::new(false), changed_to: Cell::new(None), composing: Cell::new(false), colours: Cell::new(system::colours(dark)), typed: RefCell::default(), moved: RefCell::default(), follow: RefCell::default(), pressed_at: RefCell::default(),
        });
        page.measure();
        page.dark(dark);
        page.listen();
        page
    }

    pub fn on_typed(&self, told: impl Fn() + 'static) {
        self.typed.replace(Some(Box::new(told)));
    }

    pub fn on_moved(&self, told: impl Fn() + 'static) {
        self.moved.replace(Some(Box::new(told)));
    }

    pub fn on_link(&self, told: impl Fn(String) + 'static) {
        self.follow.replace(Some(Box::new(told)));
    }

    /// The writer pressed a word with the mouse or a finger: the place of the character.
    pub fn on_pressed(&self, told: impl Fn(usize) + 'static) {
        self.pressed_at.replace(Some(Box::new(told)));
    }

    fn size(&self, font: &pango::FontDescription, text: &str) -> (i32, i32) {
        let layout = self.view.create_pango_layout(Some(text));
        layout.set_font_description(Some(font));
        layout.pixel_size()
    }

    /// Put every line on the grid: what the face leaves of the line goes above and below it.
    fn measure(&self) {
        let spare = |font: &pango::FontDescription, line: i32| {
            let left = (line - self.size(font, "Xg").1).max(0);
            (left / 2, left - left / 2, left)
        };
        let (above, below, inside) = spare(&font(&system::TEXT), system::TEXT.line);
        self.view.set_pixels_above_lines(above);
        self.view.set_pixels_below_lines(below);
        self.view.set_pixels_inside_wrap(inside);
        let set = |tag: &gtk::TextTag, font: &pango::FontDescription, line: i32, before: i32| {
            let (above, below, inside) = spare(font, line);
            tag.set_font_desc(Some(font));
            tag.set_pixels_above_lines(above + before);
            tag.set_pixels_below_lines(below);
            tag.set_pixels_inside_wrap(inside);
        };
        // The blank line before a heading is already some of the space it wants.
        for ((tag, t), before) in self.tags.heads.iter().zip([&system::FIRST, &system::SECOND, &system::THIRD]).zip([system::PART, system::GROUP, system::APART]) {
            set(tag, &font(t), t.line, before - system::INSIDE);
        }
        self.tags.first.set_pixels_above_lines(0);
        set(&self.tags.code, &mono(), system::ASIDE.line, 0);
        for (tag, tall) in [(&self.tags.gap, system::INSIDE), (&self.tags.under, system::JOINED)] {
            let mut small = font(&system::TEXT);
            small.set_absolute_size(f64::from(pango::SCALE));
            set(tag, &small, tall, 0);
        }
        self.hangs.borrow_mut().drain().for_each(|(_, tag)| self.buffer.tag_table().remove(&tag));
    }

    pub fn dark(&self, dark: bool) {
        let c = system::colours(dark);
        self.colours.set(c);
        self.tags.link.set_underline_rgba(Some(&rgba(c.soft)));
        self.tags.sign.set_foreground_rgba(Some(&rgba(c.soft)));
        self.tags.sought.set_background_rgba(Some(&rgba(c.line)));
        self.tags.here.set_background_rgba(Some(&rgba(c.live)));
        self.tags.here.set_foreground_rgba(Some(&rgba("#FFFFFF")));
        self.view.queue_draw();
    }

    fn listen(self: &Rc<Self>) {
        let on = Rc::downgrade(self);
        self.view.imp().paint.replace(Some(Box::new(move |snapshot| {
            if let Some(on) = on.upgrade() {
                on.paint(snapshot);
            }
        })));
        // The face is only known for certain on the screen it is shown on.
        let on = Rc::downgrade(self);
        self.view.connect_realize(move |_| {
            if let Some(on) = on.upgrade() {
                on.measure();
                on.dress_all();
            }
        });
        let on = Rc::downgrade(self);
        self.buffer.connect_changed(move |_| {
            let Some(on) = on.upgrade().filter(|on| !on.many.get()) else { return };
            if !on.quiet.get() {
                on.touched.set(true);
            }
            on.changed_to.set((!on.quiet.get()).then(|| on.cursor()));
            on.draw();
            if !on.quiet.get() {
                on.uncover();
                if let Some(told) = &*on.typed.borrow() {
                    told();
                }
            }
        });
        let on = Rc::downgrade(self);
        self.buffer.connect_cursor_position_notify(move |_| {
            let Some(on) = on.upgrade() else { return };
            // In the middle of a change the lines are not known yet: `changed` comes after it.
            if on.quiet.get() || on.rows.borrow().last().is_none_or(|r| r.end() as i32 != on.buffer.char_count()) {
                return;
            }
            on.light();
            on.level();
            if on.changed_to.take() == Some(on.cursor()) {
                return;
            }
            if let Some(told) = &*on.moved.borrow() {
                told();
            };
        });
        let on = Rc::downgrade(self);
        self.view.connect_has_focus_notify(move |_| {
            if let Some(on) = on.upgrade() {
                on.light();
            }
        });
        let on = Rc::downgrade(self);
        self.view.connect_preedit_changed(move |_, letters| {
            if let Some(on) = on.upgrade() {
                on.composing.set(!letters.is_empty());
            }
        });

        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let on = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, held| match on.upgrade() {
            Some(on) if on.pressed(key, held) => glib::Propagation::Stop,
            _ => glib::Propagation::Proceed,
        });
        self.view.add_controller(keys);

        // After the cursor has moved: not into the space between two paragraphs, but past it.
        let on = Rc::downgrade(self);
        self.view.connect_closure("move-cursor", true, glib::closure_local!(move |_: Sheet, step: gtk::MovementStep, count: i32, extend: bool| {
            if let Some(on) = on.upgrade() {
                on.touched.set(true);
                on.pass(step, count, extend);
                on.light();
                on.uncover();
            }
        }));
        let click = gtk::GestureClick::new();
        click.set_propagation_phase(gtk::PropagationPhase::Capture);
        let on = Rc::downgrade(self);
        click.connect_released(move |click, _, x, y| {
            let Some(on) = on.upgrade() else { return };
            on.clicked(click.current_event_state(), x, y);
        });
        self.view.add_controller(click);

        // What is copied is the Markdown, signs and all, whether they are shown or not.
        let on = Rc::downgrade(self);
        self.view.connect_copy_clipboard(move |view| {
            view.stop_signal_emission_by_name("copy-clipboard");
            if let Some(on) = on.upgrade() {
                on.copy();
            }
        });
        let on = Rc::downgrade(self);
        self.view.connect_cut_clipboard(move |view| {
            view.stop_signal_emission_by_name("cut-clipboard");
            if let Some(on) = on.upgrade() {
                on.copy();
                on.buffer.delete_selection(true, view.is_editable());
            }
        });
    }

    fn copy(&self) {
        if let Some((start, end)) = self.buffer.selection_bounds() {
            self.view.clipboard().set_text(&self.buffer.text(&start, &end, true));
        }
    }

    fn pressed(&self, key: gdk::Key, held: gdk::ModifierType) -> bool {
        if !self.view.is_editable() || self.composing.get() || held.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK) {
            return false;
        }
        let shift = held.contains(gdk::ModifierType::SHIFT_MASK);
        let stroke = match key {
            gdk::Key::Return | gdk::Key::KP_Enter => {
                self.buffer.begin_user_action();
                self.buffer.delete_selection(true, true);
                let at = self.cursor();
                let stroke = if shift { Stroke { start: at, end: at, text: "\n".into(), back: 0 } } else { marks::enter(&self.rows.borrow(), at) };
                self.strike(&stroke);
                self.buffer.end_user_action();
                return true;
            }
            _ if self.buffer.has_selection() => None,
            gdk::Key::BackSpace => marks::backspace(&self.rows.borrow(), self.cursor()),
            gdk::Key::Delete | gdk::Key::KP_Delete => marks::delete(&self.rows.borrow(), self.cursor()),
            _ => None,
        };
        let Some(stroke) = stroke else { return false };
        self.strike(&stroke);
        true
    }

    fn strike(&self, stroke: &Stroke) {
        self.swap(stroke.start, stroke.end, &stroke.text);
        self.go(stroke.start + stroke.text.chars().count() - stroke.back);
    }

    /// Other words from `start` to `end`, as one change that undo takes back.
    pub fn swap(&self, start: usize, end: usize, text: &str) {
        self.buffer.begin_user_action();
        if start < end {
            self.buffer.delete(&mut self.iter(start), &mut self.iter(end));
        }
        if !text.is_empty() {
            self.buffer.insert(&mut self.iter(start), text);
        }
        self.buffer.end_user_action();
    }

    /// Other words in many places, the last place first. It is one change, and the page is drawn
    /// and looked at once.
    pub fn swap_all(&self, all: &[(usize, usize, String)]) {
        self.quiet.set(true);
        self.many.set(true);
        self.buffer.begin_user_action();
        for (start, end, text) in all {
            self.swap(*start, *end, text);
        }
        self.buffer.end_user_action();
        self.many.set(false);
        self.quiet.set(false);
        self.touched.set(true);
        self.draw();
        if let Some(told) = &*self.typed.borrow() {
            told();
        }
    }

    fn iter(&self, place: usize) -> gtk::TextIter {
        self.buffer.iter_at_offset(i32::try_from(place).unwrap_or(-1))
    }

    /// Every character of the writing, shown or not.
    pub fn text(&self) -> String {
        self.buffer.text(&self.buffer.start_iter(), &self.buffer.end_iter(), true).to_string()
    }

    pub fn cursor(&self) -> usize {
        usize::try_from(self.buffer.cursor_position()).unwrap_or(0)
    }

    /// Whether signs are being put together into a letter, which moving the cursor would break.
    pub fn composing(&self) -> bool {
        self.composing.get()
    }

    /// Whether the cursor is where nobody put it: at the top of a document just opened.
    pub fn unplaced(&self) -> bool {
        !self.touched.get() && self.cursor() == 0
    }

    /// Put the cursor at `place` and bring it into view.
    pub fn go(&self, place: usize) {
        self.buffer.place_cursor(&self.iter(place));
        self.light();
        self.uncover();
    }

    /// The headings, in order: where each starts, its level and its words.
    pub fn headings(&self) -> Vec<(usize, u8, String)> {
        self.rows.borrow().iter().filter_map(|r| match r.line {
            Line::Heading(level) => Some((r.end(), level, r.words())),
            _ => None,
        }).collect()
    }

    /// Another document: nothing of the last one can be undone into it.
    pub fn open(&self, text: &str) {
        self.quiet.set(true);
        self.touched.set(false);
        self.buffer.begin_irreversible_action();
        self.buffer.set_text(text);
        self.buffer.end_irreversible_action();
        self.buffer.place_cursor(&self.buffer.start_iter());
        self.quiet.set(false);
        self.light();
        self.scroll.vadjustment().set_value(0.0);
    }

    /// Make the page read `text`, touching only what differs, so the cursor stays in its word.
    /// Gives back where the last difference ends.
    pub fn put(&self, text: &str) -> Option<usize> {
        let edits = merge::edits(&self.text(), text);
        let long = |text: &str| text.chars().count();
        let moved = |place: usize| {
            let mut by: isize = 0;
            for edit in &edits {
                if place > edit.end || (place == edit.end && edit.start < edit.end) {
                    by += long(&edit.text) as isize - (edit.end - edit.start) as isize;
                } else if place > edit.start {
                    return (edit.start + (place - edit.start).min(long(&edit.text))).saturating_add_signed(by);
                } else {
                    break;
                }
            }
            place.saturating_add_signed(by)
        };
        let last = edits.last()?;
        let shift: isize = edits.iter().rev().skip(1).map(|e| long(&e.text) as isize - (e.end - e.start) as isize).sum();
        let ends = (last.start + long(&last.text)).saturating_add_signed(shift);
        let cursor = moved(self.cursor());
        let bound = moved(usize::try_from(self.buffer.iter_at_mark(&self.buffer.selection_bound()).offset()).unwrap_or(0));
        self.quiet.set(true);
        self.buffer.begin_user_action();
        for edit in edits.iter().rev() {
            self.swap(edit.start, edit.end, &edit.text);
        }
        self.buffer.end_user_action();
        self.buffer.select_range(&self.iter(cursor), &self.iter(bound));
        self.quiet.set(false);
        self.settle();
        self.light();
        Some(ends)
    }

    pub fn undo(&self) {
        self.buffer.undo();
        self.settle();
        self.uncover();
    }

    pub fn redo(&self) {
        self.buffer.redo();
        self.settle();
        self.uncover();
    }

    /// Start a paragraph of its own after the one the cursor is in.
    pub fn after(&self) {
        let (end, empty) = {
            let rows = self.rows.borrow();
            let at = marks::row_at(&rows, self.cursor());
            let last = rows[at..].iter().take_while(|r| !r.line.passed() && r.line != Line::Empty).last().unwrap_or(&rows[at]);
            (last.end(), last.line == Line::Empty)
        };
        if empty {
            self.go(end);
        } else {
            self.swap(end, end, "\n\n");
            self.go(end + 2);
        }
        self.view.grab_focus();
    }

    /// Draw the lines that are not as they were.
    fn draw(&self) {
        let new = marks::rows(&self.text());
        let old = self.rows.replace(new);
        let rows = self.rows.borrow();
        let same = |a: usize, b: usize| rows[a].same(&old[b]) && (a == 0) == (b == 0);
        let head = (0..rows.len().min(old.len())).take_while(|n| same(*n, *n)).count();
        let tail = (1..=rows.len().min(old.len()) - head).take_while(|n| same(rows.len() - n, old.len() - n)).count();
        // Where the line that showed its signs is now, if it still stands as it was.
        let was = self.lit.get().filter(|at| *at < old.len()).and_then(|at| {
            if at < head { Some(at) } else { (at >= old.len() - tail).then(|| at + rows.len() - old.len()) }
        });
        self.lit.set(was);
        let lit = self.to_light(&rows);
        for at in head..rows.len() - tail {
            self.dress(&rows, at, lit == Some(at));
            if lit == Some(at) {
                self.lit.set(lit);
            }
        }
        drop(rows);
        self.light();
    }

    fn to_light(&self, rows: &[Row]) -> Option<usize> {
        (self.touched.get() && self.view.has_focus()).then(|| marks::row_at(rows, self.cursor()))
    }

    /// Show the signs on the line the cursor is on, and on no other.
    fn light(&self) {
        let rows = self.rows.borrow();
        let now = self.to_light(&rows);
        let was = self.lit.replace(now);
        if was != now {
            for (at, lit) in [(was, false), (now, true)] {
                if let Some(at) = at.filter(|at| *at < rows.len()) {
                    self.dress(&rows, at, lit);
                }
            }
        }
    }

    fn dress_all(&self) {
        let rows = self.rows.borrow();
        for at in 0..rows.len() {
            self.dress(&rows, at, self.lit.get() == Some(at));
        }
    }

    /// Set one line as what it is.
    fn dress(&self, rows: &[Row], at: usize, lit: bool) {
        let row = &rows[at];
        let (start, end) = (self.iter(row.start), self.iter(row.end() + 1));
        for tag in self.tags.dress().into_iter().chain(self.hangs.borrow().values()) {
            self.buffer.remove_tag(tag, &start, &end);
        }
        let whole = |tag: &gtk::TextTag| self.buffer.apply_tag(tag, &start, &end);
        match row.line {
            Line::Heading(level) => whole(&self.tags.heads[usize::from(level) - 1]),
            Line::Code | Line::Fence | Line::Table => whole(&self.tags.code),
            Line::Gap => whole(&self.tags.gap),
            Line::Under => whole(&self.tags.under),
            _ => {}
        }
        if at == 0 && matches!(row.line, Line::Heading(_)) {
            whole(&self.tags.first);
        }
        if matches!(row.line, Line::Item | Line::Quote) || (lit && matches!(row.line, Line::Heading(_))) {
            whole(&self.hang(row, lit));
        }
        for (from, to, look) in &row.looks {
            let tag = match look {
                Look::Bold => &self.tags.bold,
                Look::Italic => &self.tags.italic,
                Look::Struck => &self.tags.struck,
                Look::Code => &self.tags.inline_code,
                Look::Link => &self.tags.link,
                Look::Sign if lit => &self.tags.sign,
                Look::Sign => &self.tags.hidden,
                Look::Bullet => &self.tags.bullet,
            };
            self.buffer.apply_tag(tag, &self.iter(row.start + from), &self.iter(row.start + to));
        }
    }

    /// The signs of a heading or a quote stand out in the margin when they show, so its words
    /// stay where they are. The words of an item hang clear of its bullet.
    fn hang(&self, row: &Row, lit: bool) -> gtk::TextTag {
        let shown = if lit || row.line == Line::Item { row.opening() } else { String::new() };
        self.hangs.borrow_mut().entry((shown.clone(), row.line)).or_insert_with(|| {
            let font = match row.line {
                Line::Heading(1) => font(&system::FIRST),
                Line::Heading(2) => font(&system::SECOND),
                Line::Heading(_) => font(&system::THIRD),
                _ => font(&system::TEXT),
            };
            let wide = self.size(&font, &shown).0;
            let left = match row.line {
                Line::Item => EDGE,
                Line::Quote => EDGE + system::GROUP - wide,
                _ => EDGE - wide,
            };
            let tag = gtk::TextTag::builder().left_margin(left).indent(-wide).build();
            self.buffer.tag_table().add(&tag);
            tag
        }).clone()
    }

    /// What stands behind the words, on the lines in view.
    fn paint(&self, snapshot: &gtk::Snapshot) {
        let c = self.colours.get();
        let rows = self.rows.borrow();
        let seen = self.view.visible_rect();
        let first = usize::try_from(self.view.line_at_y(seen.y()).0.offset()).unwrap_or(0);
        let fill = |colour: &str, x: i32, y: i32, wide: i32, tall: i32| {
            snapshot.append_color(&rgba(colour), &graphene::Rect::new(x as f32, y as f32, wide as f32, tall as f32));
        };
        let wide = self.view.width() - 2 * EDGE;
        for (at, row) in rows.iter().enumerate().skip(marks::row_at(&rows, first)) {
            let start = self.iter(row.start);
            let (y, tall) = self.view.line_yrange(&start);
            if y > seen.y() + seen.height() {
                break;
            }
            match row.line {
                line if line.code() => fill(c.ground, EDGE - system::INSIDE, y, wide + 2 * system::INSIDE, tall),
                Line::Rule if self.lit.get() != Some(at) => fill(c.line, EDGE, y + tall / 2, wide, 1),
                Line::Item => {
                    if let Some((from, _, _)) = row.looks.iter().find(|l| l.2 == Look::Bullet) {
                        let sign = self.view.iter_location(&self.iter(row.start + from));
                        // On whole pixels, level with the middle of the small letters.
                        let round = 6;
                        let dot = graphene::Rect::new((sign.x() + (sign.width() - round) / 2) as f32, (sign.y() + (sign.height() - round) / 2 + 1) as f32, round as f32, round as f32);
                        snapshot.push_rounded_clip(&gtk::gsk::RoundedRect::from_rect(dot, round as f32 / 2.0));
                        snapshot.append_color(&rgba(c.soft), &dot);
                        snapshot.pop();
                    }
                }
                _ => {}
            }
        }
        self.waves(snapshot, seen);
        if let Some(to) = self.goes.get() {
            // Between the paragraph it would stand before and the one above that.
            let at = self.view.iter_location(&self.iter(to));
            let y = if to >= rows.last().map_or(0, |r| r.start + r.sign) { at.y() + at.height() + system::JOINED } else { at.y() - system::JOINED };
            fill(c.ink, EDGE, y, wide, 1);
        }
    }

    /// Show where a paragraph on offer would go to.
    pub fn goes(&self, to: Option<usize>) {
        if self.goes.replace(to) != to {
            self.view.queue_draw();
        }
    }

    /// The words that are selected, without the space around them.
    pub fn selected(&self) -> Option<(usize, usize)> {
        let (from, to) = self.buffer.selection_bounds()?;
        let words = self.buffer.slice(&from, &to, true);
        let start = from.offset() as usize + words.chars().take_while(|c| c.is_whitespace()).count();
        let long = words.trim().chars().count();
        (long > 0).then_some((start, start + long))
    }

    /// Nothing is selected any more. The caret stays at the end of what was.
    pub fn unselect(&self) {
        if let Some((_, end)) = self.buffer.selection_bounds() {
            self.buffer.place_cursor(&end);
        }
    }

    /// One mark under a word that was found: a thin wave, whose colour says what kind of slip it
    /// is, and grey dashes where it can be right. Dots under what was done and nobody did. A
    /// thicker one under what the window is about now, in ink if it is no slip. No fill.
    fn waves(&self, snapshot: &gtk::Snapshot, seen: gdk::Rectangle) {
        let kinds = [Slip::Spelling, Slip::Grammar, Slip::Marks, Slip::Doubt];
        let found = self.tags.found.iter().zip(kinds).map(|(tag, kind)| (tag, Mark::Slip(kind), false));
        for (tag, mark, now) in found.chain([(&self.tags.passive, Mark::Passive, false), (&self.tags.offered, self.mark.get(), true)]) {
            let mut at = self.view.line_at_y(seen.y()).0;
            let mut last = self.view.line_at_y(seen.y() + seen.height()).0;
            last.forward_to_line_end();
            while at <= last {
                if !at.has_tag(tag) && !at.forward_to_tag_toggle(Some(tag)) {
                    break;
                }
                let mut end = at;
                end.forward_to_tag_toggle(Some(tag));
                if now || !at.has_tag(&self.tags.offered) {
                    self.under(snapshot, at, end, mark, now);
                }
                at = end;
            }
        }
    }

    /// Where a character is on the page. GTK counts the signs that are hidden before it on its line
    /// as if they took up room, so a word after a bold one would be marked too far along.
    fn location(&self, at: &gtk::TextIter) -> gdk::Rectangle {
        let here = self.view.iter_location(at);
        let seen = usize::try_from(at.visible_line_index()).unwrap_or(0);
        if at.visible_line_index() == at.line_index() || self.view.iter_at_location(here.x() + 1, here.y() + here.height() / 2).is_some_and(|there| there == *at) {
            return here;
        }
        let mut start = *at;
        start.set_line_offset(0);
        // The character that stands as far along as this one is seen.
        let along = self.buffer.slice(&start, at, true).char_indices().take_while(|(byte, _)| *byte < seen).count();
        start.set_line_offset(i32::try_from(along).unwrap_or(0));
        self.view.iter_location(&start)
    }

    /// The mark under some words. Broken over two lines, they have it on both.
    fn under(&self, snapshot: &gtk::Snapshot, mut from: gtk::TextIter, end: gtk::TextIter, mark: Mark, now: bool) {
        let c = self.colours.get();
        // The characters side by side are one mark, and each line has its own.
        let mut lines: Vec<gdk::Rectangle> = Vec::new();
        while from < end {
            let at = self.location(&from);
            match lines.last_mut() {
                Some(line) if line.y() == at.y() => line.set_width(at.x() + at.width() - line.x()),
                _ => lines.push(at),
            }
            from.forward_char();
        }
        for a in lines {
            let (left, right, y) = (a.x() as f32, (a.x() + a.width()) as f32, (a.y() + a.height()) as f32 - a.height() as f32 * LOW);
            let (soft, ink) = (rgba(c.soft), rgba(c.ink));
            match mark {
                Mark::Slip(Slip::Doubt) => dashes(snapshot, left, right, y, if now { &ink } else { &soft }, (6.0, 3.0, 2.0)),
                Mark::Passive => dashes(snapshot, left, right, y, if now { &ink } else { &soft }, (2.0, 2.0, 2.0)),
                Mark::Word => dashes(snapshot, left, right, y, &ink, (right - left, 0.0, 2.0)),
                Mark::Slip(kind) => wave(snapshot, left, right, y, &rgba(c.slips[hue(kind)]), if now { 2.0 } else { 1.25 }),
                Mark::Editor => wave(snapshot, left, right, y, &ink, 2.0),
            }
        }
    }

    /// The cursor came to rest in the space between two paragraphs: on, the way it was going.
    fn pass(&self, step: gtk::MovementStep, count: i32, extend: bool) {
        let to = {
            let rows = self.rows.borrow();
            let at = marks::row_at(&rows, self.cursor());
            if !rows[at].line.passed() {
                return;
            }
            if matches!(step, gtk::MovementStep::DisplayLines) {
                None
            } else if count > 0 {
                rows[at..].iter().find(|r| !r.line.passed()).map(|r| r.start)
            } else {
                rows[..at].iter().rev().find(|r| !r.line.passed()).map(Row::end)
            }
        };
        match to {
            // Up and down keep to the column they are in.
            None => self.view.emit_move_cursor(step, count.signum(), extend),
            Some(to) if extend => self.buffer.move_mark(&self.buffer.get_insert(), &self.iter(to)),
            Some(to) => self.buffer.place_cursor(&self.iter(to)),
        }
    }

    pub fn line(&self, by: i32) {
        self.view.emit_move_cursor(gtk::MovementStep::DisplayLines, by, false);
        self.view.grab_focus();
    }

    fn clicked(&self, held: gdk::ModifierType, x: f64, y: f64) {
        let on_link = held.contains(gdk::ModifierType::CONTROL_MASK).then(|| {
            marks::target(&self.rows.borrow(), self.at(x, y)?)
        }).flatten();
        if let (Some(to), Some(follow)) = (on_link, &*self.follow.borrow()) {
            return follow(to);
        }
        self.touched.set(true);
        self.settle();
        self.light();
        if let (Some(at), Some(told), false) = (self.at(x, y), &*self.pressed_at.borrow(), self.buffer.has_selection()) {
            told(at);
        }
    }

    /// The character at this point of the page, if there is one.
    fn at(&self, x: f64, y: f64) -> Option<usize> {
        let (x, y) = self.view.window_to_buffer_coords(gtk::TextWindowType::Widget, x as i32, y as i32);
        usize::try_from(self.view.iter_at_location(x, y)?.offset()).ok()
    }

    /// A cursor left in the space between two paragraphs goes to the end of the first.
    fn settle(&self) {
        let end = {
            let rows = self.rows.borrow();
            let at = marks::row_at(&rows, self.cursor());
            if self.buffer.has_selection() || !rows[at].line.passed() {
                return;
            }
            rows[..at].iter().rev().find(|r| !r.line.passed()).map(Row::end)
        };
        if let Some(end) = end {
            self.buffer.place_cursor(&self.iter(end));
        }
    }

    /// Bring `place` out from under the floating bar, and into view if it is out of it.
    pub fn show(&self, place: usize) {
        let mark = self.buffer.create_mark(None, &self.iter(place), true);
        let (view, scroll, buffer, covered) = (self.view.clone(), self.scroll.clone(), self.buffer.clone(), self.covered.get());
        // Once the lines have been laid out: where they are is not known before.
        glib::idle_add_local_full(glib::Priority::DEFAULT_IDLE, move || {
            let at = view.iter_location(&buffer.iter_at_mark(&mark));
            let down = scroll.vadjustment();
            let (top, bottom) = (f64::from(at.y() + view.top_margin()), f64::from(at.y() + at.height() + view.top_margin()));
            let low = down.value() + down.page_size() - f64::from(covered);
            if bottom > low {
                down.set_value(down.value() + bottom - low);
            } else if top < down.value() {
                down.set_value(top - f64::from(system::PART));
            }
            buffer.delete_mark(&mark);
            glib::ControlFlow::Break
        });
    }

    /// With each part on one line the page follows the cursor along a long one. It goes back to
    /// the left edge as soon as the cursor can be seen from there.
    fn level(&self) {
        if self.view.wrap_mode() != gtk::WrapMode::None {
            return;
        }
        let (view, buffer) = (self.view.clone(), self.buffer.clone());
        glib::idle_add_local_full(glib::Priority::DEFAULT_IDLE, move || {
            let at = view.iter_location(&buffer.iter_at_mark(&buffer.get_insert()));
            if at.x() + EDGE < view.width() {
                if let Some(along) = view.hadjustment() {
                    along.set_value(0.0);
                }
            }
            glib::ControlFlow::Break
        });
    }

    fn uncover(&self) {
        self.show(self.cursor());
    }

    /// So much of the bottom is covered now. The last line can still be brought out from under it.
    pub fn cover(&self, tall: i32) {
        if self.covered.replace(tall) != tall {
            self.view.set_bottom_margin(tall);
        }
    }

    pub fn in_view(&self, place: usize) -> bool {
        let at = self.view.iter_location(&self.iter(place));
        let seen = self.view.visible_rect();
        at.y() >= seen.y() && at.y() + at.height() <= seen.y() + seen.height() - self.covered.get()
    }

    /// The words that can be checked, part by part, and where each part starts.
    pub fn prose(&self) -> Vec<(usize, String)> {
        marks::prose(&self.rows.borrow())
    }

    /// Whether these characters are read as words: not signs, code or an address.
    pub fn read(&self, start: usize, end: usize) -> bool {
        marks::read_as_words(&self.rows.borrow(), start, end)
    }

    /// Whether this is where the words of an item start: they need no capital.
    pub fn opens_item(&self, place: usize) -> bool {
        let rows = self.rows.borrow();
        let row = &rows[marks::row_at(&rows, place)];
        row.line == Line::Item && place == row.start + row.sign
    }

    /// Underline what was found from `start` to `end`, and nothing else there.
    pub fn found(&self, start: usize, end: usize, all: &[(usize, usize, Slip)]) {
        for (n, tag) in self.tags.found.iter().enumerate() {
            let these: Vec<(usize, usize)> = all.iter().filter(|one| hue(one.2) == n).map(|one| (one.0, one.1)).collect();
            self.only(tag, start, end, &these);
        }
    }

    /// Dots under these words, and under nothing else.
    pub fn passives(&self, all: &[(usize, usize)]) {
        self.only(&self.tags.passive, 0, self.buffer.char_count() as usize, all);
    }

    /// The words the window is about now, and how they are marked.
    pub fn offered(&self, now: Option<(usize, usize)>, mark: Mark) {
        self.mark.set(mark);
        self.only(&self.tags.offered, 0, self.buffer.char_count() as usize, now.as_slice());
    }

    /// The parts that are the editor's words, taken by the writer.
    pub fn edited(&self, all: &[(usize, usize)]) {
        self.only(&self.tags.edited, 0, self.buffer.char_count() as usize, all);
        self.view.queue_draw();
    }

    /// Every place with what is looked for in it, and the one the caret is at.
    pub fn sought(&self, all: &[(usize, usize)], here: Option<(usize, usize)>) {
        let end = self.buffer.char_count() as usize;
        self.only(&self.tags.sought, 0, end, all);
        self.only(&self.tags.here, 0, end, here.as_slice());
    }

    fn only(&self, tag: &gtk::TextTag, start: usize, end: usize, all: &[(usize, usize)]) {
        self.buffer.remove_tag(tag, &self.iter(start), &self.iter(end));
        for (from, to) in all {
            self.buffer.apply_tag(tag, &self.iter(*from), &self.iter(*to));
        }
        // A tag that changes no letter asks for nothing to be drawn again. The marks are ours.
        self.view.queue_draw();
    }
}
