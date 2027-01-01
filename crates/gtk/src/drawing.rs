//! The small drawings that stand beside what a word means. They are SVG, but of a few signs only,
//! so they are drawn here with what GTK has: no library for pictures is needed, on Linux or on
//! Windows. One that says anything else is not drawn, and then its words stand alone.
use crate::system;
use gtk::cairo::{self, LineCap, LineJoin, Matrix};
use gtk::prelude::*;
use gtk::{gdk, gsk};

/// What a line or a ground is drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ink {
    None,
    /// The ink of the words around it.
    Words,
    /// The sheet it stands on: it covers what is behind.
    Sheet,
    Own(gdk::RGBA),
}

/// How things are drawn from here on, and what stands inside keeps to it.
#[derive(Clone, Debug)]
struct Pen {
    at: Matrix,
    fill: Ink,
    line: Ink,
    thick: f64,
    round: bool,
    dashes: Vec<f64>,
}

#[derive(Clone, Debug)]
pub struct Drawing {
    /// How wide and how high it is in its own measure.
    size: (f64, f64),
    strokes: Vec<(gsk::Path, Pen)>,
}

fn ink(said: &str) -> Option<Ink> {
    match said {
        "none" => Some(Ink::None),
        "currentColor" => Some(Ink::Words),
        behind if behind.starts_with("var(--behind") => Some(Ink::Sheet),
        own => gdk::RGBA::parse(own).ok().map(Ink::Own),
    }
}

fn numbers(said: &str) -> Option<Vec<f64>> {
    said.split([' ', ',']).filter(|n| !n.is_empty()).map(|n| n.parse().ok()).collect()
}

/// `translate(4 11) scale(1.62)`: the last is done first.
fn placed(said: &str, mut at: Matrix) -> Option<Matrix> {
    for one in said.split(')').map(str::trim).filter(|one| !one.is_empty()) {
        let (what, by) = one.split_once('(')?;
        match (what.trim(), numbers(by)?[..].as_ref()) {
            ("translate", [x, y]) => at.translate(*x, *y),
            ("translate", [x]) => at.translate(*x, 0.0),
            ("scale", [x, y]) => at.scale(*x, *y),
            ("scale", [by]) => at.scale(*by, *by),
            ("rotate", [by]) => at.rotate(by.to_radians()),
            ("rotate", [by, x, y]) => {
                at.translate(*x, *y);
                at.rotate(by.to_radians());
                at.translate(-x, -y);
            }
            _ => return None,
        }
    }
    Some(at)
}

/// Each `name="value"` of a sign.
fn said(mut rest: &str) -> Option<Vec<(&str, &str)>> {
    let mut all = Vec::new();
    while let Some((name, after)) = rest.split_once('=') {
        let (value, after) = after.strip_prefix('"')?.split_once('"')?;
        all.push((name.trim(), value));
        rest = after;
    }
    rest.trim().is_empty().then_some(all)
}

impl Drawing {
    pub fn of(svg: &str) -> Option<Drawing> {
        let mut size = None;
        let mut strokes = Vec::new();
        let mut pens = vec![Pen { at: Matrix::identity(), fill: Ink::Words, line: Ink::None, thick: 1.0, round: false, dashes: Vec::new() }];
        for sign in svg.split('<').skip(1) {
            let (sign, words) = sign.split_once('>')?;
            if !words.trim().is_empty() {
                return None;
            }
            if sign.starts_with('/') {
                pens.pop();
                continue;
            }
            let (sign, alone) = sign.strip_suffix('/').map_or((sign, false), |sign| (sign, true));
            let (name, rest) = sign.split_once(char::is_whitespace).unwrap_or((sign, ""));
            let said = said(rest)?;
            let mut pen = pens.last()?.clone();
            for (what, value) in &said {
                match *what {
                    "fill" => pen.fill = ink(value)?,
                    "stroke" => pen.line = ink(value)?,
                    "stroke-width" => pen.thick = value.parse().ok()?,
                    "stroke-linecap" => pen.round = *value == "round",
                    "stroke-dasharray" => pen.dashes = numbers(value)?,
                    "transform" => pen.at = placed(value, pen.at)?,
                    "xmlns" | "viewBox" | "stroke-linejoin" | "d" | "cx" | "cy" | "r" | "rx" | "ry" | "x" | "y" | "width" | "height" => {}
                    _ => return None,
                }
            }
            let value = |name: &str| said.iter().find(|(what, _)| *what == name).map(|(_, value)| *value);
            let number = |name: &str| value(name).map_or(Some(0.0), |n| n.parse::<f64>().ok());
            let path = match name {
                "svg" if size.is_none() => {
                    let [_, _, wide, high] = numbers(value("viewBox")?)?[..] else { return None };
                    size = Some((wide, high));
                    None
                }
                "g" => None,
                "path" => Some(value("d")?.to_string()),
                "circle" => Some(oval(number("cx")?, number("cy")?, number("r")?, number("r")?)),
                "ellipse" => Some(oval(number("cx")?, number("cy")?, number("rx")?, number("ry")?)),
                "rect" => Some(rect((number("x")?, number("y")?), (number("width")?, number("height")?), number("rx")?)),
                _ => return None,
            };
            if let Some(path) = path {
                strokes.push((gsk::Path::parse(&path).ok()?, pen.clone()));
            }
            if !alone {
                pens.push(pen);
            }
        }
        Some(Drawing { size: size?, strokes })
    }

    fn draw(&self, on: &cairo::Context, (wide, high): (f64, f64), words: gdk::RGBA, sheet: gdk::RGBA) -> Result<(), cairo::Error> {
        let by = (wide / self.size.0).min(high / self.size.1);
        on.scale(by, by);
        on.set_line_join(LineJoin::Round);
        for (path, pen) in &self.strokes {
            on.save()?;
            on.transform(pen.at);
            on.new_path();
            path.to_cairo(on);
            let with = |ink: Ink| {
                let colour = match ink {
                    Ink::None => return false,
                    Ink::Words => words,
                    Ink::Sheet => sheet,
                    Ink::Own(own) => own,
                };
                on.set_source_rgba(colour.red().into(), colour.green().into(), colour.blue().into(), colour.alpha().into());
                true
            };
            if with(pen.fill) {
                on.fill_preserve()?;
            }
            if with(pen.line) {
                on.set_line_width(pen.thick);
                on.set_line_cap(if pen.round { LineCap::Round } else { LineCap::Butt });
                on.set_dash(&pen.dashes, 0.0);
                on.stroke()?;
            }
            on.restore()?;
        }
        Ok(())
    }

    /// It, as a part of the window, in the ink of the words there.
    pub fn shown(self) -> gtk::DrawingArea {
        let area = gtk::DrawingArea::builder().content_width(system::DRAWING).content_height(system::DRAWING).halign(gtk::Align::Start).valign(gtk::Align::Start).can_target(false).build();
        area.set_draw_func(move |area, on, wide, high| {
            let sheet = system::colours(adw::StyleManager::default().is_dark()).sheet;
            let sheet = gdk::RGBA::parse(sheet).expect("a colour of the system's");
            // One that fails is not there. Nothing else hangs on it.
            let _ = self.draw(on, (wide.into(), high.into()), area.color(), sheet);
        });
        area
    }
}

fn oval(x: f64, y: f64, wide: f64, high: f64) -> String {
    format!("M{} {y} A{wide} {high} 0 1 1 {} {y} A{wide} {high} 0 1 1 {} {y} Z", x - wide, x + wide, x - wide)
}

fn rect((x, y): (f64, f64), (wide, high): (f64, f64), round: f64) -> String {
    let (right, low) = (x + wide, y + high);
    if round <= 0.0 {
        return format!("M{x} {y} H{right} V{low} H{x} Z");
    }
    let corner = |x: f64, y: f64| format!("A{round} {round} 0 0 1 {x} {y}");
    format!("M{} {y} H{} {} V{} {} H{} {} V{} {} Z", x + round, right - round, corner(right, y + round), low - round, corner(right - round, low), x + round, corner(x, low - round), y + round, corner(x + round, y))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much of it is ink, drawn 52 by 52.
    fn inked(svg: &str) -> usize {
        let mut page = cairo::ImageSurface::create(cairo::Format::ARgb32, 52, 52).unwrap();
        let on = cairo::Context::new(&page).unwrap();
        Drawing::of(svg).unwrap().draw(&on, (52.0, 52.0), gdk::RGBA::BLACK, gdk::RGBA::WHITE).unwrap();
        drop(on);
        let data = page.data().unwrap();
        data.chunks(4).filter(|dot| dot[3] > 128).count()
    }

    #[test]
    fn every_drawing_that_erle_has_can_be_drawn() {
        let mut all = 0;
        for line in include_str!("../../writing/src/meanings.txt").lines() {
            let Some(svg) = line.split('\t').nth(4).filter(|svg| !svg.is_empty()) else { continue };
            assert!(Drawing::of(svg).is_some(), "{line}");
            assert!(inked(svg) > 20, "nothing is seen of {line}");
            all += 1;
        }
        assert!(all > 400, "{all}");
    }

    #[test]
    fn things_are_where_they_are_said_to_be() {
        let svg = |inside: &str| format!(r#"<svg viewBox="0 0 52 52" fill="currentColor">{inside}</svg>"#);
        assert_eq!(inked(&svg(r#"<rect x="0" y="0" width="10" height="10"/>"#)), 100);
        assert_eq!(inked(&svg(r#"<g transform="translate(40 40) scale(2)"><rect x="0" y="0" width="5" height="10"/></g>"#)), 120, "cut off where the picture ends");
        assert_eq!(inked(&svg(r#"<g fill="none"><rect x="0" y="0" width="5" height="10"/></g><rect x="0" y="0" width="5" height="10"/>"#)), 50, "what is said of a group ends with it");
        assert!((300..330).contains(&inked(&svg(r#"<circle cx="26" cy="26" r="10"/>"#))));
    }

    #[test]
    fn what_cannot_be_drawn_whole_is_not_drawn() {
        for svg in ["", "<svg>", r#"<svg viewBox="0 0 52 52"><text x="1">a</text></svg>"#, r#"<svg viewBox="0 0 52 52"><path d="M4 zz"/></svg>"#, r#"<svg viewBox="0 0 52 52"><path d="M4 4h4" filter="url(#a)"/></svg>"#] {
            assert!(Drawing::of(svg).is_none(), "{svg}");
        }
    }
}
