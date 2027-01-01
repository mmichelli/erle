# Erle's screens in Blood

Erle had three editors: GTK on Linux and Windows, Kotlin on Android, Swift on the Mac. Penpal has a
fourth, in [Blood](https://github.com/anomalyco/blood), and it is the good one. Each new thing had
to be built four times, and Erle fell behind. From here on there is one editor, written once.

This says what is built, what it promises, and how each promise is tried. Nothing here is done
until its test is green.

## In short

- **One brain.** Penpal's editor (`mix`: the text, the marks, what happens, the history, why a word
  is wrong) is taken as it is, at one version, the way Penpal takes Erle's checker. Erle does not
  change it. What Erle needs and Penpal lacks is written beside it, in `apps/blood/erle`.
- **One seam.** The brain never reaches the computer. It gives small orders, and a desk obeys them.
  Erle's desk is one helper program that answers one line for each line it is asked.
- **Thin shells.** What a system starts itself stays in that system's language, and does nothing
  but pass lines on.

The two projects stay apart. Penpal has no network, no key and no model to ask. Erle has all three.

## What is Blood, and what is not

| Part | Written in | Why |
|---|---|---|
| The editor on Linux and Windows | Blood, in a window of its own | Blood's window kit draws every letter. No web page in it. |
| The page on Android | Blood, as a page in the app | As Penpal's app does it. There is no Blood window kit for Android yet. |
| The Mac app | Swift, as it is | Blood does not run there yet. It gets no new things until it does. |
| What Android starts itself: the microphone, the floating button and its hint, the keyboard, the widget, the tile, speech on the phone, the shelf that keeps and sends | Kotlin | Android takes these only as its own classes. |
| The checker, speech, the service, the notes folder | Rust | They have no screen. Penpal's checker is the same Rust. |

The old editors are taken out when the new one passes everything below on that system, and not before.

## The seam

The desk is a program, `erle-desk`, started by the window. On the phone the Kotlin side answers the
same lines. One line in, one line back, in JSON, as `erle-phone` already does. `spec/desk-lines.txt`
has an example of every line with its answer; the Rust side and the Kotlin side are both tried
against that one file, so they cannot drift apart.

| Asked | Answer | What it is for |
|---|---|---|
| `{"check": text}` `{"turn": …}` `{"others": …}` `{"learnt": …}` | as `erle-phone` answers today | The same checking everywhere |
| `{"notes": {}}` | `{"notes": [{"name", "changed"}], "templates": […]}` | The list. Asked again, only what changed |
| `{"find": words}` | `{"found": [{"name", "line"}]}` | Find or create |
| `{"read": name}` | `{"name", "text", "stamp"}` | One note |
| `{"new": name, "template"?}` | the note, or `{"taken": true}` | A new one |
| `{"write": name, "was", "now", "once"}` | `{"text", "stamp"}`: the note as it stands now, which may hold more than `now` | What was typed. Never whole over what somebody else wrote |
| `{"hear": "start", "name", "near"}` and `{"hear": "stop"}` | `{"level"}` while it listens; then `{"said": text, "near"}` or `{"later": true}` | Speaking into the page |
| `{"ask": text, "marks", "note"}` | `{"suggestions": […]}` or `{"none": why}` | The AI editor, about the words that are marked |
| `{"back": name}` | the note as it was one version ago | Versions |
| `{"keep": key, "value"}` and `{"kept": key}` | `{}` and `{"value"}` | Text size and the like. Never a note's words |

The desk talks to the service with the key, as `docs/api.md` says. The window itself has no key,
opens no connection and writes no file in the notes folder.

## What it promises

Penpal's eight promises hold, because it is the same brain, and Penpal's own tests are run on
Erle's copy of it. These are Erle's, on top.

| | Promise | Where it is tried |
|---|---|---|
| B1 | **Written is kept.** After a pause, and when the window closes or is killed, the folder has what the page has. While the service is away it is kept on this device and sent when it is back, once. | `verify`, every state of a small world: a desk that is slow, away, or stops in the middle. Killed for real in the window test. |
| B2 | **Nobody is overwritten.** If the note changed elsewhere while it was open (the phone, the service, what was said), both are in it afterwards. The page never sends a note whole over another. | `verify`, two writers on one note; `erle-desk` against the real service. `spec/Together.tla` already says it for the service. |
| B3 | **Said lands once, where it was asked for.** What is spoken goes after the paragraph the cursor was in when speaking began, also when typing went on meanwhile. Never twice, never lost with the window. | `verify`, speaking and typing in any order, answers late, twice and never. |
| B4 | **A letter never waits.** It is on the screen within 50 ms in a note of 20,000 letters, with the checker, the desk and the service slow or gone. | Measured in the real window and the real page. Fails the build when slower. |
| B5 | **The AI editor only offers.** Nothing of it is in the text without a press, and an answer about an older text is dropped. | `verify`, answers that come late and out of order. |
| B6 | **No words where they do not belong.** No text of a note in a log, a crash report or the settings. Nothing leaves the device but to the writer's own service. | The log and every line to the desk are searched for a word that was written. On Android the page has no network of its own. |
| B7 | **One thing open at a time.** One panel or card. Escape or Back closes it, and the text has the keys again. | `verify`, any presses in any order. |
| B8 | **It can be used without a mouse, and read aloud.** Every action has a key; every control has a name a screen reader gets. | Listed and counted from the window. Where Blood cannot do it yet, it is written here as not done. |
| B9 | **It looks like Erle.** Every colour, size and space comes from Erle's design system, in one file. Light and dark. | The one file is compared with `design/tokens.css`; pictures of every screen. |

Each promise has a second test that breaks the editor or the world on purpose, and the promise has
to notice. A promise that cannot be broken by its own test is not tested.

What it does not promise: anything on the Mac, and a note that two people change in the same words
at the same moment. There the service keeps both, one after the other, and a person chooses.

## What it has to do

As Penpal's editor: marks and their reasons, "Which one?", who did it, other words, fix all, what
was found, changes and taking them back, find and replace, text size, light and dark, read aloud,
your dictionary, worth remembering.

From Erle, and Penpal's editor does not have it. Each is a row in `spec/parity.md` with its test,
and the old editor goes when every row of its system is green.

- The notes: the list, find or create, folders, templates, going back a version.
- Speaking into the page, and what is not heard yet.
- Asking the AI editor about marked words, by typing or saying what is wanted.
- Headings: the overview, going to one, moving a section.
- Names and spellings.
- Setting Erle up: the folder, the key, the editor's model.
- On the laptop: the keys people have now, vim keys among them.
- On the phone: the pencil, two fingers for the overview, the floating button hidden on the page.

## The order

1. The seam: `spec/desk-lines.txt`, `erle-desk` against the real service, and the small world for
   `verify`. The promises are written as tests first, and fail.
2. The window on Linux, until B1 to B9 pass and its rows in `spec/parity.md` are green.
3. The same window on Windows.
4. The page on Android, with Kotlin answering the same lines.
5. The old editors are taken out, one system at a time.
6. The Mac, when Blood runs there.

## How to run it

`scripts/blood.sh test` runs all of it: Penpal's promises on the brain, Erle's promises, the lines
against the service, and the window. `scripts/blood.sh speed` measures B4. It is part of what
GitHub runs for every change.
