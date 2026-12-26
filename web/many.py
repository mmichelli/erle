#!/usr/bin/env python3
"""Draws design/many.html: thousands of documents, and one very long one, on the phone and the laptop.

Run from the repository's root:  python3 web/many.py
"""
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
D = (ROOT / "design/index.html").read_text()
symbols = D[D.index('<svg width="0" height="0" style="position:absolute"'):]
symbols = symbols[:symbols.index("</svg>") + 6]


def icon(name, size=24):
    return f'<svg width="{size}" height="{size}"><use href="#{name}"/></svg>'


def words(path, inside=()):
    """Where you are, and where you can go: the folders you are in, then those in it."""
    here = "".join(f'<b class="{"on" if name == path[-1] else ""}">{name}</b>' for name in path)
    return f'<div class="words">{here}{"".join(f"<b>{name}</b>" for name in inside)}</div>'


def row(when, name, about="", light=False):
    return f'<div class="row{" light" if light else ""}"><i>{when}</i><p>{name}<small>{about}</small></p></div>'


RING = f'<div class="reach"><span class="ring">{icon("mic", 28)}</span></div>'
KEYS = '<div class="keys">' + "".join("<div>" + "".join(f"<i>{k}</i>" for k in line) + "</div>" for line in ["qwertyuiop", "asdfghjkl", "zxcvbnm"]) + '<div><i class="wide"></i><i class="go">↵</i></div></div>'


def phone(body, foot=RING):
    return f'<div class="phone">{body}{foot}</div>'


def field(typed=""):
    return f'<div class="find">{typed + "<u></u>" if typed else "<span>Find or new</span>"}</div>'


def handle(at, says, big=True):
    return f'<div class="handle" style="top:{at}%"><em class="{"big" if big else ""}">{says}</em><i></i></div>'


ALL = ["Work", "Walks", "Home", "Swedish", "Archive"]
phones = [
    ("Documents", "The margin says when. Folders used last come first.",
     phone(field() + words(["All"], ALL) + '<div class="list">'
           + row("Today", "Board paper", "Work") + row("", "Walk", "Walks") + row("", "Rent", "Home")
           + row("Yesterday", "Pricing", "Work") + row("", "Hiring", "Work · People")
           + row("Monday", "Letter to Ada", "Home") + row("12 Dec", "Istanbul", "Work · Customers") + "</div>")),
    ("In a folder", "Tap a word to go in. Tap All to come out.",
     phone(field() + words(["All", "Work"], ["Customers", "People", "2025"]) + '<div class="list">'
           + row("Today", "Board paper") + row("Yesterday", "Pricing") + row("", "Hiring", "People")
           + row("12 Dec", "Istanbul", "Customers") + row("9 Dec", "Oslo", "Customers") + row("", "Budget")
           + row("November", "Go-live", "Customers") + "</div>")),
    ("Far down", "Drag the handle. It says where you are.",
     phone(field() + words(["All"], ALL) + '<div class="list far">'
           + row("March", "Path along the river", "Walks") + row("", "Supplier terms", "Work") + row("", "Garden", "Home")
           + row("", "Interview, Kari", "Work · People") + row("", "Bergen", "Work · Customers") + row("", "Long run", "Walks")
           + row("", "Spring list", "Home") + "</div>" + handle(47, "March 2025"))),
    ("Find", "Names first, then the words inside.",
     phone(field("pric") + '<div class="list">'
           + row("Yesterday", "<b>Pric</b>ing", "Work") + row("2024", "Old <b>pric</b>e list", "Archive")
           + row("New", "<b>pric</b>")
           + row("Today", "Board paper", "I don’t want to touch <b>pric</b>es before April.") + "</div>", KEYS)),
    ("Out of reach", "What is on the phone opens. The rest is lighter.",
     phone(field() + words(["All"], ALL) + '<div class="list">'
           + row("Today", "Board paper", "Work") + row("", "Walk", "Walks") + row("", "Rent", "Home", True)
           + row("Yesterday", "Pricing", "Work") + row("", "Hiring", "Work · People", True)
           + row("Monday", "Letter to Ada", "Home", True) + row("12 Dec", "Istanbul", "Work · Customers", True) + "</div>")),
    ("A long document", "The same handle. It says the heading.",
     phone('<div class="page"><p>People walk here before work, and the berries grow by the bridge.</p><h3>The bridge</h3>'
           '<p>It was built twice. The first one went with the ice in 1927, and for two years there was a boat.</p>'
           '<p>Nobody remembers who paid for the second, but the stone is from the quarry on the north side.</p>'
           '<p>In spring the water stands a metre below the arch.</p></div>' + handle(38, "The bridge"))),
]


def tree(*lines):
    return "".join(f'<div class="t{" on" if on else ""}{" doc" if not count and not sign else ""}" style="padding-left:{12 + 20 * deep}px"><s>{sign}</s><span>{name}</span><small>{count}</small></div>'
                   for deep, sign, name, count, on in lines)


def window(side, title, body):
    return (f'<div class="window"><div class="side"><b class="brand">Erle</b>{side}</div>'
            f'<div class="main"><div class="bar">{title}</div>{body}</div></div>')


PAGE = ('<div class="column"><h2>Pricing</h2><p>The lira dropped twenty per cent in March and we ate all of it. I don’t want to touch prices '
        'before April, because half our customers are on yearly deals.</p><h2>Go-live</h2><p>Istanbul goes live on the ninth.</p></div>')
TREE = tree(
         (0, "›", "Archive", "14,212", 0), (0, "›", "Home", "318", 0), (0, "⌄", "Work", "2,940", 0), (1, "›", "2025", "1,104", 0),
         (1, "›", "Customers", "1,371", 0), (1, "›", "People", "86", 0), (1, "", "Board paper", "", 1), (1, "", "Pricing", "", 0),
         (1, "", "Budget", "", 0), (1, "", "Offsite", "", 0), (1, "", "Supplier terms", "", 0), (1, "", "Roadmap", "", 0))
windows = [
    ("The laptop", "Folders are closed, and say how many. In a folder, newest first.",
     window(TREE, "Board paper", PAGE)),
    ("Files, on the laptop", "A name, a word, a pattern or a subject. Esc closes it.",
     window(TREE, "Board paper", PAGE + '<div class="files"><div class="find">pric<u></u></div><div class="hits">'
            '<div class="on"><span><b>Pric</b>ing</span><small>Work</small></div><div><span>Old <b>pric</b>e list</span><small>Archive</small></div>'
            '<div><span><b>pric</b></span><small>New in Work</small></div>'
            '<div class="in"><span>Board paper</span><small>…want to touch <b>pric</b>es before April.</small></div>'
            '<div class="in"><span>Istanbul</span><small>They asked for the <b>pric</b>e twice.</small></div></div></div>')),
]

logic = [
    ("Fifty at a time", "The laptop draws the next before you reach the end. The phone has every name and date, so its handle knows the whole length."),
    ("Asked at the laptop", "Finding looks at every name and inside every document. Out of reach, the phone looks in what has been opened on it."),
    ("Your place is kept", "Open a document, come back: same folder, same row."),
    ("Nothing moves under your finger", "What changes elsewhere waits until you stop scrolling."),
    ("Short lists stay short", "No folders, no row of words. One screen of documents, no handle."),
    ("No sorting, no settings", "Newest first. A folder or a word is the filter."),
]

css = """
* { box-sizing: border-box; } body { margin: 0; background: var(--ground); color: var(--ink); font: var(--text); }
.wrap { width: 76rem; margin: 0 auto; padding: var(--section) 0; }
h1 { font: var(--heads) 3rem/1.05 var(--display); letter-spacing: var(--tighter); margin: 0 0 var(--section); }
.phones { display: grid; grid-template-columns: repeat(3, 22.5rem); gap: var(--section) 4.25rem; }
figure { margin: 0; } figcaption { margin-top: var(--apart); } figcaption b { display: block; font: var(--heading); } figcaption span { font: var(--meta); color: var(--soft); }
.phone { position: relative; width: 22.5rem; height: 45rem; border-radius: 2rem; overflow: hidden; background: var(--ground); box-shadow: var(--lift); display: flex; flex-direction: column; padding-top: 1.5rem; }
.phone > * { flex: none; }
.find { padding: var(--apart) var(--side); font: var(--text); } .find span { color: var(--soft); }
.find u { display: inline-block; width: 2px; height: 1.2em; background: var(--ink); vertical-align: text-bottom; margin-left: 1px; }
.words { display: flex; gap: var(--group); padding: 0 var(--side); height: var(--press); align-items: center; overflow: hidden; white-space: nowrap;
  -webkit-mask-image: linear-gradient(90deg, #000 88%, transparent); }
.words b { font: var(--label); color: var(--soft); } .words .on { color: var(--ink); }
.phone .list { flex: 1 1 0; overflow: hidden; padding-top: var(--close); }
.row { display: grid; grid-template-columns: 4.5rem 1fr; gap: var(--apart); padding: 0 var(--side); min-height: 4rem; }
.row i { font: var(--small); font-style: normal; color: var(--soft); padding-top: .4rem; } .row p { margin: 0; font: var(--text); }
.row small { display: block; font: var(--small); color: var(--soft); padding-bottom: var(--inside); } .row b { font-weight: 600; } .row small b { color: var(--ink); }
.light p { color: var(--soft); }
.reach { height: 7.5rem; display: grid; place-items: center; }
.ring { width: var(--control); height: var(--control); border-radius: 50%; box-shadow: inset 0 0 0 var(--ring) var(--ink); display: grid; place-items: center; }
.handle { position: absolute; right: 0; display: flex; align-items: center; gap: var(--apart); }
.handle i { width: .375rem; height: 3rem; border-radius: 3px 0 0 3px; background: var(--ink); }
.handle em { font: var(--heads) 1.75rem/2rem var(--display); letter-spacing: var(--tight); font-style: normal; background: var(--float); box-shadow: var(--lift); border-radius: var(--corner); padding: var(--inside) var(--apart); }
.far .row { opacity: .45; }
.page { flex: 1 1 0 !important; padding: var(--part) var(--side) 0; overflow: hidden; } .page p { margin: 0 0 var(--apart); } .page h3 { font: var(--heading); margin: var(--part) 0 var(--joined); }
.keys { display: grid; gap: .4rem; padding: var(--close) var(--joined) var(--apart); background: var(--line); } .keys div { display: flex; justify-content: center; gap: .25rem; }
.keys i { flex: 0 0 8.8%; height: 2.6rem; border-radius: .35rem; background: var(--sheet); font: 500 1rem/2.6rem var(--body); text-align: center; } .keys .wide { flex-basis: 60%; } .keys .go { flex-basis: 16%; }
.windows { display: grid; gap: var(--section); margin-top: 4rem; }
.window { position: relative; display: grid; grid-template-columns: 240px 1fr; height: 36rem; border-radius: var(--corner); overflow: hidden; box-shadow: var(--lift); background: var(--sheet); font: 400 14px/20px var(--body); }
.side { background: var(--ground); border-right: 1px solid var(--line); padding: 0 8px; } .brand { display: block; height: 48px; font: 600 14px/48px var(--body); text-align: center; }
.window .find { font: 400 14px/20px var(--body); padding: 8px 12px; }
.t { display: flex; align-items: center; height: 36px; padding-right: 12px; border-radius: 8px; font-weight: 600; } .t span { flex: 1; } .t s { text-decoration: none; width: 18px; color: var(--soft); }
.t small, .hits small { font: 400 14px/20px var(--body); color: var(--soft); font-variant-numeric: tabular-nums; } .doc { font-weight: 400; } .t.on, .hits .on { background: var(--line); }
.files { position: absolute; top: 72px; left: 50%; width: 560px; margin-left: -280px; padding: 8px; background: var(--float); border-radius: var(--corner); box-shadow: var(--lift); }
.hits div { padding: 8px 12px; border-radius: 8px; display: flex; justify-content: space-between; gap: 8px; } .hits .in { display: block; } .hits .in small { display: block; } .hits b { font-weight: 600; } .hits small b { color: var(--ink); }
.bar { height: 48px; line-height: 48px; text-align: center; border-bottom: 1px solid var(--line); } .column { width: 640px; margin: 32px auto; font: var(--text); } .column h2 { font: 700 24px/32px var(--display); margin: 24px 0 4px; } .column p { margin: 0 0 12px; }
dl { display: grid; grid-template-columns: repeat(3, 1fr); gap: var(--part) var(--section); margin: 4rem 0 0; } dt { font: var(--heading); } dd { margin: var(--joined) 0 0; font: var(--meta); color: var(--soft); }
"""
drawn = lambda all: "".join(f"<figure>{picture}<figcaption><b>{name}</b><span>{line}</span></figcaption></figure>" for name, line, picture in all)
html = f"""<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Erle with twenty thousand documents</title>
<link rel="stylesheet" href="tokens.css"><style>{css}</style></head>
<body>{symbols}<div class="wrap"><h1>Twenty thousand documents</h1>
<div class="phones">{drawn(phones)}</div><div class="windows">{drawn(windows)}</div>
<dl>{"".join(f"<div><dt>{name}</dt><dd>{line}</dd></div>" for name, line in logic)}</dl></div></body></html>
"""
(ROOT / "design/many.html").write_text(html)
