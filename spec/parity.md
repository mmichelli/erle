# What the old editors do, and the Blood editor has to

`docs/blood.md` says why. An old editor is taken out when every row of its system is green. A row
is green when the test named in it passes. Until a row has a test it is not started, whatever the
editor seems to do.

The rows were read out of the code of the GTK editor (`crates/gtk`) and the Kotlin page
(`apps/android/.../Page.kt`), at `penpal-fixes`.

State: **no** not started, **try** works in the try and has no test, **green** its test passes.

## Both

| | What | Test | State |
|---|---|---|---|
| 1 | A note opens from the folder, and what is typed is written back through the desk | `WrittenIsKept` | green at the desk (`crates/desk/tests`); the window still writes the file itself |
| 2 | What was written elsewhere comes on the page, around the caret | `NobodyOverwritten` | try |
| 3 | Speaking into the note at the caret, kept until the service has heard it | `SaidIsKept`, `HeardOnce`, `SaidWhereAsked` | no |
| 4 | The laptop out of reach: what is not sent yet, and that it says so | `InTheEnd` | no |
| 5 | Marks, their reasons, "Which one?" with the drawings and meanings, the cause of a mistake, who did it, other words | Penpal's promises 2, 3, 4, 7 | green in Penpal; to run here |
| 6 | Fix all, one Undo | Penpal's promises 5, 6 | green in Penpal; to run here |
| 7 | What was found, as a list by kind | | try |
| 8 | Changes, and taking each back | Penpal's promise 8 | green in Penpal; to run here |
| 9 | Find and replace, Replace all one Undo | Penpal's promise 5 | green in Penpal; to run here |
| 10 | Text size, spacing, light and dark | | try; dark only at the start on Linux |
| 11 | Read aloud | | no |
| 12 | Your dictionary, and names and spellings from `names.txt` | | no |
| 13 | Worth remembering | | no |
| 14 | Markdown shown as it will look: headings, bold, lists, links | | no |
| 15 | Headings: the overview, going to one, moving a section | | no |
| 16 | Asking the AI editor about marked words, typed or spoken; answers one at a time; Again | `B5` | no |
| 17 | Who wrote what (`Whose.tla`): a part by the editor or by the writer | | no |
| 18 | Undo and Redo with the words that were put in; opening at a searched word | | try |

## The laptop (GTK today)

| | What | Test | State |
|---|---|---|---|
| L1 | The folder at the side: notes, folders, find or create | | no |
| L2 | Templates; the notes that say how Erle behaves, with "Go back a version" | | no: the seam has no lines for these yet |
| L3 | `erle-app say` from a key: said into whatever window is in front | | try (8 of 8 whole with `wtype`) |
| L4 | Suggest for the whole note; moving paragraphs; Order mode | | no |
| L5 | VS Code, Vim and Emacs keys, and the list of actions | | no |
| L6 | Setting up: the server, another computer, an invitation, the editor's model; starting the service on Windows | | no |
| L7 | A screen reader reads it | `B8` | no: the kit keeps it off on Linux |
| L8 | Letters of every script are drawn | | no: Arabic, Chinese and emoji are blank on Linux |
| L9 | Primary selection (middle button) on Linux | | no |

## The phone (Kotlin today)

| | What | Test | State |
|---|---|---|---|
| P1 | The page gets its text from the shelf and gives every change back; merged with the laptop's; the note deleted there; saved on leaving | `desk-lines.txt`, answered by Kotlin | no |
| P2 | Speaking at the caret with the phone's own speech when the laptop is away | | no |
| P3 | The pencil: strokes tied to the text, with a stylus or a finger; the request written or spoken | | no |
| P4 | Two fingers for the overview; the scroll handle | | no |
| P5 | The keyboard and Back; the floating button hidden on the page | `B7` | no |
| P6 | Light and dark follow the phone without losing Undo | | no (the Kotlin page loses it today) |

## Stays as it is

The microphone screen, the floating button and its hint over other apps, the keyboard, the widget,
the tile, speech on the phone and the shelf are Kotlin, because Android starts them itself. They
get no page of their own in Blood.
