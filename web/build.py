#!/usr/bin/env python3
"""Builds the website: site/index.html and site/style.css.

The phone screens are not drawn again here. They are taken from design/index.html, the page the
app is designed on, so the site cannot show a screen the design does not have. The laptop is a
picture of the real window. Run from the repository's root:  python3 web/build.py
"""
import math, random, re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
D = (ROOT / "design/index.html").read_text()

app_css = D[D.index("/* ---- the app ---- */"):D.index("/* The pen:")]
pen_css = D[D.index("/* The pen:"):D.index(".jobs td")]
marked = re.search(r"\.marked \.rowi \{[^}]*\}", D).group(0)
symbols = D[D.index('<svg width="0" height="0" style="position:absolute"'):]
symbols = symbols[:symbols.index("</svg>") + 6]


# ---- ink: a stroke as a pen makes it, thin where it lands and lifts, a little unsteady ----

def bezier(p0, p1, p2, p3, n=22):
    for i in range(n + 1):
        t = i / n
        a, b, c, d = (1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t * t, t ** 3
        yield (a * p0[0] + b * p1[0] + c * p2[0] + d * p3[0], a * p0[1] + b * p1[1] + c * p2[1] + d * p3[1])


def ink(curves, width=2.7, seed=1):
    """One stroke through cubic curves, as a filled shape whose width follows the hand's pressure."""
    rnd = random.Random(seed)
    pts = []
    for curve in curves:
        new = list(bezier(*curve))
        pts += new[1:] if pts else new
    n = len(pts)
    # Slow noise: the hand drifts, it does not shake.
    drift = [rnd.uniform(-1, 1) for _ in range(n // 6 + 3)]
    press = [rnd.uniform(-1, 1) for _ in range(n // 8 + 3)]
    def slow(noise, i, step):
        a, f = divmod(i / step, 1)
        return noise[int(a)] * (1 - f) + noise[int(a) + 1] * f
    left, right = [], []
    for i, (x, y) in enumerate(pts):
        x0, y0 = pts[max(i - 1, 0)]
        x1, y1 = pts[min(i + 1, n - 1)]
        dx, dy = x1 - x0, y1 - y0
        length = math.hypot(dx, dy) or 1
        nx, ny = -dy / length, dx / length
        t = i / (n - 1)
        # Lands light, bears down, lifts quickly.
        w = width * (0.28 + 0.72 * math.sin(math.pi * min(t * 1.15, 1)) ** 0.55) * (1 + 0.16 * slow(press, i, 8))
        off = 0.45 * slow(drift, i, 6)
        x, y = x + nx * off, y + ny * off
        left.append((x + nx * w / 2, y + ny * w / 2))
        right.append((x - nx * w / 2, y - ny * w / 2))
    shape = left + right[::-1]
    return "M" + " L".join(f"{x:.1f} {y:.1f}" for x, y in shape) + "Z"


def pen(width, height, strokes, words=()):
    paths = "".join(f'<path d="{ink(curves, w, seed)}"/>' for seed, (curves, w) in enumerate(strokes, 3))
    text = "".join(f'<text x="{x}" y="{y}" transform="rotate({turn} {x} {y})">{word}</text>' for word, x, y, turn in words)
    return f'<svg class="pen" width="{width}" height="{height}" viewBox="0 0 {width} {height}" aria-hidden="true">{paths}{text}</svg>'


# ---- the phone: a screen from the design page, in a body ----

STATUS = ('<div class="status"><span>9:41</span><i></i><span class="signs">'
          '<svg width="17" height="12" viewBox="0 0 17 12"><path d="M1 9h2v3H1zM5 6.5h2V12H5zM9 4h2v8H9zM13 1h2v11h-2z"/></svg>'
          '<svg width="25" height="12" viewBox="0 0 25 12"><rect x=".5" y=".5" width="21" height="11" rx="3.2" fill="none" stroke="currentColor" opacity=".45"/><rect x="2" y="2" width="15" height="8" rx="1.8"/><path d="M23 4v4c.8-.3 1.4-1 1.4-2S23.800 4.300 23 4z" opacity=".45"/></svg>'
          '</span></div>')


def screen(note_start):
    i = D.index(note_start)
    a = D.rindex('<div class="phone">', 0, i)
    b = D.rindex('<p class="note">', 0, i)
    return D[a:b].rstrip()


def device(markup, cls=""):
    markup = markup.replace('<div class="phone">', '<div class="phone">' + STATUS, 1)
    return f'<div class="device {cls}">{markup}<i class="home"></i></div>'


P = {k: screen(v) for k, v in {"speak": "<b>Listening.</b>", "quiet": "<b>Quiet.</b>", "order": "<b>Order.</b>", "edit": "<b>A correction.</b>"}.items()}

# The Order screen's pen marks, drawn again as ink: a brace round two lines, the word written
# beside them, and a line struck through.
old_pen = P["order"][P["order"].index('<svg class="pen"'):P["order"].index("</svg>", P["order"].index('<svg class="pen"')) + 6]
brace = [((99, 9), (84, 11), (87, 26), (88, 58)), ((88, 58), (89, 78), (84, 85), (76, 88)), ((76, 88), (85, 91), (90, 99), (88, 118)), ((88, 118), (86, 152), (85, 165), (100, 167))]
strike = [((92, 311), (140, 304), (196, 315), (252, 306))]
P["order"] = P["order"].replace(old_pen, pen(360, 352, [(brace, 2.9), (strike, 2.6)], [("Pricing", 262, 97, -5)]))


css = """/* The website. Colours, type and spacing come from tokens.css, the same file the app is drawn
   from. Made by web/build.py; change it there. */
@font-face { font-family: "Caveat"; font-weight: 600; font-display: swap; src: url(fonts/caveat-600.woff2) format("woff2"); }
* { box-sizing: border-box; }
html { -webkit-text-size-adjust: 100%; scroll-behavior: smooth; }
body { margin: 0; background: var(--ground); color: var(--ink); font: var(--text); }
a { color: inherit; text-underline-offset: .2em; }
.wrap { width: min(72rem, 100% - 3rem); margin: 0 auto; }
.bar { display: flex; align-items: center; justify-content: space-between; height: 4.5rem; }
.brand { font: var(--heads) 1.5rem/1 var(--display); letter-spacing: var(--tight); text-decoration: none; display: flex; align-items: center; gap: var(--close); }
.brand svg { color: var(--live); }
.bar nav { display: flex; gap: var(--group); font: var(--label); }
.bar nav a { text-decoration: none; color: var(--soft); } .bar nav a:hover { color: var(--ink); }
h1 { font: var(--heads) clamp(2.75rem, 6.2vw, 4.75rem)/1 var(--display); letter-spacing: var(--tighter); margin: 0 0 var(--group); text-wrap: balance; }
h2 { font: var(--heads) clamp(1.9rem, 4vw, 2.75rem)/1.1 var(--display); letter-spacing: var(--tight); margin: 0 0 var(--apart); text-wrap: balance; }
.lede b { color: var(--ink); font-weight: 600; }
.lede { font: var(--said); color: var(--soft); max-width: 31rem; margin: 0 0 var(--group); }
.state { display: inline-flex; align-items: center; gap: var(--close); font: var(--label); color: var(--soft); }
.state::before { content: ""; width: .5rem; height: .5rem; border-radius: 50%; background: var(--good); }
.kicker { font: var(--label); color: var(--live); margin: 0 0 var(--close); }
section.part { padding: 6rem 0; }
section.tint { background: var(--sheet); border-block: var(--hair) solid var(--line); }

/* The top: the words, and the two machines they live on. */
.hero { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: var(--section); align-items: center; padding: var(--part) 0 6rem; }
.pair { position: relative; width: 38rem; height: 36rem; }
.pair .window { position: absolute; right: 0; top: 0; width: 34rem; margin: 0; }
.pair .device { position: absolute; left: 0; bottom: 0; zoom: .62; }

/* A phone with a body: glass, a camera, the time, a shadow on the table. */
.device { position: relative; width: 23.75rem; padding: .625rem; border-radius: 3.25rem; flex: none;
  background: linear-gradient(145deg, #3A4152 0%, #0C0F15 38%, #1B202B 100%);
  box-shadow: inset 0 0 0 1.5px #4A5163, inset 0 0 0 3px #0A0C11, 0 1px 0 1px #000,
    0 2.2rem 3rem -1.4rem rgb(16 24 40 / .55), 0 4.5rem 6rem -3rem rgb(16 24 40 / .45); }
.device::before, .device::after { content: ""; position: absolute; width: 3px; background: #1B202B; border-radius: 2px; }
.device::before { right: -3px; top: 9.5rem; height: 4.75rem; }
.device::after { left: -3px; top: 7.5rem; height: 2.5rem; box-shadow: 0 3.5rem 0 #1B202B; }
.device .phone { height: 43rem; border-radius: 2.65rem; box-shadow: none; }
.device .home { position: absolute; left: 50%; bottom: 1.1rem; width: 8.5rem; height: .28rem; margin-left: -4.25rem; border-radius: 1rem; background: var(--ink); opacity: .85; }
.device .reach { padding-bottom: 1rem; }
.status { flex: none; height: 2.6rem; padding: .35rem 1.75rem 0; display: flex; align-items: center; justify-content: space-between; font: 600 .9375rem/1 var(--body); color: var(--ink); position: relative; }
.status i { position: absolute; left: 50%; top: .8rem; width: .8rem; height: .8rem; margin-left: -.4rem; border-radius: 50%; background: #0A0C11; box-shadow: inset 0 0 0 2px #1C2230; }
.status .signs { display: flex; gap: .4rem; align-items: center; } .status svg { fill: currentColor; }
.device .top { height: 3rem; }

@media (prefers-color-scheme: dark) { .device { background: linear-gradient(145deg, #5A6276 0%, #232936 40%, #343B4B 100%); box-shadow: inset 0 0 0 1.5px #7A8398, inset 0 0 0 3px #0A0C11, 0 2.2rem 3rem -1.4rem #000; } .status i { background: #000; } }

/* Ink. */
.pen path { fill: #1D3159; stroke: #1D3159; stroke-width: .5; stroke-linejoin: round; opacity: .92; }
.pen text { font: 600 1.7rem/1 "Caveat", cursive; fill: #1D3159; opacity: .92; font-style: normal; }
@media (prefers-color-scheme: dark) { .pen path { fill: #A9C4F2; stroke: #A9C4F2; } .pen text { fill: #A9C4F2; } }

/* The laptop: a picture of the real window. */
.window { display: block; margin: 0; }
.window img { display: block; width: 100%; height: auto; border-radius: .7rem; box-shadow: 0 0 0 1px rgb(24 35 58 / .14), 0 2.2rem 3rem -1.4rem rgb(16 24 40 / .4), 0 4.5rem 6rem -3rem rgb(16 24 40 / .35); }
figure { margin: 0; } figcaption { font: var(--meta); color: var(--soft); margin-top: var(--inside); }

/* The rule, shown rather than told. */
.rule { background: var(--fill); color: var(--on-fill); }
.rule .wrap { display: grid; grid-template-columns: minmax(0, 5fr) minmax(0, 6fr); gap: var(--section); align-items: center; }
.rule .kicker { color: inherit; opacity: .6; margin: 0 0 var(--close); }
.rule p { margin: 0; opacity: .78; max-width: 30rem; }
.proof { display: grid; gap: var(--apart); font: var(--said); }
.proof div { border-radius: var(--corner); padding: var(--apart) var(--group); background: rgb(255 255 255 / .07); }
.proof small { display: block; font: var(--label); opacity: .6; margin-bottom: var(--joined); }
.proof s { opacity: .45; text-decoration-thickness: 2px; }
.proof .no { box-shadow: inset 0 0 0 1px rgb(255 255 255 / .22); background: none; }
.proof mark { background: none; color: inherit; border-bottom: 2px dashed currentColor; padding-bottom: 1px; }
.proof .said { opacity: .62; }
@media (prefers-color-scheme: dark) { .rule { background: #182745; color: #EEF1F6; } }

/* The three steps. */
.step { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 5rem; align-items: center; }
.step.flip { grid-template-columns: auto minmax(0, 1fr); }
.step .device { zoom: .78; }
.step p { color: var(--soft); max-width: 30rem; margin: 0 0 var(--apart); }
.step .num { font: var(--heads) 1rem/1 var(--display); color: var(--live); display: inline-flex; width: 2rem; height: 2rem; border-radius: 50%; box-shadow: inset 0 0 0 2px currentColor; align-items: center; justify-content: center; margin-bottom: var(--apart); }
.shot { justify-self: center; }

/* Whose words: a measure. */
.measure { display: flex; height: 3.5rem; border-radius: var(--round); overflow: hidden; margin: var(--part) 0 var(--apart); }
.measure i { display: block; min-width: 3px; } .measure .a { flex: 209; background: var(--ink); } .measure .b { flex: 3; background: var(--live); } .measure .c { flex: 2; background: var(--mark); }
.counts { display: grid; grid-template-columns: repeat(4, 1fr); gap: var(--group); }
.counts b { display: block; font: var(--heads) 2.5rem/1 var(--display); letter-spacing: var(--tight); }
.counts span { font: var(--meta); color: var(--soft); display: flex; align-items: center; gap: var(--close); margin-top: var(--close); }
.counts span::before { content: ""; width: .75rem; height: .75rem; border-radius: 3px; background: var(--k); box-shadow: inset 0 0 0 1px var(--edge); }
.lead { color: var(--soft); max-width: 40rem; margin: 0 0 var(--part); }

.pairshots { display: grid; grid-template-columns: 1fr 1fr; gap: var(--part); margin: var(--section) 0 var(--section); }
.three { display: grid; grid-template-columns: repeat(3, 1fr); gap: var(--group); }
.three div { border-top: 2px solid var(--ink); padding-top: var(--apart); }
.three b { font: var(--heading); display: block; margin-bottom: var(--close); } .three p { margin: 0; color: var(--soft); font: var(--meta); }
code { font: .875em ui-monospace, monospace; }
footer { border-top: var(--hair) solid var(--line); padding: var(--part) 0 var(--section); color: var(--soft); font: var(--meta); display: flex; flex-wrap: wrap; gap: var(--close) var(--group); justify-content: space-between; }
footer a { margin-right: var(--apart); }

@media (max-width: 64rem) {
  .hero, .step, .step.flip, .rule .wrap { grid-template-columns: minmax(0, 1fr); gap: var(--part); }
  .step.flip .shot { order: 2; }
  .pair { width: 100%; height: auto; display: flex; justify-content: center; } .pair .window { display: none; } .pair .device { position: relative; zoom: .78; }
  .three, .pairshots { grid-template-columns: 1fr; } .counts { grid-template-columns: 1fr 1fr; }
  .bar nav a:not(:last-child) { display: none; }
  section.part { padding: 4rem 0; }
}
@media (max-width: 26rem) { .step .device, .pair .device { zoom: .68; } }

/* The app's own parts, as the app draws them. Copied from design/index.html; do not edit here. */
""" + app_css + pen_css + marked + "\n"


def step(n, kicker, title, body, phone, flip=False):
    words = f'<div><span class="num">{n}</span><p class="kicker">{kicker}</p><h2 id="{title.lower()}">{title}</h2>{body}</div>'
    shot = f'<div class="shot">{device(phone)}</div>'
    return f'<section class="part{" tint" if flip else ""}"><div class="wrap step{" flip" if flip else ""}">{shot + words if flip else words + shot}</div></section>\n'


def window(name, alt, width=1120, height=760):
    return (f'<picture class="window"><source srcset="{name}-dark.png" media="(prefers-color-scheme: dark)">'
            f'<img src="{name}.png" width="{width}" height="{height}" alt="{alt}"></picture>')


BIRD = '<svg width="26" height="26" viewBox="0 0 26 26" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 9c3-4 8-4 10 0 3 5 7 6 11 5-2 4-7 6-12 4-3-1-5-3-6-6z"/><path d="M12 18l-1 5M15 18l1 5"/><circle cx="7.300" cy="9.300" r=".6" fill="currentColor"/></svg>'

html = f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Erle: say it, and it is written in your words</title>
<meta name="description" content="Erle turns what you say on a walk into writing that sounds like you. Every word that lands is one you said. An editor suggests; you decide. Open source, on your own machines.">
<link rel="canonical" href="https://erle.michelli.no/">
<meta name="theme-color" content="#F5F6F3" media="(prefers-color-scheme: light)">
<meta name="theme-color" content="#12161E" media="(prefers-color-scheme: dark)">
<link rel="stylesheet" href="tokens.css">
<link rel="stylesheet" href="style.css">
</head>
<body>
{symbols}
<header class="wrap bar">
  <a class="brand" href="./">{BIRD}Erle</a>
  <nav><a href="#speak">Speak</a><a href="#order">Order</a><a href="#edit">Edit</a><a href="#laptop">On the laptop</a><a href="https://github.com/mmichelli/erle">Source</a></nav>
</header>

<main>
<section class="wrap hero">
  <div>
    <h1>Say it. It is written in your&nbsp;words.</h1>
    <p class="lede"><b>Keep your own phrasing.</b> Erle turns what you say on a walk into writing that sounds like you. Every word that lands is one you said.</p>
    <p class="state">Being built in the open. It runs from the source today.</p>
  </div>
  <div class="pair">
    {window("linux-app", "Erle on a laptop, showing the same board paper as the phone.")}
    {device(P['quiet'])}
  </div>
</section>

<section class="part rule"><div class="wrap">
  <div>
    <p class="kicker">Don’t sound like a meat proxy</p>
    <h2>No word lands that you did not say.</h2>
    <p>Erle may take words out, and put in a capital and a full stop. It may not put a word in. A program checks this each time you speak, with no model in it, and what fails the check is thrown away.</p>
  </div>
  <div class="proof">
    <div class="said"><small>Heard</small><s>um</s> so the <s>the</s> lira dropped twenty per cent in march and we ate all of it</div>
    <div><small>Written</small>So the lira dropped twenty per cent in March and we ate all of it.</div>
    <div class="no"><small>Thrown away. You never said “depreciated” or “impacting margins”.</small>The lira <mark>depreciated significantly</mark> in March, <mark>impacting margins</mark>.</div>
  </div>
</div></section>

{step(1, 'Get thoughts out of your head', 'Speak', '<p>Press once and talk, with the phone in your pocket. Erle waits while you finish a thought, then writes it down as you said it.</p><p>It works in other apps too: speak into the field you are in, and the words are typed on your laptop.</p>', P['speak'])}
{step(2, 'Structure a project', 'Order', '<p>Afterwards, everything you said is a list. Bracket a few lines and they are a section. Write a word beside them and that is the heading. Strike a line and it is left out, not lost.</p><p>With a pen or a finger. The order is yours.</p>', P['order'], True)}
{step(3, 'Sound like yourself', 'Edit', '<p>An editor reads what you wrote, as in publishing. It marks a slip, asks a question, offers another word or another order.</p><p>You answer each one. “Stet” leaves it as you said it. Nothing changes until you say so.</p>', P['edit'])}

<section class="part tint"><div class="wrap">
  <p class="kicker">The measure</p>
  <h2>Whose words are these?</h2>
  <p class="lead">When a document is done, Erle counts where its words came from. The last number is always nought.</p>
  <div class="measure" role="img" aria-label="Of 214 words, 209 were said, 3 written by hand, 2 suggested by the editor and accepted, none from anyone else."><i class="a"></i><i class="b"></i><i class="c"></i></div>
  <div class="counts">
    <div><b>209</b><span style="--k: var(--ink)">said by you</span></div>
    <div><b>3</b><span style="--k: var(--live)">written by your hand</span></div>
    <div><b>2</b><span style="--k: var(--mark)">the editor’s, accepted by you</span></div>
    <div><b>0</b><span style="--k: transparent">anyone else’s</span></div>
  </div>
</div></section>

<section class="part"><div class="wrap">
  <p class="kicker">At the desk</p>
  <h2 id="laptop">The same document, with a keyboard</h2>
  <p class="lead">On the laptop Erle is a native app over the same folder. What you said on the walk is already there. Move a part, make it a heading, write a line by hand. Spelling and grammar are checked on your own machine and offered one at a time, and “Keep mine” is always one of the answers.</p>
  <figure>{window("linux-app", "Erle on a laptop: documents on the left, a board paper in the middle with one misspelled word underlined, and under it three spellings to choose from beside a button that says Keep mine.")}</figure>
  <div class="pairshots">
    <figure>{window("linux-app-order", "The same document with each part on one line, for putting it in order.")}<figcaption>Order: each part on one line.</figcaption></figure>
    <figure>{window("linux-app-actions", "A bar listing what Erle can do, each with its keys.")}<figcaption>Everything by name, with its keys.</figcaption></figure>
  </div>
  <div class="three">
    <div><b>Keys you already know</b><p>Choose VS Code’s, Vim’s or Emacs’s. Cutting a part is Ctrl+Shift+K, <code>dd</code> or C-k.</p></div>
    <div><b>One copy</b><p>A document is one note in your folder. The phone speaks into it and the laptop shows it within two seconds. There is nothing to sync.</p></div>
    <div><b>Yours to shape</b><p>The kinds of document, your spellings and your brief to the editor are notes too. You can change them, and so can an assistant you allow. It cannot write into a document.</p></div>
  </div>
</div></section>

<section class="part tint"><div class="wrap">
  <h2>Yours, on your machines</h2>
  <div class="three">
    <div><b>A folder of notes</b><p>Every document is a plain Markdown note in a folder you choose. It opens in Obsidian, or anything else, and what you change there is kept as yours.</p></div>
    <div><b>Your laptop does the work</b><p>The phone is a microphone and a screen. Hearing, writing and checking happen on your own laptop.</p></div>
    <div><b>Asked, not assumed</b><p>The editor is a large model elsewhere. It is off until you turn it on, and sees a document only when you ask it to read one.</p></div>
  </div>
</div></section>
</main>

<footer class="wrap">
  <span>Erle is Norwegian for wagtail, the small bird that walks along the path beside you.</span>
  <span><a href="https://elg.michelli.no/">Elg</a><a href="https://ravn.michelli.no/">Ravn</a><a href="https://svale.michelli.no/">Svale</a><a href="https://github.com/mmichelli/erle">Source</a></span>
  <span>Open source, under the MIT licence. No cookies and no tracking on this site.</span>
</footer>
</body>
</html>
"""
(ROOT / "site/style.css").write_text(css)
(ROOT / "site/index.html").write_text(html)
print("site/index.html", len(html), "site/style.css", len(css))
