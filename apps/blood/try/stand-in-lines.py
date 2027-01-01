#!/usr/bin/env python3
# stand-in-lines.py LINES FOLDER: holds the stand-in to spec/desk-lines.txt, the file the real desk is tried against, for the
# cases that need nothing behind the desk. So the window is tried against the lines as they really are.
import json, os, shutil, subprocess, sys

CASES = [
    "an answer carries the id of its question", "one note", "a name that is taken", "what was typed",
    "the same once sent twice", "no AI editor", "text size and the like, and never a note's words", "a line that is no question",
    "the writer's own words", "what was chosen to be left alone", "the changes in a note",
]
lines, root = sys.argv[1], sys.argv[2]
here = os.path.dirname(os.path.abspath(__file__))

def same(want, got):
    if want == "*": return True
    if isinstance(want, dict): return isinstance(got, dict) and want.keys() == got.keys() and all(same(want[k], got[k]) for k in want)
    if isinstance(want, list): return isinstance(got, list) and len(want) == len(got) and all(same(a, b) for a, b in zip(want, got))
    return want == got

class Desk:
    def __init__(self, folder):
        self.folder = folder
        self.start()
    def start(self):
        self.child = subprocess.Popen([sys.executable, os.path.join(here, "desk-stand-in.py")], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env={**os.environ, "ERLE_DESK_FOLDER": self.folder, "ERLE_DESK_SLOW": "0", "ERLE_DESK_LOG": ""})
    def kill(self):
        self.child.kill(); self.child.wait()
    def ask(self, q):
        given = "id" in q
        if not given: q = {"id": 7, **q}
        self.child.stdin.write(json.dumps(q) + "\n"); self.child.stdin.flush()
        a = json.loads(self.child.stdout.readline())
        if not given: assert a.pop("id") == 7, a
        return a

def file_of(folder, name): return os.path.join(folder, name + ".md")

wrong, tried, found, desk, folder, last, on = 0, 0, set(), None, None, None, False
for n, line in enumerate(open(lines, encoding="utf-8"), 1):
    line = line.rstrip("\n")
    if not line or line.startswith("#"): continue
    word, _, rest = line.partition(" ")
    if word == "case":
        if desk: desk.kill(); desk = None
        on = rest in CASES
        if on:
            found.add(rest)
            folder = os.path.join(root, f"case-{n}"); shutil.rmtree(folder, ignore_errors=True); os.makedirs(folder)
            desk = Desk(folder)
        continue
    if not on: continue
    if word == "note":
        # A name may have spaces in it: the text is the JSON string at the end.
        at = rest.index(' "'); name, text = rest[:at], json.loads(rest[at + 1:])
        os.makedirs(os.path.dirname(file_of(folder, name)), exist_ok=True)
        open(file_of(folder, name), "w", encoding="utf-8", newline="").write(text)
    elif word == "gone": os.remove(file_of(folder, rest))
    elif word == "world":
        if rest == "desk again": desk.kill(); desk.start()
        # It has no service behind it: one that is away is the same to it.
        elif rest not in ("editor away", "service away", "service back"): sys.exit(f"line {n}: the stand-in has no '{rest}'")
    elif word == "ask": last = desk.ask(json.loads(rest))
    elif word == "answer":
        tried += 1
        if not same(json.loads(rest), last): wrong += 1; print(f"  WRONG line {n}: wanted {rest}\n        and got {json.dumps(last)}")
    elif word == "reads":
        at = rest.index(' "'); name, text = rest[:at], json.loads(rest[at + 1:])
        tried += 1
        got = open(file_of(folder, name), encoding="utf-8", newline="").read()
        if got != text: wrong += 1; print(f"  WRONG line {n}: {name} reads {got!r}")
if desk: desk.kill()
for name in CASES:
    if name not in found: wrong += 1; print(f"  WRONG there is no case '{name}' in {lines} any more")
print(f"the stand-in against {os.path.basename(lines)}: {len(found)} cases, {tried} answers, {wrong} wrong")
sys.exit(1 if wrong else 0)
