#!/usr/bin/env python3
# desk-stand-in.py: answers the window's lines from a folder, as `erle-desk` does (spec/desk-lines.txt), but with nothing
# behind it: no service, no key and no ears. What is said is "not heard yet", and the AI editor is off. It is for trying the
# window with a desk that is slow, hangs or is killed, and for nothing else. `stand-in-lines.py` holds it to the same file
# of lines as the real desk, for the lines it can answer. One thing it does that the real one does not: it answers a
# `write` with the note as the folder has it, with what somebody else wrote meanwhile. The real desk says that at the next `read`.
#   ERLE_DESK_FOLDER  where the notes are: NAME.md
#   ERLE_DESK_SLOW    seconds it waits before it answers a line about a note (default 0)
#   ERLE_DESK_LOG     a file that gets every line it was asked, as it came
#   ERLE_DESK_TRACE   a file that gets every line both ways, with the time of day: for finding out what went wrong
import json, os, sys, time

folder = os.environ["ERLE_DESK_FOLDER"]
slow = float(os.environ.get("ERLE_DESK_SLOW", "0"))
log = os.environ.get("ERLE_DESK_LOG")
trace = os.environ.get("ERLE_DESK_TRACE")

def traced(way, line):
    if not trace: return
    now = time.time()
    with open(trace, "a", encoding="utf-8") as f: f.write(f"{time.strftime('%H:%M:%S', time.localtime(now))}.{int(now % 1 * 1000000):06d} {way} {line.rstrip()}\n")
state = os.path.join(folder, ".desk")
os.makedirs(state, exist_ok=True)

listening = False

def path_of(name):
    if not name or name.startswith("/") or ".." in name.split("/") or name.startswith("."): return None
    return os.path.join(folder, name + ".md")

def read(path):
    try:
        with open(path, encoding="utf-8", newline="") as f: return f.read()
    except FileNotFoundError: return None

def put(path, text):
    """Whole or not at all: beside it first, then in its place."""
    os.makedirs(os.path.dirname(path), exist_ok=True)
    beside = path + ".new"
    with open(beside, "w", encoding="utf-8", newline="") as f:
        f.write(text); f.flush(); os.fsync(f.fileno())
    os.replace(beside, path)

def stamp(path):
    try: s = os.stat(path); return f"{s.st_mtime_ns} {s.st_size}"
    except FileNotFoundError: return ""

def merge(was, mine, theirs):
    """What was changed from `was` to `mine`, done to `theirs`, a line at a time. Enough for a test: the real desk has merge.rs."""
    if theirs == was: return mine
    old, new, out = was.split("\n"), mine.split("\n"), theirs.split("\n")
    kept = list(new)
    for line in old:
        if line in kept: kept.remove(line)
        elif line in out: out.remove(line)
    spare = list(old)
    for i, line in enumerate(new):
        if line in spare: spare.remove(line); continue
        at = out.index(new[i - 1]) + 1 if i and new[i - 1] in out else (0 if i == 0 else len(out))
        out.insert(at, line)
    return "\n".join(out)

def done_names():
    return set((read(os.path.join(state, "once")) or "").split())

def answer(q):
    if "read" in q or "write" in q or "new" in q or "back" in q:
        if slow: time.sleep(slow)
    if "read" in q:
        path = path_of(q["read"])
        if not path: return {"error": "name", "say": "That is no name for a note"}
        text = read(path)
        if text is None:
            kept = json.loads(read(os.path.join(state, "changes")) or "{}")
            if kept.pop(q["read"], None) is not None: put(os.path.join(state, "changes"), json.dumps(kept, ensure_ascii=False))
            return {"error": "not there", "say": "It's no longer there"}
        return {"name": q["read"], "text": text, "stamp": stamp(path)}
    if "write" in q:
        path = path_of(q["write"])
        once = q.get("once", "")
        if not path: return {"error": "name", "say": "That is no name for a note"}
        if not (8 <= len(once) <= 64 and all(c.isascii() and (c.isalnum() or c == "-") for c in once)): return {"error": "once", "say": "It has no name of its own"}
        if once in done_names(): return {"text": read(path) or "", "stamp": stamp(path), "already": True}
        text = merge(q.get("was", ""), q.get("now", ""), read(path) or "")
        put(path, text)
        with open(os.path.join(state, "once"), "a") as f: f.write(once + "\n"); f.flush(); os.fsync(f.fileno())
        return {"text": text, "stamp": stamp(path)}
    if "new" in q:
        path = path_of(q["new"])
        if not path: return {"error": "name", "say": "That is no name for a note"}
        if read(path) is not None: return {"taken": True}
        put(path, "")
        return {"name": q["new"], "text": "", "stamp": stamp(path)}
    if "notes" in q:
        names = sorted(os.path.relpath(os.path.join(d, f), folder)[:-3] for d, _, fs in os.walk(folder) for f in fs if f.endswith(".md") and not os.path.relpath(d, folder).startswith(".d"))
        return {"notes": [{"name": n, "changed": stamp(path_of(n))} for n in names], "templates": []}
    if "find" in q:
        return {"found": []}
    if "hear" in q:
        global listening
        if q["hear"] == "start":
            if listening: return {"error": "listening", "say": "It is listening already"}
            listening = True
            return {"level": 0.3}
        if not listening: return {"error": "not listening", "say": "It is not listening"}
        listening = False
        return {"later": True}
    if "ask" in q:
        return {"none": "no editor", "say": "The AI editor is off"}
    for key, letters, word in (("words", 40, True), ("left", 400, False)):
        if key in q:
            how, file = q[key] if isinstance(q[key], dict) else {}, os.path.join(state, key)
            have = [line for line in (read(file) or "").split("\n") if line]
            entry = how.get("add", how.get("drop"))
            if "add" in how:
                bad = not isinstance(entry, str) or not 1 <= len(entry) <= letters or entry != entry.strip() or any(ord(c) < 32 or (word and c.isspace()) for c in entry)
                if bad: return {"error": "not kept", "say": "Couldn't keep that on this computer"}
                if entry not in have: have.append(entry)
            elif "drop" in how: have = [one for one in have if one != entry]
            if entry is not None: put(file, "".join(one + "\n" for one in have))
            return {key: have}
    if "changed" in q or "changes" in q:
        name = q.get("changed", q.get("changes"))
        if not isinstance(name, str) or not path_of(name): return {"error": "name", "say": "That name won't work"}
        file = os.path.join(state, "changes")
        kept = json.loads(read(file) or "{}")
        if "changed" not in q: return {"changes": kept.get(name, [])}
        new = q.get("changes")
        is_one = lambda c: isinstance(c, dict) and set(c) == {"start", "was", "now", "own"} and type(c["start"]) is int and c["start"] >= 0 and isinstance(c["was"], str) and isinstance(c["now"], str) and type(c["own"]) is bool
        if not isinstance(new, list) or not all(is_one(c) for c in new): return {"error": "not kept", "say": "Couldn't keep that on this computer"}
        kept[name] = new[-200:]
        if not new: del kept[name]
        put(file, json.dumps(kept, ensure_ascii=False))
        return {}
    if "keep" in q:
        value = q.get("value")
        # A setting is short, and one line. A note's words are neither.
        if isinstance(value, str) and (len(value) > 40 or "\n" in value): return {"error": "not kept", "say": "That is no setting"}
        kept = json.loads(read(os.path.join(state, "kept")) or "{}")
        kept[q["keep"]] = q.get("value")
        put(os.path.join(state, "kept"), json.dumps(kept))
        return {}
    if "kept" in q:
        return {"value": json.loads(read(os.path.join(state, "kept")) or "{}").get(q["kept"])}
    if "check" in q:
        return {"found": [], "passives": []}
    return {}

for line in sys.stdin:
    if log:
        with open(log, "a", encoding="utf-8") as f: f.write(line)
    traced("asked", line)
    try: q = json.loads(line)
    except ValueError: continue
    a = answer(q)
    if "id" in q: a = {"id": q["id"], **a}
    traced("answered", json.dumps(a, ensure_ascii=False))
    sys.stdout.write(json.dumps(a, ensure_ascii=False) + "\n")
    sys.stdout.flush()
