# The design system, on Android

The values are in `design/tokens.css`. 1rem there is 16 dp here; type is in sp. The screens are
`design/android.html` (the app) and `design/widget.html` (the control over other apps).

## Rules

- Structure and type carry it. No colour bars, dots, chips, badges, tinted cards or pager dots.
- Behaviour over text. A label is a word or two. No hints, no explanations, no settings screen.
- The page is the field: tap, type. Nothing to confirm.
- One mark on a word: on a page a straight blue line, 2 dp, 4 dp under the baseline; over other apps
  a thin wave in the colour of the slip. The one being offered has a tint under it, and so has what
  could stand there. A word that was put right lies on `tint`, with no line.
- A question is no mistake: grey dashes under a word that can be right ("Are you sure?"), grey dots
  under the words of a sentence that could say who did it. Neither is brought up while somebody
  types, neither is put right with the others, and the dots are not counted.
- One card at a time. A press on a mark opens it and the keyboard goes away; the cross, Back and a
  press outside close it, and the keyboard comes back to whoever was writing. After a fix the next
  one opens. A second press on the same word is for the cursor.
- Blue means the microphone is open, or that these words are on offer for those. Never both at
  once: offers are put away while the microphone is open.
- What is drawn is ink, 2.5 dp, and half as strong when the pencil is down.
- Waiting to be sent is lighter ink. Out of reach is not a mode.

## Type

Space Grotesk for display (500, 700), Inter for the rest (400, 600). Both are in `design/fonts`.

| Name | Face | Weight | Size / line (sp) | For |
|---|---|---|---|---|
| glance | Space Grotesk | 700 | 40 / 44 | one word, at arm's length |
| said | Inter | 400 | 21 / 32 | what was just said |
| title | Space Grotesk | 700 | 28 / 32 | the document's name |
| heading | Space Grotesk | 700 | 21 / 28 | a section |
| text | Inter | 400 | 17 / 28 | the document |
| name | Inter | 600 | 17 / 24 | a row, a button |
| label | Inter | 600 | 15 / 20 | a tab, a field's name |
| meta | Inter | 400 | 15 / 20 | a line of help |
| small | Inter | 400 | 13 / 16 | a time, a count; tabular figures |

Letter spacing: glance −0.035 em, title −0.025 em, heading −0.01 em.

## Grid and space

Base 4 dp. Four columns, 24 dp at each side, 16 dp gutters. The first column is the margin of a
list (a time); the other three are what it is about.

| Name | dp | Between |
|---|---|---|
| joined | 4 | a name and its line |
| close | 8 | a label and its field, two buttons |
| inside | 12 | an edge and what is in it |
| apart | 16 | one of a kind and the next |
| group | 24 | rows; the side of the screen |
| part | 32 | parts of a screen |
| section | 48 | before a heading |

Top band 56 dp. Bottom row 88 dp, with the control at the right: the same
on the list, where Settings is at the left, as on a page.

## Shape

| Thing | dp |
|---|---|
| least touch target | 48 |
| the one control in the app | 72, ring 3 |
| the control over other apps | 48, ring 2 |
| a field, a row | corner 8 |
| a sheet, a dock | corner 12 |
| a button | fully round |
| a hairline | 1 |

## Colour

| Name | Light | Dark | For |
|---|---|---|---|
| ground | `#F5F6F3` | `#12161E` | the screen |
| sheet | `#FFFFFF` | `#1A2030` | what is written in |
| float | `#FFFFFF` | `#232B3D` | what lies over another app |
| ink | `#18233A` | `#EEF1F6` | what is read; the one filled button |
| soft | `#5A6577` | `#A3ADBE` | what goes with it; waiting; the wave |
| edge | `#858D9B` | `#6B7382` | the edge of a field |
| line | `#DCE1E6` | `#2B3446` | a hairline |
| live | `#2F63B0` | `#8FB1EA` | the microphone is open |
| tint | `#D5E0F0` | `#2C405F` | words on offer, and what could stand there |
| spelling | `#A8201A` | `#F2705C` | the wave under a misspelt word |
| grammar | `#BC7C00` | `#F0CB6A` | the wave under a word that is another one |
| marks | `#6B4BB8` | `#B49AF5` | the wave under a comma, a capital, an apostrophe |
| on live | `#FFFFFF` | `#12161E` | the stop square |
| good | `#1E7A4C` | `#6FD0A0` | the ring, when the field is clean |

Shadow under what floats: 0 6 24 at 16 % of ink, and a 1 dp edge at 12 % (dark: black at 50 %,
edge white at 14 %). `mark` in the tokens is no longer used.

## Parts

- **Top band:** the documents sign at the left, the headings at the right.
- **The control:** a ring with a microphone; filled blue with a square while listening, and with an
  arrow when it is a request, which is sent. Filled ink with the arrow when a note is written. The
  ring is green when nothing was found, and pale when the laptop is out of reach. While the laptop
  works the ring is pale with a line of ink going round it once in 1.7 s, and the microphone gives
  way to three lines of handwriting. After 2.9 s, and not before, a wagtail trots there and wags its
  tail: a short wait stays calm. With animations off it is a written page, and still. The number of
  finds stands on it. Over other apps a pencil stands there when there are none and the laptop has an editor, and all of it comes and goes with
  the keyboard.
- **On this phone:** while the phone itself turns speech into words, a small phone stands in the ring in
  place of the handwriting and the bird. Nothing else says so.
- **The row:** 88 dp. Undo and the pencil at the left, 48 dp signs; the pencil is on an ink disc when
  it is on. Redo is beside the pencil after an Undo, until something is written. All stands beside the control when there are two answers or more to take: the editor's, or else every slip that is sure.
- **A button:** `name`, 48 dp high. One filled in ink per screen at most; the rest are words.
- **Update Erle:** a row of 48 dp in `name`, over the bottom row at the left, only when an update needs
  the writer: `docs/updates.md`.
- **A row in Order:** the time in `small` in the first column, the line in `text`.
- **The card:** above the row, beside the number, 12 dp inside. One of: an offer (the reason, the
  answers, a cross), the note of a request, or why there was no answer and Again.
- **Which one:** words that are mixed up, side by side, 16 apart: a drawing (40, in ink), the word, what
  it means, an example in `soft`. What was written is under a hairline, with Keep. Three at most. On a
  screen that lies down it is beside them, and the example is left out. One that stands alone is 240 wide, not the whole card.
- **Who did it:** the question, who it may have been (one has the tint), a field for a name, and the
  new sentence on the filled button, which changes as a name is chosen or typed. Over other apps
  there is no field: "Someone else" puts "Someone" in the sentence, chosen, to be typed over.
- **Other words:** sorted by meaning, each under what it means. On a page, press a word and "Other
  words" stands in the row; in another app, choose a word; in the review, press one.
- **Worth remembering:** the words that follow the same pattern, 21 sp, their letters in the blue of an
  offer. On a page it is the last card, when nothing is left to answer, and once. In the review it is under the text.
- A card that takes more than a row is as wide as the screen and has the number's place. It is never so
  high that the word is not seen over it; what is more is scrolled to.
- **The strip:** over other apps, 48 dp, on the keyboard's own suggestions, for the word the cursor is
  in: the reason, the answers, a cross. Swept aside it is dismissed, and the word stays.
- **The quick fix:** over other apps, beside the number, 48 dp high and as wide as its words: the first
  find that has one answer, in a word or two why, and how it will read. One press puts it in the field,
  the keyboard stays, and Undo is on the strip for a moment. The cross keeps the word. It waits until
  typing has stopped, and its word has the tint.
- **The review:** over other apps, in the keyboard's place, when the number is pressed. All that is
  sure is put right already. The field is read in 21 sp, lines 36 dp apart; a word that was put right
  is pressed to be the writer's own again. What is not sure is asked about in a strip below. Undo at
  the left takes everything back, Done is the filled one, and drawn down it goes. So it does at a press
  beside it. With a card it is 160 higher, with words worth remembering 96, and then the number and the
  marks in the field are away.
- **The pencil over other apps:** the field in the same place and size, to draw on with one finger and
  scroll with two. The control stands at the lower right, 72 dp, listening from the beginning. Its
  square is blue while the microphone is open and ink when it is not, and nothing is sent before it is
  pressed. Why there was no answer is said beside it in `meta`, and what was drawn stays. The answer is
  a review. Back closes it.
