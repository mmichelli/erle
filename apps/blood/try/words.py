#!/usr/bin/env python3
"""words.py [FOLDER]: every text that Erle's window and the phone's page show has a Norwegian line.

Penpal's editor has the same for its own texts (`tests/words.py` there). A text is shown through `erle.t(…, "English")`
or `mix.t(…, "English")`, and needs a line in `erle/norsk.blood` or in the editor's `mix/norsk.blood`. So does a sentence that
the plug says. A text that looks like something to read and goes through neither must be named below, with the reason.
And no line of Erle's may be left over, or say again what the editor's table says. FOLDER is another apps/blood to look at.
"""
import os, re, sys

root = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
LIT = r'"((?:[^"\\]|\\.)*)"'
wrong = []


def read(path):
    with open(os.path.join(root, path), encoding="utf-8") as file:
        return file.read()


def table(path):
    lines = re.findall(r"^\s*" + LIT + r"\s*=>\s*" + LIT + r"\s*$", read(path), re.M)
    for english, norsk in lines:
        if sorted(re.findall(r"\{(\w+)\}", english)) != sorted(re.findall(r"\{(\w+)\}", norsk)):
            wrong.append(f"{path}: other names in braces: {english}")
    return dict(lines)


def code_of(path):
    """The code without its tests and its comments."""
    out, inside = [], False
    for line in read(path).split("\n"):
        inside = inside or line.startswith('test "')
        if not inside and not line.strip().startswith("//"):
            out.append(line)
        if inside and line.startswith("}"):
            inside = False
    return "\n".join(out)


def blood(folder):
    names = sorted(os.listdir(os.path.join(root, folder)))
    return [f"{folder}/{n}" for n in names if n.endswith(".blood") and not n.endswith("_tests.blood") and n != "package.blood"]


own, theirs = table("erle/norsk.blood"), table("penpal-editor/mix/norsk.blood")
# What a language calls itself, and a line for whoever reads what the program prints.
STAYS = {"English", "Norsk", "Erle's desk did not answer: what was typed since the last pause may not be in the note."}
# Shown through a variable: the constant, or the answer of a function, is given to `erle.t` where it is shown.
PASSED = {
    "window/main.blood": {"NO_DESK", "KEEPING"}, "window/note.blood": {"NOT_SENT"}, "window/speak.blood": {"LISTENING", "WRITING_DOWN"},
    "web/page/page.blood": {"GONE", "NOT_HERE"}, "web/page/own.blood": {"Written down on this phone", "Written down on your laptop"},
}
# Keys, drawings, kinds of clipboard, places in the system.
CODE = re.compile(r"^(Search|Key\$\{.*|(Ctrl|Shift|Alt|Esc)\b.*|Key[A-Z]|LocaleName|Tab|Enter|Escape|Backspace|Delete|Insert|Space|Home|End|Page(Up|Down)|Arrow\w+|F\d+|Period|[A-Z]|STRING|TEXT|UTF8_STRING|HKCU.*|AppsUseLightTheme|M[\d ].*)$")

used = set()
for path in blood("window") + blood("web/page"):
    code, given = code_of(path), set()
    for m in re.finditer(r"\bt\([\w.]+, " + LIT + r"\)", code):
        used.add(m.group(1))
        given.add(m.start(1))
    for m in re.finditer(r"\bt_as\([\w.]+, " + LIT + ", " + LIT + r"\)", code):
        used.add(f"{m.group(1)} ({m.group(2)})")
        given.update((m.start(1), m.start(2)))
    passed = PASSED.get(path, set())
    for m in re.finditer(r"const (\w+): str = " + LIT, code):
        if m.group(1) in passed:
            used.add(m.group(2))
            given.add(m.start(2))
    for m in re.finditer(LIT, code):
        text = m.group(1)
        if text in passed:
            used.add(text)
        elif m.start(1) not in given and text not in STAYS and not CODE.match(text) and re.match(r"^[A-ZÆØÅ][a-zæøå’' ]", text):
            wrong.append(f"{path}: shown in English only: {text[:70]}")
# What the plug says itself. "Are you sure?" is asked of an English word, and stays English.
for path in ("penpal-editor/plug/seam.blood", "penpal-editor/plug/notes.blood"):
    for m in re.finditer(r"const \w+: str = " + LIT, code_of(path)):
        if re.match(r"^[A-Z][a-z' ]", m.group(1)):
            used.add(m.group(1))

wrong += [f"no Norwegian line: {text}" for text in sorted(used) if text not in own and text not in theirs]
wrong += [f"a line nobody uses: {text}" for text in sorted(own) if text not in used]
wrong += [f"the editor's own table has it: {text}" for text in sorted(own) if text in theirs]
for one in wrong:
    print(one)
print(f"words.py: {len(own)} lines of Erle's own, {len(used)} texts shown, {len(wrong)} wrong")
sys.exit(1 if wrong else 0)
