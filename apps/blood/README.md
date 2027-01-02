# Erle's editor in Blood

`erle-note Plan` opens one note in a window that Blood draws itself. The editor is Penpal's. It has a repository of
its own, [penpal-editor](https://github.com/mmichelli/penpal-editor), and `get-editor.sh` brings it into
`penpal-editor/` (not in git) at the one version written there. Nothing here is used by Erle yet. `docs/blood.md` says what it has to
do before it is.

The window has no notes folder, no key and no connection. It asks Erle's desk, a program of its own, one line
at a time over its stdin and stdout. The lines are in `spec/desk-lines.txt`. The real desk is `erle-desk`
(`crates/desk`), and `ERLE_NOTE_DESK` says where it is. `try/window-desk-test.sh` runs the window with it and with
the real service on a folder of its own (`crates/desk/examples/stand-in-service.rs`: the world of the desk's own
tests, with a recogniser and an AI editor that are stand-ins). The other tests use the editor's own `try/desk-stand-in.py`, which
answers the same lines from a folder, needs no service and can be slow.

## What is where

- `get-editor.sh`: one line `rev=`, the version of the editor. It uses a clone beside Erle's repository when there is
  one, or `PENPAL_EDITOR`, and else fetches it. A newer editor: change the line, run `scripts/blood.sh test`.
- `penpal-editor/mix`, `penpal-editor/checker`: what the editor knows and decides, and the short list of rules. Nothing
  in `penpal-editor/` is changed here: what Erle needs and it lacks is written beside it, or asked for there.
- `penpal-editor/plug`: the seam, and the only place that decides anything about the note. It was written here as
  `erle/`. It reaches nothing: it is told what happened and gives orders.
  - `seam.blood`: the window's end of the seam. The note (it hands after a pause, takes the answer, shows news
    only when nothing is unhanded, and hands again to a desk that was killed: the rule is `spec/Window.tla`'s,
    with the same names), speaking at the caret, the AI editor that only offers, what is kept, and one thing
    open at a time.
  - `checking.blood`: for a screen with no checker of its own. What Penpal's editor asks its checker becomes
    Erle's lines (`check`, `turn`, `others`, `names`), and the answers become what the editor reads. The phone's
    page uses it; the window has its checker beside it.
  - `lines.blood`: the lines as they are written and read. `text.blood`: where two texts differ, and the
    paragraph the caret is in.
  - `world_tests.blood`: a small world around the seam, with a desk that is slow, away, answers late or is
    killed, a service that is away, ears that stop, and somebody writing elsewhere.
  - `promises_tests.blood`: Erle's promises, tried in every state of that world with Blood's `verify`. B1
    `WrittenIsKept` and `InTheEnd`, B2 `NobodyOverwritten`, B3 `SaidIsKept`, `HeardOnce`, `SaidWhereAsked` and
    `InTheEnd`, B5, B6 and B7. Each has a twin, "would notice …", that breaks the window or the world on
    purpose (`Fault` in `world_tests.blood`), and the promise has to fail then.
- `erle/`: Erle's own, beside the editor.
  - `norsk.blood`: the Norwegian for what Erle says itself. `erle.t` asks this table first and then the editor's.
  - `language.blood`: which language the editor speaks and which the note is in, kept at the desk.
- `window/`: the program.
  - `main.blood`: starts the desk and the checker, carries the lines both ways, and never waits for either.
    What the desk is to be told waits in the window until the desk takes it.
  - `note.blood`: obeys the seam's orders. The desk's text comes on the page where it differs, the caret stays
    with its words, and Undo takes it back. A note keeps the line ends it came with. Until the note's text has
    come the first time, keys are kept and not shown: an empty page is not the note, and nothing on it is
    handed. When the text comes they are put in at the caret, in the order typed. A note opens with the caret
    at its start.
  - `note_tests.blood`: the same promises on the window itself, against a toy desk.
  - `desk.blood`, `look.blood`, `panels.blood`, `grid.blood`: still Erle's copies of Penpal's window, without its list
    of texts and without its files, brought up to the version in `get-editor.sh` by hand. One window is one note.
    The parts that are the same in both (`ask`, `box`, `help`, `rows`, `side`) are taken from `penpal-editor/window`.
- `web/`: the same editor as one web page, for the phone: see [web/README.md](web/README.md).
- `try/`: what tries the real program. `words.py`, which fails when a text Erle shows has no Norwegian; `hidden.sh`, a desktop nobody sees (sway without a
  screen, a home of its own, never the NVIDIA card); `window-test.sh`; `speed.sh`; `key-to-frame.py`, which
  reads a `WAYLAND_DEBUG=1` log and says how long each key took to become a frame; `screen-reader.py`, which
  lists what a screen reader can see. The stand-in for the desk, and what holds it to the lines, are in
  `penpal-editor/try`.

Speaking into the note: Ctrl+Shift+Space or the button with the microphone in the bar (`window/speak.blood`).
While it listens the corner says so, with a line as long as it is loud.

The notes: Ctrl+P or the button at the left of the bar opens the list (`window/notes.blood`, `plug/notes.blood`).
What is typed finds a note by its name or by what is in it, Enter goes to the first, and a name that no note has
can be made. The window goes there when the desk has all that was typed in the note it leaves.

Not there yet: a key, a menu entry and a card for the AI editor (the seam has them, the window does not show
them), B8 and B9.

The window has no file of its own. What Penpal's editor keeps in the browser, the desk keeps here
(`window/kept.blood`, `plug/taught.blood`): the writer's own words and what they left alone are with the person,
the changes in a note are with the note, how the page looks is five numbers among the settings, the same five as
on the phone, and two languages (`erle/language.blood`). The editor's own copy of the text lasts as long as the window.

## Build and test

Nothing is fetched but the editor, and not that where a clone of it is beside Erle. Blood 0.0.25, its `pkg` folder and wgpu-native 29.0.1.1 have to be on the machine.

    scripts/blood.sh test      # all of it: mix, plug, erle, window, and the real window on the hidden desktop
    scripts/blood.sh speed     # B4: every key a frame within 50 ms
    scripts/blood.sh build     # ~/.cache/erle-blood-target/bin/erle-note

`BLOOD`, `KIT` and `WGPU` say where the three are, if not where `scripts/blood.sh` looks. One part alone:

    BLOOD=~/.cache/easy-to-mix-up-blood/v/blood \
    KIT=~/.local/share/penpal-dev/blood-0.0.25/pkg \
    WGPU=~/.local/share/penpal-dev/wgpu-29.0.1.1 ./build.sh test plug -k NobodyOverwritten

The checker, the fonts and the rules are not built here. They are taken from a built Penpal:

    P=~/code/easy-to-mix-up/app/out/penpal
    ERLE_NOTE_SHARE=$P/share/penpal ERLE_NOTE_CHECKER=$P/bin/penpal-checker \
    ERLE_NOTE_DESK=$PWD/penpal-editor/try/desk-stand-in.py ERLE_DESK_FOLDER=/tmp/some-notes \
    ~/.cache/erle-blood-target/bin/erle-note Plan

`ERLE_DESK_SLOW=2` makes the stand-in take two seconds for every answer about a note.

## What the real window is put through

`try/window-test.sh`: a note is opened and typed in at once, before the desk has answered; the window is killed with SIGKILL in the middle of a word;
it is opened again while another program writes in the note; the desk is killed with SIGKILL; the program is
told to end before any pause. After each the folder is read. Then the program's own output and the lines to the
desk are searched for the words that were typed, and the window's home for any file of its own.

`try/window-desk-test.sh` does the same with the real desk and the real service, and more: the service is away
and back, the note is spoken into (the recogniser of the tests hears one sentence), and the desk is killed while
the microphone is open.

Every run of `wtype` is a new keyboard to sway, and sway can hand a program the first key of a new keyboard as
already down, without a press. No program types such a key. So `keys` in `try/hidden.sh` sends a key that
means nothing first. `ERLE_DESK_TRACE=file` makes the stand-in write down every line both ways with the time,
and `NOTE_DEBUG=1` makes the window write down what it gets from the desktop: together they say what happened.

`try/window-desk-test.sh`: the same with `erle-desk` and the service. The phone writes in the note while it is open;
the desk is killed; the service goes away, what is typed then is kept by the desk, the window and the desk are killed,
and when all are back the folder has it and the desk keeps nothing. The window lets the desk end by itself when it
closes (three seconds at most): what the desk answered for is on its disk, and in the folder only when it is sent.

`try/speed.sh`: a note of 20,000 letters, a key every 40 ms, while the desk takes 2 s for an answer, then hangs,
then is killed and started again. It fails if a key took more than 50 ms to become a frame, or if a word that
was typed is not in the note afterwards.
