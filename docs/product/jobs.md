# What Erle is for

Three jobs, in the words of the person it is for. The first is the one that decides everything.

1. **Sound like myself when I write.** Not AI writing for me.
2. **Get thoughts out of my head.**
3. **Structure projects.**

## What follows from each

**Sound like myself.** Every word that lands is a word that was said or written by hand. Erle may
take words out ("um", a word said twice) and put in capitals and punctuation. It never puts in a
word. This is checked without a model (`crates/core/src/yours.rs`) and promised in
`spec/Erle.tla` (YourWords): a cleaner that answers with a word of its own is not used, and what
was heard stands. There is no setting that lets a model write.

**Get thoughts out.** Saying a thing is all it takes. Nothing has to be decided while speaking:
not where it goes, not what it is called. It is kept as it was said, and it can be found again.

**Structure projects.** Order, grouping and headings are decisions, and they are the person's.
They are made afterwards, by hand: with the pen on a map of what was said, or with marks in the
margin of the list. A small model may offer a choice; it never makes one that cannot be seen and
taken back.

## The big model is a copy editor

As in publishing. The author writes; the copy editor reads the manuscript, marks it and asks. The
author answers each mark, and "stet" (let it stand) is always an answer. An editor may
suggest a great deal, including other words and another structure. What an editor never does is
make the change for the author.

| The editor does | The editor does not |
|---|---|
| mark a slip: a name spelled two ways, a date that disagrees with another, a word heard wrong | change anything without a mark |
| suggest another word where one is weak, wrong or said three times | swap a word unasked |
| suggest a restructure: move this section up, split this one, these two say the same thing | move anything unasked |
| query: "you say April here and March above. Which?" | answer its own query |
| keep a style sheet of how you write things: names, numbers, terms | impose a style that is not yours |
| read a photo of a sketch, and handwriting | write a sentence, a join or a summary for you |

That is a copy editor's work, with some of a line editor's and a structural editor's. All of it
arrives the same way: as a suggestion you answer.

So there are two kinds of help, and they are held to different rules.

- **What happens while you speak** is unattended, so it is strict: a word lands only if it was
  said. Words may be taken out, none put in (`crates/core/src/yours.rs`, YourWords in the spec).
- **What the copy editor proposes** is attended: each mark shows what stood and what is offered,
  and nothing changes until you accept it. An accepted mark is recorded as the editor's, and
  can be taken back. An unanswered mark changes nothing.

## What Erle is not for

Writing for you. Summaries. A better sentence than yours, unasked. A copy editor's marks are none
of these.

**Rephrasing is for when you work together.** Mark some words and ask for them shorter, plainer or
another way, and the editor offers that. It is still an offer, the words are recorded as the
editor's when you accept them, and what comes by itself never rephrases.
