# Erle: the design

Erle is saydesk and Cairn as one program. This is what is wrong with how the two fit together
today, and the shape that fixes it. It follows Elg, Ravn and Svale: one core that decides, thin
views, helper processes for anything written in C++, and promises written as a specification
before the code.

## What is wrong today

Found by reading both repositories and the first Rust stage.

1. **Two services, two doors.** saydesk (port 8439) refuses everything without a key. Cairn (port
   8437) listens on every interface (`0.0.0.0`) and has no key at all: anybody who can reach the
   port can read, rewrite and delete documents in the vault. The phone app keeps four addresses
   (laptop, the same laptop nearby, Cairn, the assistant) and two rules about `http` and `https`.
2. **The phone decides where words go.** The app posts audio to `/transcribe`, reads the words,
   decides whether the assistant was named, and then posts again to `/type` or `/bobby`. The
   decision that matters most (typed into a message to somebody, or handed to something that
   writes to your documents) is made in Kotlin, and made again in Cairn's `speech.py` and
   `bobby.py` with rules that are not the same.
3. **Every rule exists two or three times.** The names table is read by saydesk, by Cairn's
   `repair.py` and by a cleanup script. Where one thing said ends is in the browser client and in
   `Detector.kt`. Speech into prose is `clean` (s1-mini) in saydesk and `repair` in Cairn.
   Transcription is an outside server in saydesk and a resident model in Cairn.
4. **Two opposite promises, and nothing says which applies.** Dictation promises that nothing is
   kept. A walk promises that nothing is lost: raw audio on disk before anything can fail. Both
   are right. Merged into one program they contradict each other unless each request carries
   which one it is under.
5. **"Local" is not true of Cairn.** The audio stays, but the words go to a rewrite model in the
   cloud (deepseek, through `pi`). The README of saydesk says nothing leaves; Cairn's design says
   "local everything except the rewrite model". One program needs one honest sentence.
6. **The document's identity is reconstructed from prose.** Cairn's own `docs/architecture.md`
   says so and designs the fix (the spine). The migration stopped at step 3 of 6: the spine is
   written and tested and wired to nothing.
7. **The assistant is three languages deep.** Python starts `pi` (Node), which loads tools written
   in TypeScript, which call back into the Python service. Each layer was added to remove a
   start-up cost.
8. **Nothing checks any of it automatically.** No CI in either repository, a private key and
   compiled files committed in Cairn, a debug build handed out as the app.

And of the first Rust stage, honestly: it is a faithful port, so it kept faults 2 and 3. It still
has `/transcribe`, `/type` and `/bobby` as three calls the phone strings together.

## The folder

Install asks one thing: which folder. It is an Obsidian vault, the same one Elg uses if you like,
and everything Erle keeps that is yours is a note in it. Nothing of yours is anywhere else.

```
Notes/                      the folder you chose
  Board paper.md            a document: plain Markdown, where you put it
  Walks/
    2026-12-26 0802.md      everything said on one walk, as it was said
  Templates/
    Writing/
      Board paper.md        a kind of document: its headings, in your words
  Style sheet.md            how you write names, numbers and terms
  .erle/                    Erle's own: the journal of what changed, and by whom
```

- **A document is only a note.** It opens in Obsidian, and what is changed there is seen by Erle
  the next time it looks. Erle writes a file whole or not at all.
- **A walk is kept as said.** What is left out of a document is still in its walk.
- **A template is a note you wrote.** Its title is the name of a kind of document and its headings
  are the sections to talk into. "New document" lists them. Nothing in a template is put into
  the document but its headings, which are your words. Elg reads only the notes directly in
  `Templates`, so Erle's sit one folder down and the two do not see each other's.
- **The style sheet is a note.** It is the names table, readable and editable by hand:
  `heard = spelling`, one to a line, as today.
- **The key and the settings are not in the folder.** A vault is often synced, and a key must not
  be. They stay in `~/.config/erle`.
- **The phone has no folder of its own.** It asks the laptop, which has the vault, and keeps what
  has been opened on it ("The list on the phone").

Elg's `vault.rs` (the index) and `templates.rs` (reading the folder) are the code to start from.

## Spelling and grammar, as you type

The control at the edge of the screen shows what is wrong in the field you are typing in, in any
app. It takes the place of Grammarly's button.

- **Checked on the phone, by rules.** `crates/core/src/check.rs` wraps Harper, a grammar checker
  written in Rust (Apache-2.0, English, no model, no network). On a rough sentence here it took
  25 ms and found the misspellings, `its` for `it's` and `their` for `they're`. It did not find
  `wont` for `won't` or a double negative. It is a spelling and grammar check, not an editor.
  Its rules about taste are off (`TASTE` in `check.rs`): "gonna" stays, "very good" does not become
  "excellent", no comma before "and", no longer dashes. A sentence that is not English is not checked.
  Off too are rules that were nearly always wrong in fifty thousand words of recorded talk, and four
  that print the words they read, which would have put them in the service's log (`tests/quiet.rs`).
- **Which word was meant is a small model's.** `crates/tidy/src/typing.rs` and `mending.rs`, on the
  phone as well. It puts two words apart that ran together and one together that was split, and finds
  commas, question marks, apostrophes and small words that are missing. Where a word could be either of
  two or three, or can be right as it stands, it says so, and then the writer is asked and it is never
  put right with all the others.
- **What neither knows is in `crates/writing`:** names and brands, words of many trades, what is shortened
  on purpose, American spelling, medicines that are easily mixed up, and the reason for a fix. It joins
  the dictionary, the rules and the model into one answer. The laptop, the window and the phone all use it.
  It is the same as in Penpal.
- **The style sheet comes first.** A word you have said how to spell is never called a mistake,
  and a name heard wrong is offered your spelling, not the dictionary's nearest word. Harper
  offered "aloha" for a name; the style sheet offers the name.
- **Four kinds, in the screen's words:** Spelling, Grammar, Marks (a capital, an apostrophe),
  Yours (the style sheet).
- **Nothing is changed until a fix is pressed.** The editor, which is the big model, is a separate
  press, and the only step where words leave the phone.
- **How long it takes.** On the laptop, over localhost, release build: 72 words in 15 ms
  (median of 7), 720 words in 28 ms. The first check after starting took 386 ms, so the service
  now does one check as it starts.
- **What this costs.** To check as you type, the accessibility service must be told when the
  text in the focused field changes. The old one listened for nothing. It still never reads a
  password field, reads only the field in focus, and keeps none of it.

Other open-source checkers, and why not: LanguageTool has many more rules and languages, but it
is Java and is run as a server, so it would live on the laptop and the phone would have to send
what you type. nlprule is LanguageTool's rules in Rust, and is no longer kept up. Vale and
proselint check style in prose files, not grammar in a field. Hunspell is spelling only. If
Harper proves too thin, LanguageTool on the laptop is the fallback, for when the laptop answers.

## The document, as built

`crates/core/src/spine.rs`. A document is blocks, each a heading or a paragraph, each knowing who
put its words there: said, repaired, edited (a suggestion you accepted) or by hand. The Markdown
note is rendered from it and stays plain.

- **One way in.** Add, rework, move, promote, cut, absorb, undo. Each returns a new document or a
  reason for refusing.
- **A repair may not bring a word**, and a machine may not write over what was done by hand.
  Accepting an editor's suggestion is the writer writing, and is marked as edited.
- **Editing the note in Obsidian is absorbed.** What still stands keeps its number and whose it
  is; what differs is by hand.
- **Undo takes back Erle's last change, exactly.** It does not reach past a hand edit, and a
  taking back is not itself taken back.
- **The journal has one line for each change and no words**: "rework 4 edited, 6 words to 5".
- **Whose words** is a count of the words standing, by kind.

The service keeps documents in the folder (`crates/vault`), turned on with
`ERLE_FOLDER`:

| ask | answer |
|---|---|
| `POST /docs` | the documents and the kinds of document (templates) |
| `POST /doc` `{name}` | one document: its blocks, whose words, the last journal lines |
| `POST /doc/new` `{name, template}` | a new note, starting with the template's headings only |
| `POST /doc/change` `{name, change}` | one change, or 409 and the reason it was refused |
| `POST /doc/say?name=…` a recording | what was said, added to the document and typed nowhere |
| `POST /doc/edit` `{name}` | the editor's suggestions, each belonging to one block. Headings are left alone |
| `POST /doc/accept` | one suggestion accepted: the block is marked edited, and it can be taken back |

Each document is `Name.md`. Beside it, `.erle/Name.json` holds whose words each block is and
what undo needs, and `.erle/journal.txt` has a dated line for each change, with no words in it.
A note changed in Obsidian is read as it stands the next time it is asked for. Files are written
whole or not at all. A name cannot point outside the folder. With a folder, the style sheet is
`Style sheet.md` in it.

Changes are taken one at a time, so two at the same moment both land.

**What is not touched is written back byte for byte.** A note is read as blocks without losing
anything: its properties, lists, tables, code with blank lines inside, odd spacing and a missing
last line break all come back exactly. A change touches its own block and, where one is needed, a
blank line beside it. Undo puts back every byte. This was wrong at first (a change flattened every
block onto one line) and was found by trying it on a real note; the tests now do that with every
kind of change. Nothing is read or written through a link, since a link can point out of the
folder. The editor is shown running text only: not headings, properties, code, tables or quotes.

What is said into a document is also kept as it was heard, in the day's note under `Walks/`.
`docs/api.md` is everything the phone asks, in one place.

`spec/Document.tla` holds its promises, checked and broken on purpose
like the first.

## Finding, as built

One place to find, and it is the same for a name, a word, a pattern and a subject: **Files**, a field
in the middle of the window with a list under it. There is nothing to choose between.

- **Before anything is typed** it shows where you have been, the last document first, then the
  newest. So its key and Enter go back and forth between two documents.
- **What is typed** finds names at once. Under them comes a new document of that name, then the
  documents with those words in them, in any order, then those that are about it in other words.
  Each comes under what is there already, so nothing moves under your hand.
- **Between slashes** is a regular expression: `/^\d+ kr/`.
- **By meaning** is a small model in ollama on the laptop (`bge-m3`). Of three that know Norwegian
  and English it was the best on twenty made-up notes: 32 of 33 questions found their note, 30 first.
  It was also the only one whose numbers told an answer from no answer, so that a question about
  nothing in the folder finds nothing. A question takes 40 ms on this laptop's processor; reading a
  new folder goes at about three passages a second there, in the background, half of it rests.
- **In the open document** a line over the bar finds the same way, and says which of how many.

| | VS Code | Vim | Emacs |
|---|---|---|---|
| Files | Ctrl+P, Ctrl+Shift+F | Ctrl+P, g/ | C-x C-f, C-x b, C-x p f, C-x p g |
| in the document | Ctrl+F | / (always an expression) | C-s |
| next, the one before | F3, Shift+F3 | n, N | C-s, C-r |
| the list, up and down | arrows | C-n, C-p, C-j, C-k | C-n, C-p |
| the sidebar | Ctrl+B, F9 | gb, F9 | C-x d, F9 |

The sidebar is the folders and nothing else. It hides, stays as it was left, and in a narrow window
lies over the page. A folder shows its fifty newest, and more as you come near the end of them.

Not there: finding in several documents and changing them all, and replacing.

### The list on the phone, as built

- **The phone has the names and dates of everything, and the words of what has been opened on it.**
  Those can be read and written on with the laptop out of reach. The others are in lighter ink then.
- **Newest first, with the dates in the margin.** A date is said once for all that follow, and stays
  at the top while they pass.
- **The folders are words over the list**: where you are, then the folders in it. Back goes out again.
- **A handle at the edge** goes anywhere in the list and says the month. A page longer than three
  screens has the same handle, and there it says the heading.
- **The field finds the way Files does.** Names come from the phone itself, what is inside from the
  laptop. With the laptop out of reach it looks in the words the phone has. What was found opens at
  the place, marked until you type.
- **One row at the bottom**: Undo, the pencil, and the control at the right. The number on the
  control is how many things there are to look at, and is pressed to go through them.
- **The pencil decides where words go.** Off, what is said and written goes into the page. On, it is
  about the page: the square on the control becomes an arrow, for it is sent.
- **A finger draws with the pencil on, and two scroll.** A stylus takes the pencil up by drawing;
  what it only touches is a tap. A circle or a line is about the words in it, a bracket about the
  lines beside it, and an arrow about the paragraph it begins at and the place it points to. A
  stroke never changes the page: it is a mark, and marks are asked about.
- **A request is marks, and what is said or written about them.** It goes to `POST /ask`. The marks
  turn pale, and the page is written on meanwhile. It waits on the phone while the laptop is out of
  reach. The pencil takes it back.
- **Its answers are offered one at a time**, in the order they stand on the page. The first opens by
  itself if nothing was touched since; otherwise there is only the number. First the reason, then
  answers that look like the words they would replace. One that is held is seen in the page until it
  is let go. The cross keeps your words. All takes every answer that has no choice in it, as one
  step for Undo. The pencil, with an offer open, marks its words to ask again.
- **Ask is in the menu over selected words**, with Cut and Copy: the same without drawing.
- **An accepted answer is sent by itself**, so that it is marked `edited` and what you type is not.
- **Offers are put away while the microphone is open**, so that blue says one thing at a time.
- **What is said twice in one place stands in the order it was said**, also when both waited for the
  laptop. The cursor goes on after what was said at it.
- **The page as its headings**: the sign at the top, or two fingers drawn together. A heading is
  pressed to go there, or held and dragged to move its section with all that is in it. It is one
  step for Undo. The numbers are how many paragraphs stand there.
- **Order is made there, by finger**, with the laptop out of reach too. A paragraph under no heading
  is a row of its own, and is dragged under one. A heading is named in the line under the last, and
  the line is ready for the next, so a page can begin with its headings.
- **A document deleted or renamed on the laptop** closes to the list, unless something written or
  said here is still to be sent. Then it stays, and is made again with the words in it.
- **A document opened for the first time is asked for when it is tapped**, not when its page is up.

## The editor, as built

`crates/core/src/editor.rs` holds the rules and calls nothing. `POST /edit` on the service sends
the text to the model and passes on only what the rules allow. `POST /check` is the spelling and
grammar check, and sends nothing anywhere.

- **Any model, set up on the server.** `ERLE_EDITOR_URL` and `ERLE_EDITOR_MODEL`, and
  `ERLE_EDITOR_KEY` if it wants one: whatever speaks the `/v1/chat/completions` that ollama, LM
  Studio, OpenAI, Mistral, OpenRouter and the rest share. A computer that follows a server uses the
  server's, with the server's brief, and has nothing to set up. `ERLE_EDITOR=1` alone still signs
  in as the Claude API does (`ant auth login`, or `ANTHROPIC_API_KEY`).
- **Quick first.** A model on this machine or a private network is asked not to think before it
  answers, which takes about a tenth of the time. It thinks after all when the writer asked for
  something and the quick answer is empty, moves a paragraph, or is about words that are not in the
  text. One reached over https is asked as it comes.
- **Off unless one is chosen.** A model that is not on this machine is the one thing in Erle that
  sends words off it. The service says at the start where they go, Settings says it too, and they go
  in the clear only on a private network.
- **Four sorts, and nothing else is shown:** correction, query, word, order.
- **The model is not trusted.** A suggestion is dropped when its words are not in the text or are
  there more than once, when "another order" brings a word or loses one, when "another word" is
  more than one word, when it lies over another, or when there are already eight.
- **Nothing is changed by it.** The answer is a list of places and offers. Accepting one is a
  separate act, on the phone.
- **Your brief.** `Erle/Editor.md` in the folder, or without one `~/.config/erle/editor.md`
  (`ERLE_EDITOR_BRIEF` names another), is added to what the model is told, and is read again each time. It can narrow what is asked; it cannot widen what is shown.
- **The log has counts, not words.**

On the laptop, as in Penpal:

- **Fix all** takes what the checker is sure of, and that is known only once the model has read the
  text. It is one change, so one Undo brings all of it back. What can be right, and what could be
  more than one word, is left and asked about one at a time. It never takes what the editor suggests.
- **The hint comes by itself, and not while somebody types.** It waits until no key has been pressed
  for 1.2 seconds. Until then the one that is shown may go, but no other comes. After an answer the
  next comes at once. Closed with the cross or Escape it stays closed until the text changes; pressing
  a marked word, or the keys for taking an offer, brings it back. The cross used to mean "keep this
  word", which is now a button that says so.

Not yet done: every test here uses a stand-in for the model, so how a real one answers, how long it
takes and what it costs are not measured. What the editor promises is in `spec/Suggest.tla`.

## The overlay: what others do, and what this does differently

Looked up in December 2026, from product help pages and reviews; not tried side by side.

What recurs in the ones that work (Grammarly's floating button, Wispr Flow's bubble, Samsung's
and Gboard's writing tools, Apple's Proofread):

- The control appears only in a text field, and shows a count.
- One tap accepts or dismisses a small fix.
- Small fixes and rewrites are different modes.
- A rewrite is previewed, applied on purpose, and can be compared with the original and undone.
- It can be parked, snoozed, turned off for one app, and is hidden on sensitive fields.

What people complain of: the bubble covers text or the send button and is hard to move; too
many suggestions, with errors and taste mixed together; a whole text replaced so that what
changed cannot be seen; a flattened voice; and failing silently when an app refuses.

So, in Erle:

- **Three things, kept apart.** Speaking, small fixes, the editor.
- **One tap puts everything right that is sure**: spelling, the wrong one of two words that sound
  alike, apostrophes and the style sheet. Never a better word, only the one that was meant. It is for
  somebody who finds spelling hard and wants to sound like themselves, so what was changed is read
  in the whole message, in the keyboard's place, and any word can be their own again.
- **One fix stands beside the number**, as it will read, for whoever wants just that one: one press, and
  the keyboard stays.
- **One word is offered on a strip on top of the keyboard**, not over the text, when the cursor is in it.
- **The editor is a mode.** The keyboard gives way to a dock, the text stays in view with the
  place marked, and there is one card at a time: a correction, a query, another word, another
  order. None of the products found reviews an editor's suggestions one at a time in another
  app; they replace the text and offer undo.
- **What is swept aside is remembered**, so a word you kept is not raised again in that text.
- **Leaving says what happened**: how many accepted, how many kept, and one press to undo all.
- **A refusal is said in words**, with the fixed text offered to paste.

### Where the control sits

It places itself, from what the accessibility service can see: the focused field, the keyboard's
window, and the buttons on the screen.

1. **By the field.** Just above its start, at the left edge, which is away from Send. In a field
   that fills the screen, in the lower right corner, where lines seldom end.
2. **Not on a button.** It goes up until it is clear.
3. **Your place wins.** Drag it and that place is remembered for that app.

Where an app tells the service nothing about its field there is no control. Web pages tell of
their fields but not of their letters, so they have the number and the strip and no waves.

A wave lies on the word it was made for, or it is not there. Its place is asked of the field, for
the text and the frame as they are now. A key, the field scrolling inside itself, growing or
moving, and the keyboard coming or going take the waves away at once, and their places are asked
for again: and twice more within a good half second, for an app that moves its letters after it
has said that its text changed. Some fields say where a letter would be if the field had not
scrolled inside itself. One is found out when the letter just typed is said to be outside the
field, and from then on it has waves only while all of its text is in view (`Underlines.kt`,
`UnderlinesTest`).

### The control, as built

`Inserter.kt` reads the field and writes in it, `Bubble.kt` decides, `Place.kt` places. Tried in
an emulator, in a messages app and in web pages; not on a real phone.

- **Fast.** Measured in the emulator: a finished word is marked about 0.13 s after the key, of
  which 0.12 is waiting for the next key. A fix stands in the field 6 ms after it is tapped.
- **What leaves the phone.** What is said, and a field that was held for the editor. Checking is
  done by the phone's own helper, and nothing it reads is written down.
- **A fix sets the whole text of the field,** which is what Android offers. If the app does not
  take that, the word is selected and pasted over, and if not that, the text is copied and the
  strip says so. Setting it may drop bold and the like in a field that has them.
- **The windows belong to the accessibility service,** because no other kind may lie over the
  keyboard.

Risks to check on a real phone:

- Android limits what an accessibility service may be used for. Play's policy does not count a
  writing assistant as an accessibility tool, Android 13 and later make it harder to switch one
  on for an app installed from a file, and a report says Android 17's Advanced Protection turns
  such services off. Erle is installed from a file, for one person, so the first two are steps
  in Set up; the third needs confirming.
- Changing part of a field without losing the cursor is not the same in every app.
- The keyboard form is the fallback where the overlay is not allowed, and on iOS the only form.

## Malleable: the app is adjusted by notes, and an assistant can adjust it

How Erle behaves is not compiled in where it can be a note. Everything below is a plain file in
the folder, so you can change it in Obsidian, and so can an assistant you ask.

| What | Where | Changes |
|---|---|---|
| Kinds of document | `Templates/Writing/*.md` | the headings a new document starts with |
| How you write things | `Style sheet.md` | names, numbers, terms; what is never a mistake |
| What the editor looks for | `Erle/Editor.md` | its brief, in your words: "leave my short sentences alone" |

An assistant reaches these through `erle mcp` (`crates/mcp`), built as Elg's is: a server on
standard input and output for Claude or any client that speaks the protocol.

```
erle mcp --folder ~/Notes        # or ERLE_FOLDER
```

| tool | does |
|---|---|
| `list` | documents, templates, and the notes that adjust Erle |
| `read_document` | one document, with whose words each block is |
| `create_document`, `write_document`, `remove_document` | a new one, from a template or a text; the whole of one; one to `.trash` |
| `add_block`, `rewrite_block`, `remove_block` | one paragraph or heading |
| `move_block`, `set_heading`, `undo`, `redo` | the order; what was done |
| `add_spelling`, `remove_spelling` | names and words Erle should know |
| `read_note`, `write_note`, `take_back_note` | the style sheet, a template, the editor's brief |

It can write in documents, since the owner asked for that. Its words are marked `edited`, never
as said or typed. A change says what was read first, so what the writer changed meanwhile is not
written over. It cannot write what was said on a walk, the journal, or anything outside the folder,
and it cannot set the key, an address or a command. Every change is a line in the journal and can
be taken back.

Not built: a note for what is checked, one for the pen's marks, and one for the assistant's name.

What is not malleable: that words nobody said are marked as such, the key, and what leaves the phone.

## Phones: Android and iOS

One Rust core, called as a library by both apps, so the rules are written once. The views differ,
because the two systems allow different things.

| | Android | iOS |
|---|---|---|
| Speak, Order, Edit in the app | yes | yes |
| Walk with the phone in a pocket | a foreground service | background audio |
| The pen | S Pen and others | none on a phone; Pencil on an iPad |
| A control over other apps | yes | **no**: iOS does not allow it |
| Check the field you type in, in any app | yes, through accessibility | **only as a keyboard** |
| Speak into another app's field | yes | **not from a keyboard**: an iOS keyboard cannot use the microphone |
| Home screen, lock screen | widget, tile | widget, Control Centre, Action button |

So on iOS the "Elsewhere" screens become a keyboard that checks spelling and grammar, and
speaking happens in Erle itself or from the Action button, with the words copied or shared
across. That is a real difference in what the product can do, not a detail.

The iOS app needs a Mac to build. This repository's checks can build and test it on a Mac
runner; it cannot be built or tried where this design was written.

### Who listens, as built on Android

The laptop when it can be reached, and otherwise the phone's own speech recognition. Nobody is asked
to choose. `Hearing.kt` chooses, `Ears.kt` is the phone's recogniser, `Held.kt` what was said into
documents and waits.

- **Only on the phone itself.** Android's other recogniser may send the voice to a company, and is not
  used. Without the first, or before Android 13, which is when it can be given a recording, what is
  said waits for the laptop. It is given Erle's recording and never the microphone.
- **The laptop is looked for while you talk.** Its door is knocked on, for 2.5 seconds at most and with
  nothing said, so that nobody waits for it afterwards. While its answer is waited for it is looked for
  again every 3 seconds.
- **Once.** Into a field the words come from whoever answers first, and a later answer is dropped. Into
  a document the phone's words stand in the page as if typed, the recording is gone then, and the
  laptop is never given it: what you change stays changed. If all of a recording went out and no answer
  came, the laptop may have written it, so it waits for the laptop. What was meant to be typed on the
  laptop goes into today's note.
- **All of it or nothing.** If the phone stopped before the end, the recording waits for the laptop.
- **The language** is the phone's own. With more than one in use, the phone's words are taken only if it
  says which was spoken (Android 14) and that is the one it listened in. Norwegian is never written
  down as English words.
- **What differs from the laptop:** names are spelled from the style sheet, and "um" and "uh" go in
  English. False starts and words said twice stay, because the model for that is not on the phone.
  Marks, capitals and figures are the recogniser's.

`Phone.tla` does not have the phone as a listener yet. `HeldTest.kt` tries the same two promises,
SaidIsKept and HeardOnce, with everything going wrong in random order.

## Public

The repository is public and under the MIT licence, as Elg is. Nothing personal is in it: test
names are invented, and the key, addresses and the folder's path are settings, never files here.

## The website

In this repository, in `site/`, as in Elg and Ravn. It shares `design/tokens.css` and the fonts with
the app, so the two cannot drift apart. It is published to erle.michelli.no by
`.github/workflows/site.yml`.

## What the sister projects already have

Elg is the same technology pointed at meetings. Most of what the helpers below need exists
there, or in Ravn, written and checked. Erle takes it and does not write it again.

| Erle needs | Already there | In |
|---|---|---|
| `erle-ears`, one clip at a time | an engine that is handed a recording and prints what it hears as lines of JSON | `ravn/crates/engine` |
| `erle-ears`, live with words while they are said | microphone, voice detection, Parakeet, and a fall-back to a service with the OpenAI shape | `elg/crates/engine` |
| a model that decides and never writes | `elg-checker`: two small models turn text into numbers, a few trained weights on top decide. "It never writes, only scores." | `elg/crates/checker` |
| a model that writes prose, if that is ever turned on | `elg-writer`: llama.cpp and one small model file | `elg/crates/writer` |
| the core as a helper for a native app | one JSON object per line, the whole state in every reply | `elg/crates/service` |
| notes as plain Markdown in a vault | the vault index and crash-safe storage | `elg/crates/core` (`vault.rs`) |
| an assistant that can look after it | an MCP server that reads and changes what is on disk, and cannot set a command or an address | `elg/crates/mcp` |
| real runs checked against the specification | traces, and the scripts that drive the apps | `elg/spec` |

What Erle has that Elg does not: a phone, words that land in another window or on another
machine, the door that guards that, and a document changed by voice.

Two things follow.

- **The decider is `elg-checker`'s kind, not a language model.** It scores each choice the core
  offers. Its weights are fitted to examples (`crates/checker/train/fit.py` in Elg), and Cairn's
  recorded walks are the examples: what was said, and where it ended up.
- **The engine is shared by copying today.** Elg, Ravn and Svale each carry their own. Erle would
  be the fourth copy. Start from Ravn's, which is the nearest fit; when it is in, the four are
  worth making one.

## The shape

This is the shape it is meant to have. Of it there is the core, the vault, the one door and
`erle-phone`. Not built: `erle-ears`, `erle-writer` and `erle-voice`, the one call (section 2) and
the one stream (section 5). What there is today is under Layout.

```
 phone                                    laptop
 ─────                                    ──────
 apps/android   Kotlin: screens, mic,     erle            one port, one door
   │            widget, keyboard            │
   │ lines of JSON                          ├─ core        decides everything
   ▼                                        ├─ store       vault, journal, timeline
 erle-phone    the core, as a helper       │
   core         process on the phone        │ lines of JSON, one helper process each
   │                                        ├─ erle-ears    speech into words   (C++)
   │  one protocol, over the VPN            ├─ erle-writer  words into prose    (C++ or remote)
   └────────────────────────────────────────┴─ erle-voice   prose into speech   (C++)
```

### 1. One unit: the utterance

Everything either program does starts with one thing said. So there is one message for it, and
the sender says where it was said, not what to do with it:

```rust
struct Utterance { id: Id, audio: Audio, said_in: Place }

enum Place {
    Field,            // the keyboard or the floating button: the words belong in the phone's field
    Desk,             // the widget or the tile: the words belong in the laptop's focused window
    Walk(Document),   // the walk: the words belong to a document
}
```

### 2. One decision, made once, in the core

```rust
fn route(place: &Place, heard: &str, names: &Names) -> Route

enum Route {
    Insert,     // back to the phone, into its field
    Type,       // into the laptop's focused window
    Ask,        // the assistant was named: answer, and type nothing anywhere
    File,       // "note ...": into the document, as said
    Edit,       // a thought for the open document
    Silent,     // heard, kept if on a walk, and nothing done
}
```

One pure function with one table of tests, in place of `Names.kt`, `speech.gate` and `bobby.py`.
The phone gets back one `Outcome` and does what it says. `/transcribe`, `/type` and `/bobby`
become one call, with one round trip.

### 3. Keeping is part of the type

```rust
enum Keep { Nothing, Everything }

impl Place { fn keep(&self) -> Keep }   // Field, Desk: Nothing.   Walk: Everything.
```

`Nothing`: the recording lives in a value that deletes it when dropped, and the log counts words.
`Everything`: the raw audio is on disk before it is heard, and the transcript is only ever added
to. No flag scattered through the code can get this wrong, because code that handles a walk and
code that handles dictation are given different types.

### 4. One door

Every request carries the key, the document endpoints included. Localhost unless told otherwise.
One address on the phone (plus the nearby one, chosen by the core). `spec/Erle.tla` already says
this for dictation; it is extended to everything.

### 5. One stream back

The phone asks `/health` every second and holds a long request on `/speech` for audio. Both become
one stream of events from the laptop: `Heard`, `Changed`, `Say(audio)`, `Needs(question)`,
`State`. The walk screen draws what arrives.

### 6. The document is the spine

Finish what Cairn's architecture document designed. The spine is the truth; the Markdown in the
vault is rendered from it and stays plain.

```rust
struct Block { id: BlockId, kind: Kind, level: u8, text: String, gap: String }
enum Kind { Said, Repaired, Edited, Hand }       // who put the words there

enum Op { Add, Rework, Move, Promote, Cut, Absorb, Answer, Undo, Redo }
fn apply(spine: &Spine, op: &Op) -> Result<Spine, Refused>     // pure
```

The model never edits text. It proposes an `Op`; the core refuses one that does not name exactly
one block. Every applied `Op` is a line in the journal. Undo takes back
the last `Op` in the journal, so it cannot reach past Erle's own work or over a hand edit.

### 7. Engines are helper processes

As in Elg: each speaks lines of JSON on standard input and output, each is the only place its
C++ runs, and each has a scripted stand-in so every test and every specification run works with
no model.

| helper | does | today |
|---|---|---|
| `erle-ears` | speech into words, as said, "um" included | parakeet in Python; canary over HTTP |
| `erle-writer` | words into prose; proposes `Op`s | words into prose is `crates/tidy`, in the service itself; `pi` and deepseek |
| `erle-voice` | prose into speech | piper in Python |

Each can also be "somewhere else over HTTP" (the first stage does this for ears and writer). A
writer that is not on this machine is a setting, off by default, and the start-up lines say that
the words leave, the way `ERLE_LOG_TEXT` says the words are logged.

### 8. The phone is a view

`apps/android` keeps what only Android can do: the screens, the microphone, the widget, the tile,
the keyboard, the accessibility service. Everything it decides today moves into the core, which
runs on the phone as `erle-phone`, a helper process the app starts and talks to in lines of JSON:
where one thing said ends, whether the assistant was named, which address is nearer, what waits
in the outbox through a dead zone, what the walk screen shows.

Today `erle-phone` checks spelling and grammar and nothing else; the rest is still in Kotlin. The
app starts it from its native library folder, which keeps the rule of the sister projects (no FFI,
no `unsafe`). It is tried in an emulator, not on a real phone. If it does not hold there, the
fallback is the same core behind a generated binding, which costs that rule in one crate.

## Layout

```
crates/core      what Erle knows and decides: door, names, checks, the editor's rules, spine, merge, find
crates/vault     the folder: notes, the journal, whose words
crates/tidy      takes the "um"s out of speech
crates/service   `erle`: the laptop service
crates/mcp       `erle-mcp`: what an assistant may do
crates/phone     `erle-phone`: the core as a helper for the Android app
crates/gtk       `erle-app`: the laptop app, on Linux and Windows
apps/android     the Android app, in Kotlin
apps/mac         the Mac app, in Swift
spec/            the promises, below
packaging/       Linux and Windows: the user service, the package, the installer
```

## What is promised, and where it is written

| specification | promises |
|---|---|
| `Erle.tla` | no key, no keys; too big is refused; one place; said is not lost; nothing kept, but for what `Held.tla` is about; nothing written down; names your way; answered in the end |
| `Document.tla` | no block holds a word that is nobody's but a machine's; a machine never changes what was done by hand; undo and redo are exact, and undo does not reach past a hand edit |
| `Together.tla` | two places write in one note: nothing is written over that its writer had not read; sent twice is written once; nothing typed out of reach is lost; what you typed over is gone |
| `Phone.tla` | the phone sends a note whole over a line that loses things: nothing typed or written at the desk is lost; what was cut stays cut; a recording is kept until it is in the note, and is there once; both come to read the same |
| `Follow.tla` | two computers, one folder: nothing typed is lost; what was cut stays cut; a note taken away stays away; the two come to read the same |
| `Whose.tla` | whose words they are, on two computers: what one of them knows is not forgotten, and both count the same |
| `Suggest.tla` | what is suggested while you write: nothing is sent with no model chosen; what was turned down is not offered again; what is shown changes only when you do something, or are answered |
| `Held.tla` | what is said while nothing can hear it: it is in the document once, in the order it was said, where it was said, also when the service is stopped meanwhile; the recording is on the disk until then and no longer |
| `People.tla` | several people on one server: what each writes is in their own folder; only the owner reaches the owner's computer; a key taken back opens nothing |

Two are not written yet. `Route.tla`: every utterance has exactly one route, and a sentence for a
person never reaches the assistant, or the other way round. `Walk.tla`: nothing said on a walk is
lost through a dead zone, a restart or a full disk, nothing is heard twice, and order is kept.

A change to a rule changes its specification first, each has deliberate breaks that must be
caught, and the real programs are run against them with the stand-in engines.

## Order of work

Each step leaves something that runs.

1. **Done:** the laptop end of dictation, with its specification.
2. **Try the helper process on a real phone.** So far it is tried in an emulator.
3. **The protocol and `route` in the core**, with `Route.tla`. The service answers one call; the
   three old ones stay for the old app until step 4.
4. **The Android app as a view** over `erle-phone`. The app is there; most of what it decides is
   still its own.
5. **A walk that only captures:** segments, raw audio first, ears, timeline, the outbox, the
   event stream. `Walk.tla`. No model is needed, and it is already useful.
6. **Done:** the spine, `Op`s, the journal and undo. `Document.tla`. Hand edits absorbed.
7. **The writer and the voice.** Settling a thought, repair, review levels, earcons.
8. **Retire the Python**, and the browser client with it.

## Decided

What Erle is for is in `docs/product/jobs.md`. The first job, sounding like yourself, decides the
rest of this list.

- **English only, for now.** One language in the recogniser, the cleaner, the names table's rules
  and every screen. Nothing is built that assumes there will never be a second, and nothing is
  built for one.
- **Nothing lands unattended that was not said.** While you speak, the cleaner may take words out
  and put punctuation in; an answer with a word of its own in it is not used
  (`crates/core/src/yours.rs`, and YourWords in `spec/Erle.tla`).
- **The big model is a copy editor.** It marks, queries, suggests other words and suggests restructures; it applies none of them. Each mark is an
  `Op` that waits: it holds what stood and what is offered, and it is applied only when accepted.
  "Stet" refuses it. An accepted mark is journalled as the editor's, so the document always knows
  which words are yours as said and which you let an editor correct. It keeps a style sheet (the
  names table, grown: names, numbers, terms as you write them).
- **A small model decides the small things.** Of `elg-checker`'s kind: which `Route`, which block,
  while walking. The line between the two is cost and whether the words may leave the laptop.
- **Structure is the person's, made by hand.** Groups, headings and order are made with a finger,
  in the page seen as its headings: at once, and with the laptop out of reach. The pen asks. A
  stroke can be misread, so it does not move or cut anything itself: a model answers with offers,
  and the person decides.
- **Every decision is one line, and can be taken back.** What was chosen is shown in words
  ("Filed under Pricing", "Left out") beside the sentence it was about, on the phone and in the
  journal. See `design/index.html`.

Looked up, not yet tried on the phone (December 2026):

- The pen is told from a finger by the system, and `androidx.ink` draws with low delay. Circle,
  strike, arrow and bracket can be told apart by plain geometry, with no model.
- Handwriting into a text field is done by the phone's keyboard on Android 14 and later. Whether
  that keyboard works with no network is not known. So a heading keeps its ink as well as its
  letters.
- Tried since: `crates/phone` runs as a helper process on Android 15 (emulator) and checks
  spelling with no laptop. It loads in 0.7 s, then takes about 1.5 ms a line. Not yet on a real phone.
- The Rust core can run on the phone as a helper process, as Syncthing does, but Android may
  kill such a process in the background. Calling the core as a library inside the app is
  sturdier. This changes "the phone is a view" from a helper process to a library, with the same
  messages.
- Nothing found compares a map with margin marks on a phone. Outlining has better evidence than
  clustering for writing, a list needs no panning, and brackets and arrows are marks people
  already know. That is why margin marks come first.

Not yet measured: how small the deciding model can be. Cairn's recorded walks are the test:
replay them, and count the decisions a person would have made differently.

## What this does not decide

- Which small model the writer is. It has to choose from a list reliably; it does not have to write.
- Whether `erle-ears` is parakeet in the process (as Ravn and Elg run it) or stays a service
  over HTTP for the GPU model. The protocol is the same either way.

## Native only

Decided: no web interface in this project. Every screen is a native app, and the service is
something apps speak to, not something a browser opens.

| where | built with | state |
|---|---|---|
| Android | Kotlin, a thin view over the service and the shared Rust (`crates/phone`) | `apps/android` |
| Linux, Windows | GTK 4 in Rust (`crates/gtk`, binary `erle-app`), as Elg's is | built and tried in its real window on every push |
| Mac | SwiftUI (`apps/mac`) | built and tried on every push. Not signed |
| iOS | native, later | not started |

Decided: the laptop app does everything the phone app does, and more. On a laptop there is a
keyboard and room, so beyond the phone's speaking, documents, order, checks and editor it also
has writing by hand, the whole document in view with the order beside it, templates and the
style sheet, and setup of the service itself.

| | phone | laptop | built on the laptop |
|---|---|---|---|
| speak into a document | yes | yes, with the laptop's microphone | yes, tried with a stand-in for the microphone |
| speak into another app | the overlay | types into the focused window | yes: `erle-app say` on a shortcut |
| read documents, whose words | yes | yes | yes |
| new document, from a template | yes | yes | yes |
| change the order, headings | yes | yes | yes |
| write and correct by hand | a little | yes | yes: the document is one page to write on |
| spelling and grammar | yes | yes | yes, all that is sure at once, or one at a time; on the phone itself |
| the editor, one suggestion at a time | yes | yes | yes, tried against a stand-in service |
| undo | yes | yes | yes |
| templates, style sheet, editor's brief | no | yes | yes: written as plain text, kept when you leave it, put back if wanted |
| ask about words, and get an answer to take or leave | yes, with the pen too | yes | yes, by hand or by voice |
| set up the key, the folder, the editor | the folder | all of it | yes. The key is made on first setup |

The laptop app is the client of the service on the same machine: the folder's documents, whose
words they are, the editor's suggestions one at a time, setup (the key, the folder, the editor
on or off) and whether the service is running. It uses `erle-core` and `erle-vault` directly for
documents, so they work with the service stopped.

As built: the document is one page. Click anywhere and type; it is written down half a second
after the last key, and undo and redo are the page's own. Markdown is shown as it reads: the
signs (`##`, `**`, the address of a link) show only on the line the cursor is on, and the
note's properties are not shown. The page holds the note character for character
(`crates/gtk/src/marks.rs` only says how each looks), so nothing is written that was not typed.
Enter begins a new paragraph, the next item of a list or a line of code; Shift+Enter is a line
break. What the checks find is underlined, and the one nearest to the cursor is offered on above
the bar. The keys for moving a part, making it a heading and cutting it work on the part the
cursor is in. What somebody else writes in the note meanwhile is brought in around the cursor,
line by line and then word by word (`crates/core/src/merge.rs`); where both changed the same
words, both stand. Tried by driving the
real window with clicks in a virtual display. Speak and Editor go through the service on the
same laptop, found from its own settings file (`~/.config/erle/env`); everything else the app
does itself. Speak records with `pw-record`, `arecord` or `ffmpeg`, whichever is there. Typing into another app is `erle-app say` on a shortcut of the desktop's. The key is made by the app on first setup ("Set it up"); nobody types one. It needs `libgtk-4-dev` and
`libadwaita-1-dev` to build.

**The same flow as the phone, in one window.** Speak is the round button in the bar, and Suggest
stands beside it. The actions are the menu at the top right, and documents are found from the top of
the sidebar. Speak opens the microphone and what is said is added to the document. Order is
in the actions, and in the bar only while it is on. It shows each part on one line so a long document can be put in order, with the same keys. Suggest
is there, and asking is in the actions, only when an AI is set up. It asks the editor (the phone calls it Edit; here the document itself is edited), and its suggestions are answered one at a time. Once a model is chosen, the editor also reads what was just written, by itself, when the writing pauses. Unlike the phone they are not
three screens: the document stays where it is.

**The server is truth.** Where the service keeps a folder, the service alone writes its
documents and the notes that say how Erle behaves. The laptop app asks it for every change and
every new document, as the phone does, and shows what the folder then holds. What is typed goes
the same way (`/doc/write`), and is not written if the note has changed since: it is brought
together with the change first. The folder stays yours to edit, in Obsidian or anything else, and
the service takes what it finds there as written by hand. If the service is not running, work
goes on: the app writes the folder itself, and the service finds it there when it is back.

**Sync, without a second copy to fight over.** A document exists once, as a note in the folder
on the laptop. The laptop app shows a change made elsewhere within two seconds. The phone is
often out of reach of the laptop, on a walk. Then it keeps what was said, in order, each thing
with an id, and sends it when the laptop answers again; the service does each id once
(`once=` in `docs/api.md`). What the phone shows meanwhile is the document as it last saw it,
with what is waiting marked. So opening the laptop app after a walk shows everything said on
it. The phone never changes a document on its own, so there is nothing to merge.

The laptop app's grid, type, hierarchy, actions bar and keys are in
`docs/design-system-desktop.md`.

The service used to serve one page, for installing the phone app. It is gone; `/erle.apk` hands
out the app itself. The project's website and the design page are about Erle, not part of it.
