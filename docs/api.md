# What the phone asks the laptop

Everything the app needs from the service, so the app can stay thin. Every request is a `POST`
with the header `X-Erle-Key`. Without the right key the answer is 403 and nothing happens. An
answer that is not 200 is `{"error": "taken", "say": "That name's already taken"}`: `error` is a code
for the app to act on, and does not change; `say` is the sentence to show. The sentences are in
`crates/core/src/words.rs`. A service of 0.1.1 or before sends no `say`, and a path it does not know
is 404 `{}`.

The key says who asks, and so which folder this is about. A guest (`erle add Kari`) may ask for
everything here except what is done to the owner's computer: `/say`, `/type`, `/bobby`, `/follow`,
`/follow/ask`, `/follow/set`, `/editor/ask` and `/update` are 403 `not yours` to them.

A phone gets in with an invitation, `erle://address/key`. It asks before it keeps one. The notes it
has are copies of one person's: with another key they are taken away, and while something is not
sent yet it does not change over. Typed by hand it is the same, and there what waits can be sent along.

## Speaking

| ask | body | answer |
|---|---|---|
| `/say` | a recording | `{"text"}`: typed into the focused window on the laptop |
| `/transcribe` | a recording | `{"text"}`: handed back, typed nowhere |
| `/type` | words | `{"text"}`: typed on the laptop as they are |
| `/doc/say?name=…&after=…` | a recording | the document, with what was said added after block `after`, or at the end. 400 `nothing said` is silence; 503 `not heard` is a recording that could not be read now, to be kept and sent again |

A recording is whatever the phone records (ffmpeg reads it). One that could not be read now is
503 `not heard`, to be kept and sent again; silence is a `text` with nothing in it. What was said is tidied only if
every word of the tidying was said. Said into a document, it is also kept as it was heard in
`Walks/` in the folder.

## Documents

Needs `ERLE_FOLDER`. Without it: 503 `no folder`.

| ask | body | answer |
|---|---|---|
| `/docs` | `{}` | `{"documents": [names], "templates": [names]}` |
| `/docs/find` | `{"words", "near"?}` | `{"found": [{"name", "line"}]}`: the documents with those words in them in any order, or with what the regular expression between slashes finds, each with the line. The best first, 50 at most. With `"near": true`, those that are about it whatever words they use, 10 at most; none if the model is not there. Ask for both, and show the second under the first |
| `/doc` | `{"name"}` | the document |
| `/doc/new` | `{"name", "template"?}` | the new document; 409 `taken` if the name is |
| `/doc/change` | `{"name", "change"}` | the document after the change; 409 and why if refused |
| `/doc/write` | `{"name", "was", "now"}` | what was typed: the note read `was` and is to read `now`. The document; or `{"name", "changed"}` with the note as it stands, and nothing written, if it no longer read `was`. With `"together": true`, for a phone that was away, what was written and what stands are brought together instead, and the answer is always the document. With `"edited": true` as well, what changed is a suggestion that was accepted, and is marked `edited` |

A document in a folder is named with it: `Work/Board paper`. `/doc/new` makes the folder. Hidden
folders, `Templates`, `Walks` and links are never documents.

The document:

```json
{"name": "Board paper",
 "blocks": [{"id": 0, "kind": "by hand", "level": 1, "text": "Ask"},
            {"id": 3, "kind": "said", "level": 0, "text": "the list goes out friday"}],
 "whose": {"said": 5, "repaired": 0, "edited": 0, "by hand": 1},
 "journal": ["add 3 said, 5 words"],
 "note": "# Ask\n\nthe list goes out friday\n"}
```

`note` is the whole note, as it stands on disk.

`level` 0 is everything that is not a heading: a paragraph, a list, a table, a block of code, the
note's properties. Its `text` is exactly what stands in the note, line breaks included. 1 to 3 is a
heading, and its `text` is the title, one line. `kind` is who put the words there. `whose` counts the
words standing, by kind. A block keeps its `id` for as long as it stands.

A change is one of:

```json
{"add":     {"after": 3, "level": 0, "text": "…", "kind": "by hand"}}
{"rework":  {"id": 3, "text": "…", "kind": "by hand"}}
{"move":    {"id": 3, "after": null}}
{"promote": {"id": 3, "level": 2}}
{"cut":     {"id": 3}}
{"undo":    {}}
{"redo":    {}}
```

`after: null`, or no `after`, is first: after the note's properties, if it has them. The
properties are not changed from here ("you can only change properties in the note itself"). Refusals: "you changed that
by hand", "that would add a word you didn't say", "that's no longer there",
"there's nothing to undo", "there's nothing to redo", "there's nothing to add".
`redo` puts back what `undo` took, as long as nothing else has changed since.

## Checking and the editor

| ask | body | answer |
|---|---|---|
| `/check` | words | `{"found": [{"start", "end", "kind", "why", "offers", "sure"}], "passives": [...], "typed"}`. `kind` is spelling, grammar, marks, yours or doubt; a doubt can be right as it stands, so nothing is called wrong and the writer is asked. What is `sure` can be put right with all the others at one press, and nothing else may. One that is found can have `lit` too, the places of the letters in its first offer that the reason is about, and `cards`, `[{"meaning", "example", "drawing"}]`, what each offer means and last what was written means; one that is not known is `null`, and a drawing is an SVG in lines of `currentColor`. `passives` are sentences that could say who did it, `{"start", "end", "at": [from, to], "asks", "who": [{"name", "text"}]}`: the sentence, the words that say it was done, what to ask, and who may have done it with the sentence as it would read. They are no mistakes. `typed` is whether the model that knows which word was meant has read them; while it is being fetched the dictionary answers alone. Nothing leaves the laptop. `start` and `end` count characters, so an emoji is one: Kotlin `offsetByCodePoints`, Swift `unicodeScalars` |
| `/turn` | `{"text", "at", "who"}` | `{"start", "end", "text"}`: the sentence at `at`, and how it reads with `who` as the one who did it. `{}` if it can't be turned round |
| `/others` | `{"text", "start", "end"}` | `{"senses": [{"says", "offers", "puts": [{"start", "end", "text"}]}]}`: other words for one that is right, sorted by what it can mean. `puts` has for each offer what to change in the text when it is taken: "a big day" becomes "an important day" |
| `/learnt` | `{"pairs": [[was, now], ...]}` | `{"lessons": [{"name", "words": [{"word", "lit"}]}]}`: the patterns that more than one of the words follows that were put right |
| `/edit` | words | `{"suggestions": [{"sort", "start", "end", "why", "offers"}]}` |
| `/ask` | `{"text", "marks": [{"start", "end", "to"}], "note"}` | the same, in answer to what the writer asks about the places they marked. `to` is where an arrow points, and may be missing; so may the marks, or the note. 400 `nothing asked` |
| `/doc/edit` | `{"name"}` | `{"suggestions": [{"block", "sort", "start", "end", "why", "offers"}]}` |
| `/editor` | `{}` | `{"editor": {"model", "at"}}`: which model reads, and the machine it is on. `null` for none |
| `/editor/ask` | `{"address", "model", "key"}` | `{}` if that model answers as an editor. It is not kept: that is the settings' work. 502 with why not, such as `the key was refused` |
| `/update` | `{}` | `{"stuck": true}` when a new Erle could not be put in for three days, and the writer has to fetch it |
| `/doc/ask` | `{"name", "marks": [{"block", "start", "end"}], "note"}` | the same as `/ask`, about a document and by its parts: `{"suggestions": [{"sort", "marks": [{"block", "start", "end"}], "from", "was", "why", "offers", "before"?}]}` |
| `/doc/accept` | `{"name", "block", "start", "end", "was", "offer"}` | the document, with that block marked `edited` |

`start` and `end` count characters, inside the text or inside the block. `sort` is `correction`,
`query`, `word` or `order`. A query's `offers` are possible answers and may be none.

An answer to `/ask` is a `query`, a `change` or a `move`, and only about paragraphs with a mark in
them. An offer that is empty leaves the words out. A `move` has no offers: what is between `start`
and `end` goes to stand before `to`.

An answer to `/doc/ask` may be about several parts, and `marks` says which words of each. It begins
`from` characters into the first, counted with the sign of a heading, and `was` is what stands
there. A `move` has `before`: the part it would stand before, or `null` for last. It is taken with
`/doc/accept` and `{"name", "block", "from", "was", "offer"}`, or for a move with `before` and no
offer. Taking one is one change, which `undo` takes back whole. 409 `changed` if it no longer
stands there.

The editor is off unless a model is chosen (`ERLE_EDITOR_URL`, `ERLE_EDITOR_MODEL`): 503 `no editor`. If it did not answer: 502 with why. With `ERLE_EDITOR=1` alone and nobody signed in, or
a key that is not taken: 503 `no sign-in`. On a computer that follows a server it is the
server's. It is the one request that can send words off the laptop. `/doc/accept` is refused
with 409 if the words at that place are no longer `was`, so a suggestion made about an older
text cannot land on a newer one.

## Two computers, one folder

A computer that is not the server keeps its folder the same as the server's, both ways, and
can be written in while the server is out of reach. Its own service does it: start it with
`ERLE_SERVER=<address>` and `ERLE_SERVER_KEY=<the server's key>`, or tell it while it runs.

| ask | body | answer |
|---|---|---|
| `/follow` | `{}` | `{"server", "state", "say"}`: `in step`, or `waiting: <why>`, and `say` is the sentence to show for it |
| `/follow/ask` | `{"server", "key"}` | `{"here": <notes>, "there": <notes>}`, to ask before loads of notes become one folder. 502 with `out of reach` or `the key is not the server's` |
| `/follow/set` | `{"server", "key"}`, or `{}` for none | `{"server"}` |
| `/follow/list` | `{}`, or `{"state": <as last told>}` | `{"folder": <a name of its own>, "notes": {"<name>": <milliseconds since 1970>}, "state"}`: every note, the ones that are not documents too. `{"state", "same": true}` if it is all as it was in that `state` |
| `/follow/text` | `{"name"}` | `{"text", "marks"}`: the note letter for letter, and whose its parts are, or null. 404 `not there` |
| `/follow/write` | `{"name", "was", "now", "marks"}` | written if the note still reads `was` (`""` for none); if not, `{"changed": <what stands>}` and nothing is written |
| `/follow/away` | `{"name", "was"}` | moved to `.trash` if the note still reads `was`; if not, `{"changed": <what stands>}` and nothing is moved |
| `/follow/editor` | `{}` | `{"model", "at"}`: this computer's own editor. 503 `no editor` |
| `/follow/read` | `{"text"}` | `{"suggestions": [{"sort", "was", "offers", "why"}]}`: what it said, for the following computer to let through or not |
| `/follow/hear` | a WAV, 16 kHz, one channel, 16 bits | `{"heard"}`: what this computer's recogniser heard. 503 `not heard` |
| `/follow/clean` | `{"text"}` | `{"text"}`: tidied by this computer's cleaner. 503 `not tidied` |

The last eight are what the following computer asks of the server. It hears with the server's
recogniser and reads with its editor, so those are set up once. It hears with its own, if it has
one, when the server is out of reach.

Every few seconds each note that changed on either side is brought together with the other:
what each changed since they last agreed is kept, and where both changed the same words both
stand. A new note goes to the other side. A note deleted or renamed on one side goes to `.trash`
on the other, unless it was written in there since: then it comes back. If more than half the
notes are gone at once, and not there under other names, they come back too. Every note travels: documents, the style sheet, the editor's brief, templates
and what was heard on walks. Whose words each part is goes with a document, and each
side learns what the other knows about it; undo does not travel. Hidden folders stay where they are. The address is asked over plain HTTP, as inside a VPN.

## Other

`GET /erle.apk` is the app, for a phone to install. There are no pages: the service is spoken
to by apps.

## Said now, heard later

`/doc/say?...&later=1`: if nothing can hear the recording now, the answer is `{"later": true}`, and
the service holds it and tries again until its words are in the document, in the order they were
said. An app that keeps its own recordings, as the phone does, leaves `later` out.

It is on the disk before that is answered, so it is still there if the service stops. When its
words are in the document, or there were none, it is deleted. It is in `erle/held` in
`~/.local/share` (on Windows in `%LOCALAPPDATA%`), for this person alone to read, and never among
the notes. If it cannot be saved there, or another service has the same folder, the answer is 503
`not heard`. It goes only to the folder it was said into. If that is no longer open, or its guest
was removed, it waits until the service starts with that folder again.

## Sent later, landed once

The phone keeps what was said while the laptop was out of reach, and sends it when it can. It
may not learn whether a send arrived, so it sends again. Add `once=<id>` to the query of any
request (8 to 64 letters, digits or `-`, made up by the phone, one for each thing). The first
request with an id that succeeds is done; any later one with the same id does nothing and
answers `{"already": true}`. A request that failed is not remembered, so it can be sent again.

## The notes that say how Erle behaves

`Style sheet`, `Erle/Editor` and `Templates/Writing/<name>`: plain text, written whole. No
other note can be written this way. `/docs` lists them under `notes`.

| Path | Body | Answer |
|---|---|---|
| `/note` | `{"name"}` | `{"name", "text"}` |
| `/note/change` | `{"name", "text", "who"?}` (`who` is `"by hand"` from an app the writer types in) | the note as kept |
| `/note/back` | `{"name"}` | the note as it stood before it was last kept |

## Editing from a phone or another window

A document is on the laptop once. A phone that edits sends the change, and every app that shows
the document sees it: the laptop app within two seconds, another phone the next time it asks.

- **Ask cheaply what changed.** `/docs` answers `"changed": {"<name>": <milliseconds since 1970>}`, and
  `"state"`. Asked with that `{"state"}`, it answers `{"state", "same": true}` while nothing has changed,
  and after that only what did: `{"state", "changed", "gone"}`. A state it no longer knows gets the whole list.
- **A long note is not sent whole.** `/doc` with `"brief": true` is `{"name", "note", "stamp"}`. `/doc/write` takes
  `{"name", "patch": {"of", "at", "cut", "put"}}`: from character `at`, `cut` characters are `put` instead, in the
  text whose SHA-256 is `of`. The answer is `{"same": true, "stamp"}`, or 409 `whole`: send `was` and `now`.
  Read a document again with `/doc` when its number moved.
- **Say what you saw.** Send `"was": "<the part's text as you last read it>"` beside `"change"`
  for `rework`, `cut`, `move` and `promote`. The part is then found by what it read, not only by
  its number. If it reads so no longer: a `rework` is added as a new part beside it and the answer
  has `"beside": true`; anything else is refused with 409 `changed`. Nothing that changed
  elsewhere is written over.
- **Send late, land once.** With `once=<id>`, as above, for changes made while the laptop was out
  of reach. Keep them in the order they were made, send the oldest until it is answered, and read
  the document again only when none wait. A second typing in words that went beside still names
  the old part: it is found by `was`.

`spec/Together.tla` holds these promises for two places writing at once, checked and broken on
purpose; `an_edit_from_the_phone…` in `crates/service/tests/promises.rs` tries them on the service.
