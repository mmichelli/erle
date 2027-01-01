"""The two places of the foot row never share a column: the numbers in `site/desk.css`, for every width.

    python3 places.py

No browser is asked: this reads the rule as it is written and does the sums. It fails when the rule is changed so
that Penpal's place could reach into the button's, or when it no longer holds only while the button is there.
What a browser makes of the rule is `apart.py`'s to check, in the app.
"""
import os, re, sys

css = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'site', 'desk.css')).read()


def one(pattern):
    found = re.search(pattern, css)
    if not found: sys.exit(f'FAULT: desk.css no longer has {pattern}')
    return [float(x) for x in found.groups()]


say, = one(r'--say: (\d+)px')
edge, less = one(r'--say-place: calc\(var\(--say\) \+ 2 \* max\((\d+)px, env\(safe-area-inset-right\)\) - (\d+)px\)')
right, = one(r'#say \{[^}]*right: max\((\d+)px')
room, = one(r'#toast, [^{]*\{ left: calc\(50% - var\(--say-place\) / 2\); max-width: calc\(100vw - (\d+)px - var\(--say-place\)\)')
bar, = one(r'#checks \{ left: calc\(50% - var\(--say-place\) / 2\); max-width: calc\(100vw - (\d+)px - var\(--say-place\)\)')
state, = one(r'#state \{ max-width: min\(360px, 100vw - (\d+)px - var\(--say-place\)\)')
wrong = []
# Every rule that moves something of Penpal's holds only while the button is there.
for line in css.splitlines():
    if re.match(r'\s*(body|#toast|#state|#checks|#near|:root:not)', line) and 'var(--say-place)' in line and not all('body:has(#say)' in part for part in line.split('{')[0].split(',')):
        wrong.append(f'moves Penpal\'s also when the button is not there: {line.strip()[:70]}')
for inset in (0, 24, 48):
    margin = max(edge, inset)
    place = say + 2 * margin - less
    for width in range(240, 2001):
        button = width - max(right, inset) - say
        for name, least in (('the message and the note for other words', room), ('the bar', bar)):
            wide = width - least - place
            if width / 2 - place / 2 + wide / 2 > button: wrong.append(f'{name} can reach the button at {width} wide')
            if width / 2 - place / 2 - wide / 2 < 0: wrong.append(f'{name} can leave the screen at {width} wide')
        if 12 + min(360, width - state - place) > button: wrong.append(f'the small grey note can reach the button at {width} wide')
for fault in wrong[:10]: print('FAULT:', fault)
if wrong: sys.exit(1)
print('ok: the two places of the foot row never share a column, from 240 to 2000 wide')
