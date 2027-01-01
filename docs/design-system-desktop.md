# Erle on the desktop: the design system

The phone's system is in `design/tokens.css` and on the design page. This is the laptop's. It
follows Elg's: the type is the design, it is one scale, and a page is read down one left edge.
It keeps Erle's own rule from the phone: whole pixels, on lines that are multiples of four.

The values are code, `crates/gtk/src/system.rs`, and the window's style sheet is built from
them. Tests hold the rules: every line and space is on the grid, the sizes are one scale, the
column is a readable measure, and no style sets a size that is not on the scale.

![The grid over the real window](../design/linux-app-grid.png)

## Grid

The unit is 4 px. Every size, space and line is a whole number of units.

Across the window:

| | px | |
|---|---|---|
| list | 240 | the documents, and the headings of the open one |
| side | 48 or more | plain ground; it takes up whatever the window has spare |
| margin | 24 | for marks: what the editor changed, what is selected |
| column | 640 | the text, about 75 characters to a line |
| margin | 24 | |
| side | 48 or more | |

Down the window:

| | px | |
|---|---|---|
| bar | 48 | where you are, the actions bar, and the two things pressed most |
| page | the rest | the document, and nothing else |
| foot | 48 | how the document stands, and one thing offered at a time |

**One left edge.** Every heading and the text begin at the left of the column. Nothing is centred and nothing is indented but a
heading's place in the list on the left, and the words of a list's item and of a quote. The
signs of a heading stand out in the margin while they show, so its words do not move.

Space says how much things have to do with each other:

| px | between |
|---|---|
| 4 | a heading and what it heads |
| 8 | one button and the next |
| 12 | one paragraph and the next; the edge of a thing and what is in it |
| 16 | before a third heading |
| 24 | before a second heading |
| 32 | before a first heading; the top of the page |

A row in a list is 36 high and a button 32, each with its 20 px line in the middle.

## Type

One scale, each size 1.2 times the last from the 17 px that is read: **14, 17, 20, 24, 29**.
Nothing is set in a sixth size.

| | size / line | weight | face | for |
|---|---|---|---|---|
| title | 29 / 36 | 700 | Space Grotesk | Settings, and the notes that say how Erle behaves |
| first heading | 24 / 32 | 700 | Space Grotesk | `#` |
| second heading | 20 / 28 | 700 | Space Grotesk | `##` |
| third heading | 17 / 28 | 600 | Inter | `###`: the size of the text, heavier |
| text | 17 / 28 | 400 | Inter | what is read and written |
| press | 14 / 20 | 600 | Inter | a row in a list, a button, an offer |
| aside | 14 / 20 | 400 | Inter | how it stands, a label over a list, keys |

Three weights, each with a job: 400 reads, 600 is pressed, 700 heads. Secondary text is one
grey. Space Grotesk travels with the app (`packaging/fonts`, with its licence); the rest is
Inter where the computer has it and the computer's own face where it has not.

## Hierarchy

The document's own headings are what is biggest, in three steps that are told apart by size first
and weight second. Then the text. The document's name is in the title bar. Everything that is not
the document (the list, the bar, the foot) is 14 px, so the document is never competed with.

The list on the left is one tree, with no labels over it. Folders come first, in the weight of
what is pressed, with a sign that says whether they are open; then the documents, lighter. What is
in a folder stands one step in, right under its name. The headings of the open document stand
under it in grey, each going to its place; a title that only repeats the document's name is left
out. Folders start closed, except those the open document is in. The field at the bottom says
which folder a new document goes in: the one last looked at. A name with a slash makes the folder.

## Colour

Elg's, as on the phone: snow for the ground, paper for the sheet, the navy ink, one grey,
antler for what the editor changed, blue only while the microphone is open, and green only for
"nothing to fix". What is selected in the document is on snow; what is selected in a list is
ink.

## The actions bar and the keyboard

Everything Erle can do has a name, and the menu at the top right finds it by any
words of that name, as VS Code's does. Each action shows its keys beside it. In a bar that
floats at the bottom of the page Speak is a round button, and Suggest (the phone's Edit, for here the
document itself is where one edits) stands beside it when an AI is set up. Other words is always
there, and can be pressed when the cursor is in a word that has some. "Fix all" is there while
something sure can be put right, and is gone when nothing can. Order is there only while
it is on. Documents are found from the top of the sidebar. What is found
is offered on one line above that bar: the reason, the words to take, "Keep" for what was written,
and a cross that closes the line. In a narrow window the answers stand under the reason. The title bar holds the document's name. Settings, the
style sheet, the editor's brief and the templates are not in the sidebar: they are opened from
Actions (Settings is also Ctrl+, · `g ,` · C-c ,).

![The actions bar](../design/linux-app-actions.png)

The keys come in three habits, chosen in the bar ("Shortcuts: Vim keys") and remembered. While a
document is written every bare key is a letter, and the keys held with Ctrl or Alt work on the
part the cursor is in. In Vim's habit a document is read until `i` or `o`, and Escape goes back
to reading; it has the keys below and not the rest of Vim's.

| | VS Code | Vim | Emacs |
|---|---|---|---|
| all actions | Ctrl+Shift+P | `:` | M-x |
| next, previous line | Down, Up | `j`, `k` | C-n, C-p |
| move a part up, down | Alt+Up, Alt+Down | `K`, `J` | M-&lt;up&gt;, M-&lt;down&gt; |
| heading, smaller, text | Ctrl+Shift+H | `gh` | M-&lt;right&gt; |
| write in the document | Ctrl+1 | `i` | C-c C-c |
| write a new part after | Ctrl+Enter | `o` | M-RET |
| cut a part | Ctrl+Shift+K | `dd` | C-S-&lt;backspace&gt; |
| undo | Ctrl+Z | `u` | C-/ |
| redo | Ctrl+Shift+Z | Ctrl+R | C-? |
| fix all that is sure | Ctrl+Alt+. | `g=` | C-c C-f |
| close the line until the text changes | Escape | Escape | Escape |
| take the first offer | Ctrl+. | `z=` | M-$ |
| keep what was written | Ctrl+Shift+. | `zg` | C-c C-k |
| other words for the one the cursor is in | Shift+F7 | `zo` | C-c w |
| say who did it | Ctrl+Shift+Y | `gw` | C-c C-w |
| speak | Ctrl+Shift+Space | Space | C-c C-SPC |
| order: each part on one line | Ctrl+Shift+O | `go` | C-c C-o |
| the editor | Ctrl+Shift+E | `ge` | C-c C-e |
| ask about the words selected | Ctrl+I | `ga` | C-c C-a |
| new document | Ctrl+N | Ctrl+N | C-x C-f |
| next, previous document | Ctrl+PgDn, Ctrl+PgUp | `gt`, `gT` | C-x &lt;right&gt;, C-x &lt;left&gt; |

On a Mac other words is ⇧⌘R, and the rest are as VS Code's with ⌘ for Ctrl. Selecting a word offers
them on the line too. "Say who did it" and "Worth remembering" have no keys: they are in the menu and in Actions.

In a field that is not the document only a few keys run: speak, order, the editor and all
actions. Ctrl+Shift+P opens the bar in every habit, so nobody is locked out. Tests hold that no
two actions share keys in a habit and none hides behind the start of another.

## Marks on a word

One mark: a thin wave, set a little below the baseline. Its colour says what kind of slip it is.
The one the bar is offering fixes for has a thicker wave. No fill behind the word, and no key to
the colours on the screen.

| Under | Light | Dark |
|---|---|---|
| spelling, and a name not spelled your way | `#A8201A` | `#F2705C` |
| grammar | `#BC7C00` | `#F0CB6A` |
| commas and capitals | `#6B4BB8` | `#B49AF5` |
| what the editor suggests, which is no slip | ink | ink |

Only what is wrong has a wave. A word that can be right has grey dashes, and the line asks "Are you
sure?" and offers to keep it. Words that say something was done and not by whom ("was broken") have
grey dots: nothing is wrong there, and nothing is offered until they are pressed.

They differ in how light they are and not only in hue, so whoever does not see red from green can
tell them apart. Each has a contrast of 3 to 1 or more on the page.

## The card

What needs more than a line opens as a card in the line's place over the bar. It is as wide as the
column at most, and there is one place for it, so never two. Typing, going somewhere else, a press
outside it and Escape put it away. It never takes the keyboard from the page, and the words it is
about are scrolled out from under it.

| Card | Opens | Shows |
|---|---|---|
| which one | when the word is pressed, from "Meanings" on the line, or as the next thing after an answer | each offer with its drawing, its meaning and an example, 144 px wide; what was written is last and apart |
| who did it | when the dots are pressed | the question, who it may have been, a field for somebody else, and the sentence as it would read |
| other words | from the bar | what could stand there, sorted by what it can mean |
| worth remembering | when the last thing found was answered | the patterns that two or more of the words put right have in common, with the letters that matter underlined |

A drawing is 56 px, in the ink of the words. In a narrow window the words stand under each other.

## Order

Order is the same page with every line cut where the column ends. The caret is where it was,
and you type there. No row is selected and nothing is filled.
