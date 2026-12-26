#!/usr/bin/env python3
"""Draws design/android.html: the phone's workflow as one day, in one file that opens anywhere.

The screens use the app's own parts from design/index.html and the phone body from the site.
Run from the repository's root:  python3 web/android.py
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
STATUS = re.search(r"STATUS = \((.*?)\)\n\n", build, re.S).group(1)
STATUS = "".join(re.findall(r"'([^']*)'", STATUS))


def data(path, kind):
    return f"data:{kind};base64," + base64.b64encode((ROOT / path).read_bytes()).decode()


for name in re.findall(r"url\((fonts/[^)]+)\)", tokens + style):
    tokens = tokens.replace(f"url({name})", f"url({data('design/' + name, 'font/woff2')})")
    style = style.replace(f"url({name})", f"url({data('design/' + name, 'font/woff2')})")

ICON = lambda name, size=24: f'<svg width="{size}" height="{size}"><use href="#{name}"/></svg>'


def top(on):
    tab = lambda name: f'<span class="label" style="padding: var(--close) 0; {"box-shadow: inset 0 -3px 0 var(--ink)" if name == on else "color: var(--soft)"}">{name}</span>'
    tabs = "".join(tab(t) for t in ["Speak", "Order", "Edit"])
    return (f'<div class="top"><span class="icon" style="margin-left: calc(-1 * var(--inside))">{ICON("docs")}</span>'
            f'<span style="flex:1; display:flex; justify-content:center; gap: var(--group)">{tabs}</span><span class="icon"></span></div>')


def phone(on, page, reach, title_dot=False):
    return (f'<div class="device"><div class="phone">{STATUS}{top(on)}<div class="page">{page}</div>'
            f'<div class="reach">{reach}</div></div><i class="home"></i></div>')


MIC = f'<div class="keys"><span class="icon">{ICON("undo")}</span><span class="control">{ICON("mic", 28)}</span><span class="icon">{ICON("keys")}</span></div>'
STOP = f'<div class="keys"><span></span><span class="control open">{ICON("stop", 28)}</span><span></span></div>'
title = lambda waiting=False: f'<p class="title">Board paper{"<i class=dot></i>" if waiting else ""}</p>'

pricing = "The lira dropped twenty per cent in March and we ate all of it."
KEYS = '<div class="kb">' + "".join('<div>' + "".join(f"<i>{k}</i>" for k in row) + '</div>' for row in ["qwertyuiop", "asdfghjkl", "zxcvbnm"]) + f'<div><i class="mic">{ICON("mic", 20)}</i><i class="space"></i><i class="mic">{ICON("undo", 20)}</i></div></div>'
PAIR = ('<div class="device"><div class="phone">' + STATUS + '<div class="page" style="display:flex; flex-direction:column; align-items:center; justify-content:center; gap: var(--group)">'
        '<div class="finder"><i></i><i></i><i></i><i></i></div><p class="title" style="text-align:center">Find your laptop</p></div>'
        '<div class="reach"></div></div><i class="home"></i></div>')
screens = [
    ("First time", "Point it at the laptop. Done.", PAIR),
    ("Open", "Where you left off.",
     phone("Speak", title() + f'<p class="heading">Pricing</p><p class="text">{pricing}</p>', MIC)),
    ("Talk", "Press. Talk. Pocket it.",
     phone("Speak", '<div style="margin-top: var(--part)"><svg width="240" height="240" viewBox="0 0 200 200" style="display:block;margin:0 auto"><circle cx="100" cy="100" r="84" fill="none" stroke="var(--live)" stroke-width="10"/></svg></div><p class="said" style="text-align:center; margin-top: var(--group)">“nobody on the board knows yet”</p>', STOP)),
    ("Out of reach", "It waits, then sends itself.",
     phone("Speak", title(True) + f'<p class="heading">Pricing</p><p class="text">{pricing}</p><p class="text wait">I don’t want to touch prices before April.</p><p class="heading wait">Go-live</p><p class="text wait">Istanbul goes live on the ninth. Nobody on the board knows yet.</p>', MIC)),
    ("Order", "Drag. Bracket. Strike.",
     phone("Order", title() + '<div class="rows" style="margin-top: var(--group)">' + "".join(
         f'<div class="rowi{" held" if held else ""}"><span class="small">{t}</span><span class="span"><span class="text {"soft" if soft else ""}">{line}</span></span></div>'
         for t, line, held, soft in [("08:02", "The lira dropped twenty per cent.", False, False), ("08:09", "The hiring bit is way too long.", True, False), ("08:03", "I don’t want to touch prices before April.", False, False), ("08:14", "um, where was I", False, True)]) + "</div>", MIC)),
    ("Fix", "One at a time.",
     phone("Speak", title() + f'<p class="heading">Pricing</p><p class="text">{pricing} I don’t want to touch prices before April, <u class="found">becuase</u> half our customers are on yearly deals.</p>',
           '<div class="offers"><span class="button">because</span><span class="button">became</span><span class="button">Keep mine</span></div>' + MIC)),
    ("Write", "Tap. Type. It’s a page.",
     phone("Speak", title() + f'<p class="heading">Pricing</p><p class="text">{pricing} I’d rather not touch prices before April<i class="caret"></i></p><p class="heading">Go-live</p><p class="text">Istanbul goes live on the ninth.</p>', KEYS)),
    ("Changed at the desk", "Both stay. Cut one.",
     phone("Speak", title() + f'<p class="heading">Pricing</p><p class="text">{pricing}</p><p class="text">We hold prices until April. Half our customers are on yearly deals.</p><p class="text beside">I’d rather not touch prices before April</p>',
           MIC)),
    ("Edit", "Stet or accept.",
     phone("Edit", f'<p class="heading" style="margin-top: 0">Pricing</p><p class="text">{pricing} I don’t want to touch prices before <s>March</s> <mark>April</mark>.</p><p class="meta">Go-live says April. Which is it?</p><p class="heading">Go-live</p><p class="text">Istanbul goes live on the ninth.</p>',
           '<div class="line">1 of 3</div><div style="display:grid; grid-template-columns:1fr 1fr; gap: var(--inside); width:100%"><span class="button wide">Stet</span><span class="button loud wide">Accept</span></div>')),
    ("Documents", "Newest first.",
     phone("Speak", '<p class="title">Documents</p><div class="rows" style="margin-top: var(--group)">' + "".join(
         f'<div class="rowi"><span class="span"><span class="text">{name}{"<i class=dot></i>" if waiting else ""}</span><span class="small" style="display:block">{when}</span></span></div>'
         for name, when, waiting in [("Board paper", "Today", True), ("Pricing", "Yesterday", False), ("Walk notes", "Monday", False)]) + "</div>",
           '<div class="keys"><span></span><span class="button loud">New</span><span></span></div>')),
]

decisions = [
    ("Opens in a document", "The last one."),
    ("One control", "Press to talk. Press to stop."),
    ("The page is the field", "Tap, type. Nothing to confirm."),
    ("Out of reach is not a mode", "A hollow mark. It sends itself."),
    ("The laptop decides", "If a part changed, both stay."),
    ("No settings", "Paired once, by camera."),
    ("Nothing open", "Goes to today’s walk note."),
    ("The editor is asked", "Only on Edit."),
]
flow = ["Open", "Talk", "Order", "Fix", "Edit", "At the desk"]
css = """
body { background: var(--ground); }
.wrap { width: min(76rem, 100% - 3rem); margin: 0 auto; }
header.wrap { padding: var(--section) 0 var(--part); }
h1 { font: var(--heads) clamp(2.25rem, 5vw, 3.5rem)/1.05 var(--display); letter-spacing: var(--tighter); margin: 0 0 var(--apart); }
h2 { font: var(--heads) 1.75rem/1.15 var(--display); letter-spacing: var(--tight); margin: var(--section) 0 var(--group); }
.flow { display: flex; flex-wrap: wrap; align-items: center; gap: var(--close); font: var(--label); color: var(--soft); margin: 0; padding: 0; list-style: none; }
.flow li { display: flex; align-items: center; gap: var(--close); }
.flow b { color: var(--ink); background: var(--sheet); box-shadow: inset 0 0 0 1px var(--line); border-radius: var(--pill); padding: var(--close) var(--apart); font-weight: 600; }
.flow li + li::before { content: "→"; }
.day { display: grid; grid-template-columns: repeat(auto-fill, minmax(17rem, 1fr)); gap: var(--section) var(--part); }
.day figure { margin: 0; } .day .device { zoom: .68; }
.day figcaption { margin-top: var(--apart); max-width: 16rem; }
.day figcaption b { display: block; font: var(--heading); } .day figcaption span { font: var(--meta); color: var(--soft); }
.day figcaption i { font: var(--heads) .8125rem/1 var(--display); color: var(--live); font-style: normal; margin-right: var(--close); }
.dot { display: inline-block; width: .5rem; height: .5rem; border-radius: 50%; box-shadow: inset 0 0 0 1.5px var(--soft); margin-left: .5rem; vertical-align: middle; }
.wait { position: relative; color: var(--soft); }
.wait::before { content: ""; position: absolute; left: -.95rem; top: .6em; width: .45rem; height: .45rem; border-radius: 50%; box-shadow: inset 0 0 0 1.5px var(--soft); }
.found { text-decoration: underline dotted var(--ink) 2px; text-underline-offset: .25em; }
.offers { display: flex; gap: var(--close); justify-content: center; margin-bottom: var(--apart); }
.offers .button { height: 2.25rem; padding: 0 var(--apart); }
.field { box-shadow: 0 0 0 2px var(--live); border-radius: var(--round); padding: var(--close); margin-inline: calc(-1 * var(--close)); }
.kb { width: 100%; display: grid; gap: .35rem; margin: 0 calc(-1 * var(--close)); }
.kb div { display: flex; justify-content: center; gap: .25rem; }
.kb i { flex: 0 0 8.6%; height: 2.4rem; border-radius: .35rem; background: var(--sheet); box-shadow: inset 0 0 0 1px var(--line); font: 500 .95rem/2.4rem var(--body, inherit); font-style: normal; text-align: center; color: var(--ink); }
.kb .space { flex: 1 1 auto; } .kb .mic { flex: 0 0 14%; display: grid; place-items: center; }
.caret { display: inline-block; width: 2px; height: 1.1em; background: var(--live); vertical-align: text-bottom; margin-left: 1px; }
.beside { box-shadow: inset 3px 0 0 var(--live); padding-left: var(--inside); margin-left: calc(-1 * var(--inside)); }
.rowi.held { background: var(--sheet); box-shadow: 0 6px 20px rgb(0 0 0 / .18); border-radius: var(--round); transform: translateY(-.4rem) rotate(-.6deg); position: relative; z-index: 1; }
.desk img { display: block; width: 100%; height: auto; border-radius: .7rem; box-shadow: 0 0 0 1px rgb(24 35 58 / .14), 0 2rem 3rem -1.4rem rgb(16 24 40 / .4); }
.two { display: grid; grid-template-columns: 1fr 1fr; gap: var(--section); align-items: start; }
.decide { display: grid; grid-template-columns: 1fr 1fr; gap: var(--group) var(--part); margin: 0; }
.decide div { border-top: 2px solid var(--ink); padding-top: var(--inside); }
.decide dt { font: var(--heading); } .decide dd { margin: var(--joined) 0 0; color: var(--soft); font: var(--meta); }
.finder { width: 13rem; height: 13rem; position: relative; }
.finder i { position: absolute; width: 2.5rem; height: 2.5rem; border: 3px solid var(--ink); }
.finder i:nth-child(1) { left: 0; top: 0; border-right: 0; border-bottom: 0; border-top-left-radius: var(--round); }
.finder i:nth-child(2) { right: 0; top: 0; border-left: 0; border-bottom: 0; border-top-right-radius: var(--round); }
.finder i:nth-child(3) { left: 0; bottom: 0; border-right: 0; border-top: 0; border-bottom-left-radius: var(--round); }
.finder i:nth-child(4) { right: 0; bottom: 0; border-left: 0; border-top: 0; border-bottom-right-radius: var(--round); }
footer.wrap { padding: var(--section) 0; border: 0; }
@media (max-width: 60rem) { .two, .decide { grid-template-columns: 1fr; } }
"""
figs = "".join(f'<figure>{markup}<figcaption><b><i>{n}</i>{name}</b><span>{line}</span></figcaption></figure>' for n, (name, line, markup) in enumerate(screens))
html = f"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Erle on the phone: one day</title>
<style>{tokens}</style><style>{style}</style><style>{css}</style></head>
<body>{symbols}
<header class="wrap">
  <h1>Erle on the phone: one day</h1>
  <ol class="flow">{"".join(f"<li><b>{step}</b></li>" for step in flow)}</ol>
</header>
<main class="wrap">
  <div class="day">{figs}</div>
  <h2>At the desk</h2>
  <div class="two">
    <figure class="desk" style="margin:0"><img src="{data('design/linux-app.png', 'image/png')}" alt="The same document in the laptop app."><figcaption style="margin-top: var(--inside)">Already there.</figcaption></figure>
    <div>
      <dl class="decide">{"".join(f"<div><dt>{name}</dt><dd>{line}</dd></div>" for name, line in decisions)}</dl>
    </div>
  </div>
</main>
<footer class="wrap"></footer>
</body></html>
"""
(ROOT / "design/android.html").write_text(html)
print("design/android.html", len(html))
