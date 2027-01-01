# Erle's editor in Blood

`erle-note Plan` opens one note in a window that Blood draws itself. The editor is Penpal's, copied from
`easy-to-mix-up/app` at `e47cd5e`: `mix/` (what the editor knows and decides), `checker/` (the short list of
rules) and `native/window` (the window). Nothing here is used by Erle yet. `docs/blood.md` says what it has to
do before it is.

The window has no notes folder, no key and no connection. It asks Erle's desk, a program of its own, one line
at a time over its stdin and stdout. The lines are in `spec/desk-lines.txt`. The real desk is `erle-desk`
(`crates/desk`), and `ERLE_NOTE_DESK` says where it is. `try/window-desk-test.sh` runs the window with it and with
the real service on a folder of its own (`crates/desk/examples/stand-in-service.rs`: the world of the desk's own
tests, with a recogniser and an AI editor that are stand-ins). The other tests use `try/desk-stand-in.py`, which
answers the same lines from a folder, needs no service and can be slow.

## What is where

- `mix/`, `checker/`: Penpal's, as they are. Not changed here.
- `erle/`: Erle's own part, and the only place that decides anything about the note. It reaches nothing: it is
  told what happened and gives orders.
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
- `window/`: the program.
  - `main.blood`: starts the desk and the checker, carries the lines both ways, and never waits for either.
    What the desk is to be told waits in the window until the desk takes it.
  - `note.blood`: obeys the seam's orders. The desk's text comes on the page where it differs, the caret stays
    with its words, and Undo takes it back. A note keeps the line ends it came with. Until the note's text has
    come the first time, keys are kept and not shown: an empty page is not the note, and nothing on it is
    handed. When the text comes they are put in at the caret, in the order typed. A note opens with the caret
    at its start.
  - `note_tests.blood`: the same promises on the window itself, against a toy desk.
  - `desk.blood`, `look.blood`, `panels.blood`: Penpal's window, without its list of texts and without its
    files. One window is one note.
- `web/`: the same editor as one web page, for the phone: see [web/README.md](web/README.md).
- `try/`: what tries the real program. `desk-stand-in.py`, and `stand-in-lines.py`, which holds it to
  `spec/desk-lines.txt` for the lines that need nothing behind the desk; `hidden.sh`, a desktop nobody sees (sway without a
  screen, a home of its own, never the NVIDIA card); `window-test.sh`; `speed.sh`; `key-to-frame.py`, which
  reads a `WAYLAND_DEBUG=1` log and says how long each key took to become a frame; `screen-reader.py`, which
  lists what a screen reader can see.

Speaking into the note: Ctrl+Shift+Space or the button with the microphone in the bar (`window/speak.blood`).
While it listens the corner says so, with a line as long as it is loud.

The notes: Ctrl+P or the button at the left of the bar opens the list (`window/notes.blood`, `erle/notes.blood`).
What is typed finds a note by its name or by what is in it, Enter goes to the first, and a name that no note has
can be made. The window goes there when the desk has all that was typed in the note it leaves.

Not there yet: a key, a menu entry and a card for the AI editor (the seam has them, the window does not show
them), B8 and B9.

The window has no file of its own. What Penpal's editor keeps in the browser, the desk keeps here
(`window/kept.blood`, `erle/taught.blood`): the writer's own words and what they left alone are with the person,
the changes in a note are with the note, how the page looks is five numbers among the settings, the same five as
on the phone. The editor's own copy of the text lasts as long as the window.

## Build and test

Nothing is fetched. Blood 0.0.25, its `pkg` folder and wgpu-native 29.0.1.1 have to be on the machine.

    scripts/blood.sh test      # all of it: mix, erle, window, and the real window on the hidden desktop
    scripts/blood.sh speed     # B4: every key a frame within 50 ms
    scripts/blood.sh build     # ~/.cache/erle-blood-target/bin/erle-note

`BLOOD`, `KIT` and `WGPU` say where the three are, if not where `scripts/blood.sh` looks. One part alone:

    BLOOD=~/.cache/easy-to-mix-up-blood/v/blood \
    KIT=~/.local/share/penpal-dev/blood-0.0.25/pkg \
    WGPU=~/.local/share/penpal-dev/wgpu-29.0.1.1 ./build.sh test erle -k NobodyOverwritten

The checker, the fonts and the rules are not built here. They are taken from a built Penpal:

    P=~/code/easy-to-mix-up/app/out/penpal
    ERLE_NOTE_SHARE=$P/share/penpal ERLE_NOTE_CHECKER=$P/bin/penpal-checker \
    ERLE_NOTE_DESK=$PWD/try/desk-stand-in.py ERLE_DESK_FOLDER=/tmp/some-notes \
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
