# The page for the phone

Penpal's editor as one web page, with Erle's seam in it. The Android app shows it in a WebView (`apps/android`,
`Blood.kt`), and answers its lines (`Lines.kt`). It is step 2 of [docs/blood.md](../../../docs/blood.md).

    ./build.sh          makes out/index.html (out/ is not in git; Gradle copies it into the app)
    ./build.sh test     the tests of mix, erle, page and site

Nothing is fetched. The build needs Blood 0.0.25 and blood-web where Penpal's own build leaves them on a machine
(`~/.cache/easy-to-mix-up-blood/v/blood`, and the package cache under `~/.cache/blood`): it stops if they are not there.

## What is in it

| | |
|---|---|
| `../mix`, `../checker` | Penpal's editor and its rules, unchanged (see [../README.md](../README.md)) |
| `../erle` | the seam; `checking.blood` turns what the editor asks its checker into Erle's lines and back |
| `page/` | the two joined for a browser: what the editor would keep in the browser or ask a worker is asked of the app |
| `site/` | Penpal's page, copied; `desk.js`, `erle.css` and `desk.css` are Erle's |
| `vendor/blood-web/` | blood-web's script for the browser, unchanged, with its licence |

The words with their drawings are Erle's own list, `crates/writing/src/meanings.txt`, and the letters are
`design/fonts`.

## The bridge

One function out and one in, and what goes through them is a line of `spec/desk-lines.txt`:

    window.erle.line(line)     the page asks
    window.erleSaid(line)      the app answers, with the same "id"

The app also puts `window.erleNote = [seed, name]` in the page before it loads: the note's name, and a name no
other page had, for `once`. `{"key": "back"}` said to the page is the phone's Back: it closes what is open, and
when nothing is, the page hands over what was typed and closes itself (`window.close()`).

Three more lines answer no question, and are not in `spec/desk-lines.txt`. `{"key": "speak"}` presses the button for
speaking (the microphone was just allowed). `{"heard": "laptop"}` or `"phone"` says who wrote down what was said, just
before the answer to `hear` `stop` that has the note. `{"note": "gone"}` says the laptop no longer has the note: the
page says so once and stays, and what is written still goes to the app, which keeps it.

`window.erleNote` may have two more: the word the note was found by, and the line it was shown in. The page then
opens with the caret at that word and brings it into view.

## Erle's own buttons

Penpal's editor draws itself (`mix`), and is not changed. What is Erle's own is drawn beside it in `page/own.blood`, from
the parts Penpal's page has: its round button with a drawing, in the box of its bar, and its cards. Such a button
carries a word (`data-erle`), and a press tells the page that word. `site/desk.css` says where they stand, and no colour.

The foot of the page is one row of two places. The right one is Erle's. Penpal's bar, what the page says, its note for
other words and its small grey note stand in the middle of the left one and are never wider than it. Erle's buttons
have no text of their own: what Erle says, Penpal's page says, in the place of its bar. While a panel, a sheet or a
card is open the buttons are not there.

The button for speaking is at the foot, by the thumb and over the keyboard. It starts and stops the seam's `hear`. What
was said is never put in by the page: it comes in the note. Something opened while it listens ends the listening.

While words are marked, the button for the AI editor stands over it. It opens a sheet with one field for what is
wanted (typed; saying it is not here yet). What the editor offers comes as cards, one at a time, and only a press on
an offer puts it in the text.

Two checks keep the foot row honest.

`test/places.py` needs nothing: it reads the rule in `site/desk.css` and does the sums for every width from 240 to
2000, and fails when Penpal's place could reach the button's, or when the rule moves something of Penpal's while the
button is not there. `build.sh test` runs it. It checks the numbers, and not what a browser makes of them.

`test/apart.py PORT` asks the page itself, where it runs, for the rectangles of all that stands at the foot or over
the text. It fails when two of them meet, when one is cut by the edge, or when Penpal's bar or message is not exactly
in the middle while the button is not there. It needs a debug build on an emulator or a phone, so nothing runs it by
itself. Run it in every state that can be reached, after any change to the foot:

    adb forward tcp:9333 localabstract:webview_devtools_remote_$(adb shell pidof no.michelli.erle.beside)
    python3 apps/blood/web/test/apart.py 9333 "keyboard up, listening"
    adb forward --remove tcp:9333

The checker is not in the page. `check`, `turn`, `others` and `names` are lines, with numbers from 1000000000 up
so that their answers are not taken for the seam's. A line of the note is asked about once.

The browser keeps nothing: no storage, no worker, no cache, no request. The note is the desk's.

What the writer taught the editor is the app's to keep too (`page/taught.blood`, as the laptop's window does in
`window/kept.blood`): a word added to the dictionary, a mark that was left alone ("Keep"), and the changes in the note.
The page asks for them with the lines `words`, `left` and `changes` when it is told its note, and hands each change on.
The app answers from its own files (`Taught.kt`), so they are there after the page is closed and after the app is killed.

## Copied from Penpal

From `github.com/mmichelli/easy-to-mix-up`, `app/` at `e47cd5e` (the version [../README.md](../README.md) names):

| File | Changed |
|---|---|
| `site/editor.css`, `site/voice.js` | nothing |
| `vendor/blood-web/*` | nothing |
| `site/base.css` | Inter is two files in Erle (400 and 600) where Penpal has one |
| `site/page.html` | Penpal's name, sign, address and colour in the head are out |
| `site/write.js` | see below |
| `site/site.blood`, `site/package.blood` | only the editor's page is built, with Erle's words, letters and scripts |

`write.js`, 92 lines differ:

- the lines that register Penpal's offline worker, move an old address, and ask the browser to keep its storage are out;
- the checker worker, and the fetched list of other words, are out (67 lines): the `engine` hook is one line, `window.erle.line(data)`;
- `const app = null` where Penpal looks for its own Android app;
- where the text box is ready it calls `desk()` (in `desk.js`) where Penpal tidied the browser's list of texts.

To take a newer Penpal: copy the files again, make these changes again, run the tests.

## The colours

`site/erle.css` is the only file with a colour of Erle's: the names Penpal's sheet gives its colours, with Erle's
values, light and dark. `build.sh` stops if a colour there is not in `design/tokens.css`. Nothing else is restyled.

## Not here yet

Said in [spec/parity.md](../../../spec/parity.md). In short: Penpal's own list of texts, files and printing are
closed (the button for texts goes back to Erle's notes); a word taught on the phone is not known on the laptop, and
the other way round; what is wanted of the AI editor cannot be said, only typed, and it cannot be asked again.
