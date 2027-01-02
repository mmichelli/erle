# Erle's screens in Blood

Erle had three editors: GTK on Linux and Windows, Kotlin on Android, Swift on the Mac. Penpal has a
fourth, in [Blood](https://github.com/anomalyco/blood), and it is the good one. Each new thing had
to be built four times, and Erle fell behind. From here on there is one editor, written once.

This says what is built, what it promises, and how each promise is tried. Nothing here is done
until its test is green.

## In short

- **One brain.** Penpal's editor (`mix`: the text, the marks, what happens, the history, why a word
  is wrong) has a repository of its own, [penpal-editor](https://github.com/mmichelli/penpal-editor).
  Erle takes it from there as it is, at the one version in `apps/blood/get-editor.sh`, the way Penpal
  takes Erle's checker. Erle does not change it. What Erle needs and the editor lacks is written beside
  it, in `apps/blood/erle`.
- **One seam.** The brain never reaches the computer. It gives small orders, and a desk obeys them.
  Erle's desk is one helper program that answers one line for each line it is asked. The editor's
  end of the seam (`plug`) was written here and is in penpal-editor now, for every app.
- **Thin shells.** What a system starts itself stays in that system's language, and does nothing
  but pass lines on.

The two projects stay apart. Penpal has no network, no key and no model to ask. Erle has all three.

## What is Blood, and what is not

| Part | Written in | Why |
|---|---|---|
| The editor on Linux and Windows | Blood, in a window of its own | Blood's window kit draws every letter. No web page in it. |
| The page on Android | Blood, as a page in the app | As Penpal's app does it, which is tried and works: Android draws every script and TalkBack reads it. The kit has a view of its own for Android too (`pkg/ui/android`); nobody here has tried it. |
| The Mac app | Swift, as it is | Blood does not run there yet. It gets no new things until it does. |
| What Android starts itself: the microphone, the floating button and its hint, the keyboard, the widget, the tile, speech on the phone, the shelf that keeps and sends | Kotlin | Android takes these only as its own classes. |
| The checker, speech, the service, the notes folder | Rust | They have no screen. Penpal's checker is the same Rust. |

The old editors are taken out when the new one passes everything below on that system, and not before.

## What Blood's kit cannot do yet

Found by trying it (branch `blood-editor`, `apps/blood`: Penpal's window opening an Erle note), and
read in the kit, version 0.0.25. Penpal's app for Linux has the same two gaps today.

| Gap | Where | What it means | What is done about it |
|---|---|---|---|
| A screen reader sees nothing | Linux. The kit builds the tree and has the AT-SPI part (`pkg/ui/linux/a11y_linux.c`), and keeps it switched off as unfinished. Windows and the Mac have theirs (`uia_win.c`, `a11y_mac.m`); not tried here | B8 cannot pass on Linux | The GTK editor stays on Linux until it can. Windows is tried in the VM |
| Arabic, Chinese and emoji are drawn as blanks | Linux. The kit has one spare font, DejaVu Sans or else Noto Sans (`pkg/ui/linux/text_linux.c`). Without DejaVu, as on the laptop it was tried on, Arabic is blank too | A pupil who writes a word in Arabic sees nothing. The file is right | Three jobs of different size, all in the kit's `text_linux.c`. Chinese: ask Fontconfig for a font that has the letter; small. Emoji: that, and colour in the glyph atlas; medium. Arabic: the letters have to be joined and set from right to left, so the run has to be shaped in its own font, and the caret has to know; large. Each is kept as a patch the way Harper's is, and offered to Blood. Until then the page in a browser and on the phone shows all three |
| Markdown is shown as it is typed | the window. The phone's page draws it, with its signs in grey | `**bold**` with its stars. A list that goes on at Enter and a tick box that is pressed work in the window too | The editor's: `spec/markdown.md` in penpal-editor says what the window still needs |
| Light and dark change only at the start | Linux | | Small |

What the try measured in a note of 20,000 letters: a key is on the screen in 5 to 7 ms, at worst 11;
the window is there in a quarter of a second; 78 MB, and 224 MB for the checker.

## The seam

The desk is a program, `erle-desk`, started by the window. On the phone the Kotlin side answers the
same lines. One line in, one line back, in JSON, as `erle-phone` already does. `spec/desk-lines.txt`
has an example of every line with its answer; the Rust side and the Kotlin side are both tried
against that one file, so they cannot drift apart. penpal-editor has the same lines in its `spec/lines.txt`,
and `scripts/blood.sh test` stops when the two differ.

| Asked | Answer | What it is for |
|---|---|---|
| `{"check": text}` `{"turn": …}` `{"others": …}` `{"learnt": …}` | as `erle-phone` answers today | The same checking everywhere |
| `{"notes": {}}` | `{"notes": [{"name", "changed"}], "gone": […], "templates": […]}`, or `{"same": true}` | The list. The desk remembers what it told last, and asked again it tells only what changed. `{"notes": {"all": true}}` gives all of it |
| `{"find": words}` | `{"found": [{"name", "line"}]}` | Find or create |
| `{"read": name}` | `{"name", "text", "stamp"}`. With `"later": true` it is what the desk keeps, while the service is away | One note |
| `{"new": name, "template"?}` | the note, or `{"taken": true}` | A new one |
| `{"write": name, "was", "now", "once"}` | `{"text", "stamp"}`: the note as the desk has it now, which may hold more than `now`. It is answered when it is on the desk's disk, before the service is asked, so `stamp` can be null. The same `once` again is taken once, and answered `"already": true` | What was typed. Never whole over what somebody else wrote |
| `{"hear": "start", "name", "near"}` and `{"hear": "stop"}` | `{"level"}` while it listens; then the note as it stands now, `{"text", "stamp"}`, or `{"later": true}` | Speaking into the page. What was said comes back in the note and never by itself: a window that put the words in too would have them twice |
| `{"ask": text, "marks", "note"}` | `{"suggestions": […]}` or `{"none": why}` | The AI editor, about the words that are marked. The places (`start`, `end`, `to`), both ways, are counted as the page counts: in UTF-16 units. The service counts in characters (an emoji is one there and two here), and the desk counts over |
| `{"back": name}` | the note after the service's own undo, which takes back what the AI editor or what was said did, never typing | Undo of what was not typed |
| `{"keep": key, "value"}` and `{"kept": key}` | `{}` and `{"value"}` | Text size and the like. Never a note's words: a value of more than 40 letters is refused. Two of them are languages: `language`, which the editor speaks, and `text-language:<name>`, which one note is in; "en", "nb", or nothing where the editor finds out by itself. The second has a note's name in it, so it is kept with the changes in the note, under a file name that does not say the note's, and is gone with the note |
| `{"words": {}}`, with `"add": word` or `"drop": word` | `{"words": […]}`, the list as it is then | The writer's own words, their dictionary. **With the person, on this device**, in `words.txt` beside `names.txt` in Erle's settings folder, one word a line. Penpal keeps them for the person and not for a text (`write.words`), Erle keeps the person's names and spellings there already, and B6 says they stay on this device. The desk only keeps them; whoever checks tells the checker |
| `{"left": {}}`, with `"add": entry` or `"drop": entry` | `{"left": […]}` | What was chosen to be left alone ("Keep"). **With the person, on this device** too: Penpal's editor has one list for all texts, so a word left alone in one note is left alone in all. An entry is words of a note (a misspelt word, the words around a mark, a sentence that is fine), so it is not in the settings and not in the folder: it is in the desk's own folder, for this person alone to read, beside what waits for the service |
| `{"changes": name}` and `{"changed": name, "changes": […]}` | `{"changes": […]}` and `{}` | What was changed in a note, so that each can be taken back tomorrow. **With the note**, under its name: a change is a place in that note's text. It is at the desk and not in the folder, where a file beside the note would be a note to the service and the phone, and the service has no place for it. Handed whole each time: it is one window's list, and whoever reads it drops what no longer fits the text. Gone with the note |

Every question has an `id`, and its answer has the same. Any line can be answered
`{"error": <which>, "say": <a sentence to show>}`, and `{"away": true}` when the service is needed
and not there.

Not in the seam yet: going back a version of the notes that say how Erle behaves (the style sheet,
the editor's brief, the templates; `/note/back`), and those notes themselves. The try's `back` was
thought to be that, and is not.

The desk talks to the service with the key, as `docs/api.md` says. The window itself has no key,
opens no connection and writes no file in the notes folder.

The window never puts two texts together. After a pause it hands the desk how the text read and
how it reads, and goes on taking keys. If the page still reads as it was handed when the answer
comes, the page becomes the answer. If something was typed meanwhile, the page is left alone and
the next pause hands again. Putting two texts together is done once, in Rust, by the desk and the
service (`merge.rs`).

## What it promises

Penpal's eight promises hold, because it is the same brain, and its own tests are run here on the
version Erle takes. These are Erle's, on top.

Where three programs have to agree (the window, the desk and the service), the promise is written
in TLA+ first, in `spec/Window.tla`, and TLC tries every order things can happen in: a key during
an answer, a program killed, a request that arrives twice or never. `spec/mutants.py` breaks that
spec in one way at a time and TLC has to notice. The tests on the real code then try the same
things, by the same names.

| | Promise | Where it is tried |
|---|---|---|
| B1 | **Written is kept.** After a pause, and when the window closes, the folder has what the page has. A window that is killed takes only what was typed since the last pause, and the desk can be killed at any moment and loses nothing. While the service is away it is kept on this device and sent when it is back, once. | `WrittenIsKept` and `InTheEnd` in `spec/Window.tla`. `verify`, every state of a small world: a desk that is slow, away, or stops in the middle. Killed for real in the window test. |
| B2 | **Nobody is overwritten.** If the note changed elsewhere while it was open (the phone, the service, what was said), both are in it afterwards. The page never sends a note whole over another. | `NobodyOverwritten` and `CutStaysCut` in `spec/Window.tla`; `spec/Together.tla` already says it for the service. `verify`, two writers on one note; `erle-desk` against the real service. |
| B3 | **Said lands once, where it was asked for.** What is spoken goes after the paragraph the cursor was in when speaking began, also when typing went on meanwhile. Never twice, never lost with the window. | `SaidIsKept`, `HeardOnce` and `SaidWhereAsked` in `spec/Window.tla`. `verify`, speaking and typing in any order, answers late, twice and never. |
| B4 | **A letter never waits.** It is on the screen within 50 ms in a note of 20,000 letters, with the checker, the desk and the service slow or gone. The one exception is a note whose text has not come yet: keys typed then are kept and not shown in the empty page, and when the text comes (from the service, or from the desk's shelf while the service is away) they are put in at the caret, which is at the start of a note that opens, in the order typed, and shown at once; while there is no text to be had the page stays empty and says that what is typed is kept. | Measured in the real window and the real page. Fails the build when slower. |
| B5 | **The AI editor only offers.** Nothing of it is in the text without a press, and an answer about an older text is dropped. | `verify`, answers that come late and out of order. |
| B6 | **No words where they do not belong.** No text of a note in a log, a crash report or the settings. Only the lines that have to carry words do (`write`, `read`, `new`, `find`, `ask`, `hear` with the paragraph it is near, the checking, and `words`, `left`, `changes` and `changed`, which carry the words somebody taught it or changed), and `keep` never does. Nothing leaves the device but to the writer's own service. The words somebody taught it are their dictionary, kept on this device as such. | Every line to the desk, the log and what `keep` holds are searched for a word that was written. On Android the page has no network of its own. |
| B7 | **One thing open at a time.** One panel. The list at the side and the card of the word it points at belong together, as in Penpal; nothing of Erle's is open beside something of Penpal's. Escape or Back closes what is open, the innermost first, and then the text has the keys again. | `verify`, any presses in any order. |
| B8 | **It can be used without a mouse, and read aloud.** Every action has a key; every control has a name a screen reader gets. | Listed and counted from the window. Where Blood cannot do it yet, it is written here as not done. |
| B9 | **It looks like Penpal's editor.** The same grid, sizes, buttons and panels, from one file (`window/grid.blood`). Only the name, the icon and the colours are Erle's, and the colours are in one file. Light and dark. | The colours are compared with `design/tokens.css`; pictures of every screen beside Penpal's. |

Each promise has a second test that breaks the editor or the world on purpose, and the promise has
to notice. A promise that cannot be broken by its own test is not tested.

What the desk does that the model in `spec/Window.tla` leaves out, each with a test in
`crates/desk/tests`: a note that waits for nothing is not on the desk's disk, and after a kill the
desk knows it by the `was` it is handed; a write the service refuses for good (too big, a bad name)
is dropped after it was answered for, and the window is told; where the service was away when
speaking began and the paragraph was changed since, what was said goes last.

A desk that is killed while the microphone is open closes nothing itself. So the program that
records is minded: the desk starts itself once more (`erle-desk --mind`), waiting at a pipe, and
that one ends the recorder when the desk is gone without a word. What was being said then is
nobody's, and nothing of it is kept (`promises.rs`
`a_desk_that_is_killed_while_it_listens_leaves_no_microphone_open`; for real in
`window-desk-test.sh`).

Known gap, B4 on the phone: measured only on the emulator, which draws in software, and there it is over 50 ms at
worst. 30 letters were put in at the caret of the new page in the Android app through the WebView's debug socket
(`Input.insertText`), with a clock in the page from `beforeinput` to the first task after the next frame.

| | 156 letters | 36,168 letters |
|---|---|---|
| The page's input handlers, median (worst) | 1.6 ms (9.3) | 10.3 ms (46.9) |
| The frame: its callbacks, style, layout, paint, median (worst) | 1.2 ms (3.3) | 14.9 ms (42.6) |
| All, from the key to after the frame, median (worst) | 14.7 ms (18.9) | 31.6 ms (71.8) |
| Layout for one letter (`Performance.getMetrics`) | 0.5 ms | 7.9 ms |

Layout runs twice for each key, once inside the input handler and once in the frame, and it is what grows with the
length of the note. The page's own script does not: sampled, it is under 2 ms a letter in the long note. The whole
text goes to the editor on each key, which costs under 1 ms, and to the app only once, after the pause. Nothing in
Penpal's page was changed for this. It is to be measured on a real phone first, where drawing is not in software.

Still open, found while building the Blood side:

- Nothing tells the window that a note changed elsewhere: it asks `read` every second. Cheap on one
  machine; to be measured on a phone.
- What is said is also kept as it was heard in the day's note under `Walks`, and the service has a
  folder `.erle` among the notes: both are the service's doing, as always. B6 and the cases for
  `hear` say nothing of either.
- Another note in the same window: the window waits until the desk has answered for the first
  note before it turns to the next, as it does when it closes, and the next note's questions go
  on counting where the first stopped, or a late answer about the first would be taken for one
  about the second. Penpal's editor is told to begin a new text of its own first, so that the next
  note comes to an empty page as the first did. Its own list of texts grows by one each time, for
  as long as the window is open; nobody sees it, and it is in no file.
- `spec/Window.tla` has a desk that is killed and back at once, and none that hangs. The small
  world in `plug` (penpal-editor) has one that hangs, and one that is away.
- B4 was 5 to 8 ms a key, at worst 16, with the desk two seconds slow, hung, and killed. One run
  of five, on a machine at load 18 just after a build, had three keys over 50 ms. To be measured
  again on a quiet machine before it is called green.

Found while building the page for the phone (`apps/blood/web`, `Lines.kt`; tried on an emulator with
Android 15, no laptop set up):

- The phone is not a desk that keeps nothing. It has its own copy of every note it has read, so
  that a note opens with the laptop out of reach. `read` then answers with that copy and no
  `later`, where `spec/desk-lines.txt` has `{"away": true}`; only a note it never read is `away`.
- A note's text on the phone is the note without its properties, which no page there shows. The
  file's `read` is the whole note, and has no case with properties in it.
- The empty lines at the end of a page are the page's own: the shelf keeps a note's ending as the
  note has it. `Lines.kt` answers `write` and `read` with the page's ending, or Enter at the end of
  a note would be taken away again at the next pause. The file does not say what a desk may do to
  the end of a text.
- "Gets into the note by itself" is Android's work on a phone (`Later`), or the next `read`. The
  test does what Android would.
- A sentence to show is the phone's own where the laptop was not reached ("Erle isn't running on
  this computer" is wrong on a phone), and its apostrophes are curly. The codes are the same.
- `notes`, `find`, `new` and `back` are not answered: the list is the app's own screen, the phone
  has no templates and no way back a version.
- What the writer taught (`words`, `left`, `changes`, `changed`) is answered by the phone itself
  (`Taught.kt`), at once and with the laptop out of reach, and kept in the app's own files under
  `taught`: `words` and `left`, one entry a line, and the changes of each note in a file named
  after the note without saying its name. No other app reads them, they are in no backup, and
  nothing of them is a setting or in a log. They outlive the page and the app being killed. A
  note's changes go when `read` says the note is not there, when the laptop's list says it is
  gone, and when the phone is set up with another laptop. The two lists are the person's and stay.
- Known gap: the phone's own words and the laptop's `words.txt` do not meet. Each device keeps
  its own. The phone gets the laptop's names and spellings, which are in a note (the style sheet),
  and tells its checker those and its own words. But `words.txt` is the desk's file on the
  laptop, the service does not read it, and no line in `docs/api.md` carries it. So a word taught
  on the phone is not known on the laptop, and the other way round. To close it the service
  needs a line for that list. None was made up here.
- `keep` takes a number in the seam (`Seam.keep`) where the file also keeps a word.
- `read` every second is one small request to the laptop (`/docs` with the state it last saw) and
  nothing on the phone's disk. While the page is not in front it asks nobody.
- The places in `check`, `turn` and `others` count letters, and Penpal's editor counts as
  JavaScript does. `checking.blood` turns one into the other, and has a test with an emoji.
- Measured on the emulator, which draws without a graphics card: a note of 35,000 letters was on
  the page 0.4 to 0.6 s after it was opened (1.6 s just after the app was killed); a key in it was
  handled in 3 to 7 ms (at worst 86, the first one) and on the screen within two frames.

What it does not promise: anything on the Mac, and a note that two people change in the same words
at the same moment. There the service keeps both, one after the other, and a person chooses.

## Norwegian

The editor speaks Norwegian where the computer or the phone does, or where the writer chooses it under
"How it looks", and each note can be told which language it is in. All of that is the editor's
(`spec/language.md` in penpal-editor). A Norwegian note is not sent to the checker, which knows English only: what
is marked there is what the editor finds itself, such as the same word twice and a space before a comma.

What Erle says itself has its Norwegian in `apps/blood/erle/norsk.blood`. `try/words.py` fails when a text in the window
or on the page has none. No teacher has read these lines yet.

Still English on a Norwegian screen: the sentences that come from behind the seam (`say` in an answer: the desk, the
service, the checker and `Lines.kt`), and every screen that is not written in Blood.

## What it has to do

As Penpal's editor, and looking as it does: marks and their reasons, "Which one?" with the drawings
and meanings side by side, the cards with the cause of a mistake, who did it, other words, fix all, what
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
2. The page on Android, with Kotlin answering the same lines. It is first because nothing in the
   kit is in its way.
3. The window on Linux, beside the GTK editor, until B1 to B9 pass and its rows in
   `spec/parity.md` are green. B8 waits for the kit.
4. The same window on Windows, where the kit has a screen reader's way in.
5. The old editors are taken out, one system at a time, each when its own rows are green.
6. The Mac, when Blood runs there.

## How to run it

`spec/check.sh` checks `spec/Window.tla` with the others, and `spec/mutants.py` breaks it.
`scripts/blood.sh test` gets the editor (from a clone beside Erle, or from GitHub) and runs the rest: Penpal's promises on the brain, Erle's promises, the lines
against the service, the window, and the page for the phone. `scripts/blood.sh page` builds that
page, and the Android build puts it in the app; `LinesTest` there holds the Kotlin side to
`spec/desk-lines.txt`. `scripts/blood.sh speed` measures B4. It is part of what
GitHub runs for every change.
