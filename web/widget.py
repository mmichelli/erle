#!/usr/bin/env python3
"""Draws design/widget.html: the control that floats over other apps on the phone, and its spec.

Run from the repository's root:  python3 web/widget.py
"""
import base64, re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
D = (ROOT / "design/index.html").read_text()
tokens = (ROOT / "design/tokens.css").read_text()
style = (ROOT / "site/style.css").read_text()
symbols = D[D.index('<svg width="0" height="0" style="position:absolute"'):]
symbols = symbols[:symbols.index("</svg>") + 6]
build = (ROOT / "web/build.py").read_text()
STATUS = "".join(re.findall(r"'([^']*)'", re.search(r"STATUS = \((.*?)\)\n\n", build, re.S).group(1)))
for name in set(re.findall(r"url\((fonts/[^)]+)\)", tokens + style)):
    uri = "data:font/woff2;base64," + base64.b64encode((ROOT / "design" / name).read_bytes()).decode()
    tokens, style = tokens.replace(f"url({name})", f"url({uri})"), style.replace(f"url({name})", f"url({uri})")

ICON = lambda name, size=20: f'<svg width="{size}" height="{size}"><use href="#{name}"/></svg>'


def control(state="", found=0):
    """The control: one circle. A number sits on it only when something was found."""
    glyph = ICON("stop") if state == "open" else ICON("mic")
    circle = f'<span class="w {state}">{glyph}</span>'
    return f'<span class="wp"><b>{found}</b>{circle}</span>' if found else circle


KEYS = '<div class="kb">' + "".join('<div>' + "".join("<i></i>" for _ in row) + '</div>' for row in ["qwertyuiop", "asdfghjkl", "zxcvbnm"]) + '<div><i class="wide"></i><i class="space"></i><i class="wide"></i></div></div>'
CHAT = '<div class="dim"><div class="chat">Can you send pricing first?</div><div class="chat me">Yes, I’ll bring the board paper.</div></div>'


def phone(field, widget, strip="", below=KEYS, at=""):
    top = f'<div class="top"><span class="icon" style="margin-left: calc(-1 * var(--inside))">{ICON("back", 24)}</span><span class="where">Ingrid</span></div>'
    held = f'<span class="held" style="{at}">{widget}</span>' if widget else ""
    page = f'<div class="page other">{CHAT}<div class="typed">{field}{held}</div>{strip}</div>'
    return f'<div class="device"><div class="phone">{STATUS}{top}{page}{below}</div><i class="home"></i></div>'


caret = '<i class="caret"></i>'
strip = lambda inner: f'<div class="strip">{inner}</div>'
offers = strip('<span class="was">birtday</span><span class="button">birthday</span><span class="button">birthdays</span><span class="button bare" aria-label="Dismiss">×</span>')
dock = ('<div class="dock"><p class="text">Friday above, Thursday here. Which?</p>'
        '<div class="two"><span class="button wide">Friday</span><span class="button wide">Thursday</span></div></div>')

screens = [
    ("Clean", "Green ring. Nothing to say.", phone("Yes, I will send it on Friday." + caret, control("good"))),
    ("Found", "A number. A wave under the word.", phone("happy <u>birtday</u> <u>ingred</u>, <u>its</u> friday" + caret, control("", 3))),
    ("Fix", "Tap the number. One at a time.", phone("happy <u class='on'>birtday</u> <u>ingred</u>, <u>its</u> friday" + caret, control("", 3), offers)),
    ("Speak", "Tap. Talk. It stops when you do.", phone('Happy birthday Ingrid, it’s Friday. <span class="soft">the list goes out</span>', control("open"))),
    ("Ask the editor", "Hold. A question, your answers.", phone("Happy birthday Ingrid, it’s Friday. The list goes out <u class='on'>thursday</u>.", "", "", dock)),
    ("An app says no", "The fix is on the clipboard.", phone("happy <u class='on'>birtday</u> ingred" + caret, control("", 1), strip('<span class="was">Copied</span><span class="button">Paste it</span>'))),
    ("Hide", "Drag it down. Gone in this app.", phone("Yes, I will send it on Friday." + caret, control("good"), '<div class="drop">Hide</div>', KEYS, "right: calc(50% - 1.5rem); bottom: -4.6rem; z-index: 2")),
    ("Out of reach", "Soft. It still records.", phone("Yes, I will send it on Friday." + caret, control("off"))),
]

anatomy = [("Clean", control("good")), ("3 found", control("", 3)), ("Listening", control("open")), ("Working", control("busy")), ("Out of reach", control("off"))]

spec = [
    ("Look", [
        "One circle, 48 dp. White, soft shadow, 2 dp ring.",
        "Ring: ink. Green when the field was checked and is clean.",
        "Listening: filled blue, a stop square. The ring moves with your voice.",
        "Working: an arc goes round. Out of reach: everything soft.",
        "Found: a number sits on top, same width. No tick, no badge.",
    ]),
    ("Where", [
        "Only while a text field has the caret. Never on a password field. Never in Erle.",
        "8 dp above the field, 8 dp from the left edge, away from Send. In a field that fills the screen: the lower right corner.",
        "Drag it: that place is kept for that app.",
    ]),
    ("Touch", [
        "Tap: speak. Tap again, or stop talking for 5 s: it is written.",
        "Tap the number: fixes.",
        "Hold: the editor reads the field. Only if it is on at the laptop.",
        "Drag to the bottom: hidden in this app. The tile brings it back.",
    ]),
    ("Fixing", [
        "A strip over the keyboard’s own suggestions, 48 dp. Never over your text.",
        "What stood, in soft ink. Up to three fixes. A cross to leave it.",
        "Tap one: fixed, and the next comes. Empty: the strip leaves.",
        "Undo stands in the strip for 4 s after the last one.",
        "In the field: a thin soft wave under each word, where the app says where its letters are.",
    ]),
    ("What it reads", [
        "The field you are in, on the phone. Only a hold sends it, to your laptop, for the editor.",
        "0.1 s after a key; the word you are typing, 0.6 s. Nothing is kept.",
        "Switching it on in Android's settings is the yes. Erle asks nothing more.",
    ]),
    ("Without the laptop", [
        "The number and the wave work as ever. No editor.",
        "Speech is recorded and kept, and the ring is soft. It lands in the field if you are still there, else in a document named by the day.",
    ]),
]

css = """
body { background: var(--ground); }
.wrap { width: min(76rem, 100% - 3rem); margin: 0 auto; }
header.wrap { padding: var(--section) 0 var(--part); }
h1 { font: var(--heads) clamp(2.25rem, 5vw, 3.5rem)/1.05 var(--display); letter-spacing: var(--tighter); margin: 0; }
h2 { font: var(--heads) 1.75rem/1.15 var(--display); letter-spacing: var(--tight); margin: var(--section) 0 var(--group); }
/* The control. */
.w { width: 3rem; height: 3rem; border-radius: 50%; box-sizing: border-box; background: var(--float); border: 2px solid var(--ink); color: var(--ink); display: grid; place-items: center; box-shadow: var(--lift); flex: none; }
.w.good { border-color: var(--good); }
.w.open { background: var(--live); border-color: var(--live); color: var(--on-live); }
.w.busy { border-color: var(--line); border-top-color: var(--ink); }
.w.off { border-color: var(--line); color: var(--soft); }
.wp { display: inline-flex; flex-direction: column; align-items: center; background: var(--float); border-radius: var(--pill); box-shadow: var(--lift); }
.wp b { font: var(--name); height: 2.5rem; display: grid; place-items: center; width: 3rem; font-feature-settings: "tnum"; }
.wp .w { box-shadow: none; }
.anatomy { display: flex; flex-wrap: wrap; gap: var(--section); align-items: flex-end; background: var(--sheet); padding: var(--section); border-radius: var(--corner); }
.anatomy figure { margin: 0; display: grid; justify-items: center; gap: var(--group); }
.anatomy .big { zoom: 2; display: grid; }
.anatomy figcaption { font: var(--label); color: var(--soft); }
/* Another app, with the control over it. */
.page.other { display: flex; flex-direction: column; justify-content: flex-end; padding-bottom: 0; }
.typed { position: relative; background: var(--sheet); box-shadow: inset 0 0 0 var(--hair) var(--edge); border-radius: var(--round); padding: var(--inside); font: var(--text); margin: var(--close) 0 var(--inside); }
.held { position: absolute; right: 0; bottom: calc(100% + .5rem); display: grid; }
.typed u { text-decoration: underline wavy var(--soft); text-decoration-thickness: .05em; text-underline-offset: .24em; }
.typed u.on { text-decoration-color: var(--ink); }
.caret { display: inline-block; width: 2px; height: 1.1em; background: var(--ink); vertical-align: text-bottom; margin-left: 1px; }
.strip { margin: 0 calc(-1 * var(--side)); background: var(--float); box-shadow: 0 -1px 0 var(--line); padding: 0 var(--side); display: flex; align-items: center; gap: var(--joined); min-height: var(--bar); }
.strip .was { font: var(--text); color: var(--soft); margin-right: auto; }
.strip .button { padding: 0 var(--close); box-shadow: none; font: var(--label); }
.dock { flex: none; background: var(--float); box-shadow: 0 -1px 0 var(--line); padding: var(--group) var(--side) var(--part); }
.dock .text { margin: 0 0 var(--apart); } .dock .two { display: grid; grid-template-columns: 1fr 1fr; gap: var(--inside); }
.dock .button { box-shadow: inset 0 0 0 var(--hair) var(--edge); }
.kb { flex: none; display: grid; gap: .4rem; padding: var(--inside) var(--close) var(--group); background: var(--line); }
.kb div { display: flex; justify-content: center; gap: .3rem; }
.kb i { flex: 0 0 8.4%; height: 2.5rem; border-radius: .35rem; background: var(--sheet); opacity: .7; }
.kb .wide { flex: 0 0 13%; } .kb .space { flex: 1 1 auto; }
.drop { margin: 0 calc(-1 * var(--side)); text-align: center; font: var(--label); color: var(--soft); padding: 4.2rem 0 var(--inside); background: var(--line); }
.day { display: grid; grid-template-columns: repeat(auto-fill, minmax(17rem, 1fr)); gap: var(--section) var(--part); }
.day figure { margin: 0; } .day .device { zoom: .68; }
.day figcaption { margin-top: var(--apart); }
.day figcaption b { display: block; font: var(--heading); } .day figcaption span { font: var(--meta); color: var(--soft); }
.spec { display: grid; grid-template-columns: repeat(auto-fill, minmax(22rem, 1fr)); gap: var(--part) var(--section); margin: 0; }
.spec dt { font: var(--heading); margin-bottom: var(--close); }
.spec dd { margin: 0 0 var(--close); color: var(--soft); }
footer.wrap { padding: var(--section) 0; border: 0; }
"""
html = f"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Erle: the floating control</title>
<style>{tokens}</style><style>{style}</style><style>{css}</style></head>
<body>{symbols}
<header class="wrap"><h1>The floating control</h1></header>
<main class="wrap">
  <div class="anatomy">{"".join(f'<figure><span class="big">{w}</span><figcaption>{name}</figcaption></figure>' for name, w in anatomy)}</div>
  <h2>In another app</h2>
  <div class="day">{"".join(f'<figure>{m}<figcaption><b>{name}</b><span>{line}</span></figcaption></figure>' for name, line, m in screens)}</div>
  <h2>Spec</h2>
  <dl class="spec">{"".join(f"<div><dt>{name}</dt>{''.join(f'<dd>{line}</dd>' for line in lines)}</div>" for name, lines in spec)}</dl>
</main>
<footer class="wrap"></footer>
</body></html>
"""
(ROOT / "design/widget.html").write_text(html)
print("design/widget.html", len(html))
