# What the old editors do, and the Blood editor has to

`docs/blood.md` says why. An old editor is taken out when every row of its system is green. A row
is green when the test named in it passes. Until a row has a test it is not started, whatever the
editor seems to do.

The rows were read out of the code of the GTK editor (`crates/gtk`) and the Kotlin page
(`apps/android/.../Page.kt`), at `penpal-fixes`.

State: **no** not started, **try** works in the try and has no test, **green** its test passes.

The phone has its page in Blood now, beside the one in Kotlin (`apps/blood/web`, `Blood.kt`, `Lines.kt`):
it opens in the app built with `-Pbeside`, and in the real one when "New page" is on. Where a row
below says "phone", that is the state of that page. A row without it is not started there.

## Both

| | What | Test | State |
|---|---|---|---|
| 1 | A note opens from the folder, and what is typed is written back through the desk | `WrittenIsKept`; phone: `LinesTest`, `page_tests.blood` | green: the desk (`crates/desk/tests`), and the real window with `erle-desk` and the real service (`apps/blood/try/window-desk-test.sh`: "after a pause the folder has what was typed", the window killed, the desk killed, told to end before any pause). Phone: green (`LinesTest` "what was typed", "the same once sent twice", "the service away", "kept while the service is away, the desk is killed…"; `page_tests` "what is typed is handed to the desk after a pause") |
| 2 | What was written elsewhere comes on the page, around the caret | `NobodyOverwritten`; phone: `LinesTest`, `page_tests.blood` | green: `note_tests.blood` "Show: what the phone wrote comes on the page within a second, and the caret stays where it was" and "NobodyOverwritten…"; for real in `window-desk-test.sh` ("what the phone wrote is still there", "the page had what the phone wrote…"). Phone: green for the text (`LinesTest` "a note that changed elsewhere between read and write"; `page_tests` "what was written elsewhere comes into the text box as if it was typed…"); that the caret stays with its words was not looked at on a phone |
| 3 | Speaking into the note at the caret, kept until the service has heard it | `SaidIsKept`, `HeardOnce`, `SaidWhereAsked`; phone: `LinesTest`, `page_tests.blood` | green: Ctrl+Shift+Space, as in Erle's own window, and a button in the bar. `note_tests.blood` "L3: Ctrl+Shift+Space begins and ends speaking, and what was said lands once, after the paragraph the caret was in, also when typing went on", "L3: what was said while nothing can hear is kept for later, and the window says so quietly", "L3: a window with no note does not speak…"; `look_tests.blood` "L3: the bar has a button for speaking, and while it listens the corner says so and shows how loud it is"; for real, with the recogniser of the tests, in `window-desk-test.sh` ("Speaking into the note", "The desk is killed (SIGKILL) while the microphone is open"). Not tried: a real microphone, and a recogniser that hears what is said Phone: green with a stand-in for the microphone (`LinesTest`, the file's four cases of speaking, and "a recording that is sent twice, because the answer was lost, is in the note once", "the page closes while it listens…"; `page_tests` "the button for speaking is there with the note…", "typing goes on while it listens, and what was said comes once, where the desk put it"). With a real microphone it was not tried: the emulator has none |
| 4 | The laptop out of reach: what is not sent yet, and that it says so | `InTheEnd`; phone: `LinesTest` | green: `window-desk-test.sh` "The service is away, and then the window and the desk are killed too" (kept by the desk, and in the folder when all are back); that it says so is `note_tests.blood` "the laptop out of reach…", small in the corner. Phone: kept and sent later is green (`LinesTest` "the service away", "a note that was read opens with the laptop out of reach"); nothing on the page says that it waits |
| 5 | Marks, their reasons, "Which one?" with the drawings and meanings, the cause of a mistake, who did it, other words | Penpal's promises 2, 3, 4, 7; phone: `checking.blood`, `LinesTest` | green in Penpal; to run here. Phone: the promises run on Erle's copy (`apps/blood/web/build.sh test mix`), and the checker is the phone's own, asked in lines: green (`checking.blood`, four tests; `LinesTest` "checking is what erle-phone answers"; `site.blood` for the drawings). The cause of a mistake (`lit`) and Erle's own cards in a `check` answer are not shown: Penpal's page draws its own |
| 6 | Fix all, one Undo | Penpal's promises 5, 6 | green in Penpal; to run here. Phone: the promises run on Erle's copy; seen on the emulator, five fixed and one Undo |
| 7 | What was found, as a list by kind | | try. Phone: try |
| 8 | Changes, and taking each back | Penpal's promise 8; `taught_tests.blood`; `lines.rs` "the changes in a note" | Penpal's promise green in Penpal; to run here. That the list outlives the window: green, `note_tests.blood` "the changes in a note are the desk's: handed after they are made, and the next window can take them back"; for real in `window-desk-test.sh` ("what was changed in the note is kept by the desk, for this person alone to read"). Phone: the promise runs on Erle's copy; the list lasts as long as the page is open: the lines `changes` and `changed` are there now, and the page does not use them yet |
| 9 | Find and replace, Replace all one Undo | Penpal's promise 5 | green in Penpal; to run here. Phone: the promise runs on Erle's copy; not looked at on a phone |
| 10 | Text size, spacing, light and dark | `note_tests.blood`; phone: `LinesTest`, `page_tests.blood` | green for what is kept: `note_tests.blood` "how the page looks is kept at the desk as numbers, and the next window looks the same" (the same five names as the phone's page, so one look for both); for real in `window-desk-test.sh` ("Ctrl and + makes the text bigger, and the desk has it among the settings"). How it looks: try; dark only at the start on Linux. Phone: green for what is kept (`LinesTest` "text size and the like…"; `page_tests` "how the page looks is kept at the desk…"); light and dark are P6 |
| 11 | Read aloud | | no |
| 12 | Your dictionary, and names and spellings from `names.txt` | `taught_tests.blood`; `lines.rs` "the writer's own words"; `promises.rs` | the dictionary: green, `note_tests.blood` "the writer's own words are the desk's: they come from it, and one that is taught or forgotten goes to it and into no file" and "words that come from the desk after the checker has its rules are told to the checker as the editor tells them"; what was left alone ("Keep"): "what is left alone (Keep) is the desk's, and is left alone in the next window too"; where they are kept: `promises.rs` `what_the_writer_taught_outlives_the_desk_and_is_where_it_belongs`. Names and spellings from `names.txt`: no, the window does not ask for them yet. Phone: try. The laptop's style sheet and the page's own words are both given to the checker (`LinesTest`, the `names` line), but the page's own words last only while it is open: the line `words` is there now, and the page does not use it yet |
| 13 | Worth remembering | | no |
| 14 | Markdown shown as it will look: headings, bold, lists, links | | no |
| 15 | Headings: the overview, going to one, moving a section | | no |
| 16 | Asking the AI editor about marked words, typed or spoken; answers one at a time; Again | `B5`; phone: `page_tests.blood`, `LinesTest` | no: the window has no key, menu entry or card for it yet. The line is ready: its places are counted as the page counts, in UTF-16 units, and the desk counts over to the service's characters (`lines.rs` "the AI editor is asked in places as the page counts them"; `desk.rs` `a_place_is_counted_over_between_the_page_and_the_service`) Phone: green for typing (`page_tests` "marked words are put to the AI editor: what is wanted is typed, its offers come one at a time, and only a press puts one in", "no AI editor is said in one line, and an answer about an older text is dropped"; `LinesTest` runs the file's cases "the AI editor, about the words that are marked" and "no AI editor" against a stand-in laptop). Saying what is wanted is left out for now: `hear` only goes into the note. Again is not there. On the emulator the answer was a stand-in's, put in through the debug socket: no AI editor was asked |
| 17 | Who wrote what (`Whose.tla`): a part by the editor or by the writer | | no |
| 18 | Undo and Redo with the words that were put in; opening at a searched word | | try. Phone: Undo try. A note found by its words opens at the word, in the line the list showed, and brings it into view: green, not looked at on the emulator (`page_tests` "a note found by its words opens at the word: the caret is there, and it is brought into view"; `BloodTest` "the page is given the note's name and what was looked for, as text and never as script"). The word is looked for as it was typed, capitals and all: a word the list found in other capitals opens at the top |

## The laptop (GTK today)

| | What | Test | State |
|---|---|---|---|
| L1 | The folder at the side: notes, folders, find or create | `notes_tests.blood` (the seam); `lines.rs` "the list…", "find or create", "a new one…" | green for the list, find and create, and going to another note in the same window: Ctrl+P, as in Erle's own window, and a button in the bar; the panel is Penpal's "Your texts". `note_tests.blood` "L1: Ctrl+P opens the list of notes, what is typed finds one, and the window goes to it with what was typed in the first kept", "L1: a name that no note has is made by the desk…", "L1: keys pressed while the window is on its way to a note are that note's…"; `look_tests.blood` "L1: the bar has a button for the notes; the panel has a field and the notes, and a click on one goes to it"; for real in `window-desk-test.sh` ("Another note in the same window"). Not there: folders shown as folders (a name has its folder in it), templates, deleting and renaming, going back a version |
| L2 | Templates; the notes that say how Erle behaves, with "Go back a version" | | no: the seam has no lines for these yet |
| L3 | `erle-app say` from a key: said into whatever window is in front | | try (8 of 8 whole with `wtype`). In the window in Blood the key says into the note: row 3 |
| L4 | Suggest for the whole note; moving paragraphs; Order mode | | no |
| L5 | VS Code, Vim and Emacs keys, and the list of actions | | no |
| L6 | Setting up: the server, another computer, an invitation, the editor's model; starting the service on Windows | | no |
| L7 | A screen reader reads it | `B8` | no: the kit keeps it off on Linux |
| L8 | Letters of every script are drawn | | no: Arabic, Chinese and emoji are blank on Linux |
| L9 | Primary selection (middle button) on Linux | | no |

## The phone (Kotlin today)

| | What | Test | State |
|---|---|---|---|
| P1 | The page gets its text from the shelf and gives every change back; merged with the laptop's; the note deleted there; saved on leaving | `desk-lines.txt`, answered by Kotlin: `LinesTest`. `page_tests.blood` | green but for one part. `LinesTest` tries 12 of the file's 21 cases, and names the 9 it does not with why (lines that no page on the phone asks: the list, find, a new note, speaking, back a version). Saved on leaving: `page_tests` "Back closes what is open first, and then the page, which hands over what was typed". Typed with the keys on the screen, killed and opened again on the emulator: there. The note deleted on the laptop while it is open: green, not looked at on the emulator (`LinesTest` "the note is deleted on the laptop while it is open, and what is typed stays on the phone, the page is told once, and nothing brings the note back"; `page_tests` "the note is deleted on the laptop while it is open: the page says so once…"). The page stays and says "Deleted on your laptop. What you write stays on this phone." While it is open nothing is sent that would bring the note back. **To decide:** when the page has closed, the shelf does what it does for the Kotlin page, and sends what was written as a new note of that name. The seam has no line for a note that is gone: the app says it in a line of its own, `{"note": "gone"}` |
| P2 | Speaking at the caret with the phone's own speech when the laptop is away | `LinesTest`, `page_tests.blood` | green with stand-ins for the microphone and the phone's recogniser (`LinesTest` "the laptop in reach and able to hear writes down what was said…", "with the laptop out of reach the phone's own speech writes it down, and the laptop gets the words once when it is back", "when neither can hear it is kept and said to be later…", "without the microphone, or with nobody to hear, it says why and records nothing"; `page_tests` "when it cannot listen the page says why in one line…"). Who wrote it down is said for a moment as Penpal's page says anything, in the place of its bar. The phone's real recogniser (`Ears`) is the one the Kotlin page uses, and was not tried from this page |
| P3 | The pencil: strokes tied to the text, with a stylus or a finger; the request written or spoken | | no: out of scope for now. Only the page in Kotlin has it |
| P4 | Two fingers for the overview; the scroll handle | | no: out of scope for now. Only the page in Kotlin has it |
| P5 | The keyboard and Back; the floating button hidden on the page | `B7`; `page_tests.blood` | Back: green (`page_tests` "Back closes what is open first…"; on the emulator the keyboard goes first, then the card, then the page). The page stays above the keyboard: seen, no test. The floating button is told to hide as on the Kotlin page: seen on the emulator (on in Setup, and no window of it over the page). No test on the JVM: the button is hidden by the page's `onResume` telling it (`Bubble.here`), and the unit tests have no Android to start an activity in (no Robolectric, and no new dependency). Nothing at the foot stands on anything else: `apps/blood/web/test/apart.py` asks the page in the app for its rectangles, in every state that was reached (narrowest width, biggest text, keyboard up and down, light and dark) |
| P6 | Light and dark follow the phone without losing Undo | `BloodTest` | green: `BloodTest` "light and dark change, and the phone is turned, without the page starting again and losing Undo" (it fails when the manifest lets Android start the page again). On the emulator the page turned dark with "5 changes, Undo" still up, and Undo took them back |

What the phone's page does not have at all yet, besides the rows above that say no: Penpal's own
list of texts, its files and printing are closed there (the button for texts leads back to Erle's
notes), a note's properties are not shown (as on the Kotlin page), and what was chosen to be left
alone ("Keep") lasts only while the page is open (the line `left` is there now, and the page
does not use it yet).

Out of scope for the page in Blood for now, and unchanged: the pencil, two fingers for the
overview, the floating button, the keyboard and the widget.

## Stays as it is

The microphone screen, the floating button and its hint over other apps, the keyboard, the widget,
the tile, speech on the phone and the shelf are Kotlin, because Android starts them itself. They
get no page of their own in Blood.
