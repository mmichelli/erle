"""Nothing at the foot of the page stands on anything else, and all of it is on the screen.

    python3 apart.py PORT [what the state is called]

It asks the page itself for the rectangles of all that is fixed at the foot or laid over the text (the button for
speaking and its line, the bar with what was found, what the page says, the note for other words, the state, the
sheets and the cards) and fails when two of them meet or one of them is cut by the edge of what is seen. While Erle's
button is not there, it also fails when Penpal's bar, message or note is not exactly in the middle, where Penpal has it.
Run it in every state that can be reached: keyboard up and down, while it listens, when it says something.
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from page import Page

PARTS = ['#say', '#ask', '#checks', '#toast', '#near', '#state', '#review', '.help', '.panel', '.find', '#tools']
SEEN = """(() => {
  const seen = window.visualViewport, out = [];
  for (const name of %s) for (const one of document.querySelectorAll(name)) {
    const r = one.getBoundingClientRect(), look = getComputedStyle(one);
    if (!r.width || !r.height || look.visibility === 'hidden' || look.display === 'none') continue;
    out.push([name, r.left, r.top, r.right, r.bottom, look.position]);
  }
  return JSON.stringify({ width: seen.width, height: seen.height, parts: out });
})()""" % json.dumps(PARTS)


def faults(seen):
    out = []
    parts = seen['parts']
    # Erle's button is not there: what Penpal has at the foot stands exactly where Penpal has it, in the middle.
    if not any(p[0] == '#say' for p in parts):
        for name, left, _, right, _, how in parts:
            if name in ('#checks', '#toast', '#near') and how == 'fixed' and abs((left + right) / 2 - seen['width'] / 2) > 0.75:
                out.append(f'{name} is not in the middle without the button: {left:.1f} to {right:.1f} in {seen["width"]:.0f}')
    for i, (a, al, at, ar, ab, _) in enumerate(parts):
        if al < -0.5 or at < -0.5 or ar > seen['width'] + 0.5 or ab > seen['height'] + 0.5:
            out.append(f'{a} is cut by the edge: {al:.0f} {at:.0f} {ar:.0f} {ab:.0f} in {seen["width"]:.0f} x {seen["height"]:.0f}')
        for b, bl, bt, br, bb, _ in parts[i + 1:]:
            if al < br - 0.5 and bl < ar - 0.5 and at < bb - 0.5 and bt < ab - 0.5:
                out.append(f'{a} ({al:.0f} {at:.0f} {ar:.0f} {ab:.0f}) stands on {b} ({bl:.0f} {bt:.0f} {br:.0f} {bb:.0f})')
    return out


if __name__ == '__main__':
    seen = json.loads(Page(int(sys.argv[1])).js(SEEN))
    state = ' '.join(sys.argv[2:])
    there = ', '.join(p[0] for p in seen['parts'])
    wrong = faults(seen)
    for one in wrong: print(f'FAULT {state}: {one}')
    if wrong: sys.exit(1)
    print(f'ok {state}: {seen["width"]:.0f} x {seen["height"]:.0f}; {there}')
