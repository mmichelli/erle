# A try: one note of Erle in Penpal's editor

`erle-note Boat.md` opens one note in a window that Blood draws itself. The editor is Penpal's, copied from
`easy-to-mix-up/app` at `e47cd5e`: `mix/` (what the editor knows and decides), `checker/` (the short list of
rules) and `native/window` (the window). Nothing here is used by Erle yet. It is here to find out whether the
laptop editor could be this one.

What was changed for Erle is in `window/`:

- `main.blood`: the program takes a note, and keeps no text of its own. Only how the page looks and the words
  somebody taught it are kept, in `ERLE_NOTE_STATE`.
- `files.blood`: the note is written after every pause (600 ms), when the window closes, and when the program is
  told to end. What another program wrote comes on the page within a second, and the caret stays where it was.
  Where both wrote, it asks, and until there is an answer nothing is written.
- `disk.blood`: a note is written whole or not at all (beside it first, then moved in its place, with the rights it had), and only if the
  file still reads as it was last seen.
- `desk.blood`, `look.blood`: Penpal's own list of texts is gone. One window is one note.
- `note_tests.blood`: the tests of all this.

Left out of the copy: lending a text to another program, fixing without a window, and what is only for Windows.

## Build

Nothing is fetched. Blood 0.0.25, its `pkg` folder and wgpu-native 29.0.1.1 have to be on the machine.

    BLOOD=~/.cache/easy-to-mix-up-blood/v/blood \
    KIT=~/.local/share/penpal-dev/blood-0.0.25/pkg \
    WGPU=~/.local/share/penpal-dev/wgpu-29.0.1.1 ./build.sh        # ~/.cache/erle-blood-target/bin/erle-note
    ... ./build.sh test                                            # the tests of the window

The checker, the fonts and the rules are not built here. They are taken from a built Penpal:

    P=~/code/easy-to-mix-up/app/out/penpal
    ERLE_NOTE_SHARE=$P/share/penpal ERLE_NOTE_CHECKER=$P/bin/penpal-checker \
    ERLE_NOTE_STATE=/tmp/erle-note-state ~/.cache/erle-blood-target/bin/erle-note ~/Notes/Boat.md

## Measuring

`try/key-to-frame.py` reads a `WAYLAND_DEBUG=1` log of the program and says how long each key took to become a
frame. `try/screen-reader.py` lists what a screen reader can see of the programs on a D-Bus session.
