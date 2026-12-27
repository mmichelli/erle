# Jobs, stories and workflows

The jobs are in `jobs.md`. This maps each to the stories that serve it, the workflow each story
belongs to, the screen that carries it, and how far it has got.

How far: **built** is in the Rust code with tests; **was** is in the old app or Cairn and is to be
carried over; **drawn** is in `design/index.html` only; **idea** is not yet drawn in full.

## Job 1 · Sound like myself when I write

| # | When | I want | So that | Workflow | Screen | How far |
|---|---|---|---|---|---|---|
| 1.1 | I speak a sentence | only my words to land | the text is mine | Speak | Walk, Keyboard, Floating button | built |
| 1.2 | the tidying puts in a word I did not say | it to be refused | I never find someone else's word later | Speak | After · Detail | built |
| 1.3 | a name is heard wrong | it spelled my way every time | I do not fix it twice | Speak | Style sheet | built |
| 1.4 | I have a draft | an editor's corrections, queries, other words and other orders, as suggestions | I get better without being rewritten | Edit | Suggestions, Review sheet | drawn |
| 1.5 | a word is suggested | to keep mine, pick one, or say my own | the choice is mine | Edit | Another word | drawn |
| 1.6 | I finish a document | to see whose words are in it | I know it sounds like me | Edit | Whose words | drawn |
| 1.8 | I type in any app | to see spelling and grammar slips as I type, checked on the phone | I can drop Grammarly | Edit | The control at the edge | core built, screen drawn |
| 1.9 | I want Erle to behave differently | to change a note, or ask an assistant to | the app fits how I write | Set up | The folder | idea |
| 1.7 | I write in another app | the same editor there, only when I ask | messages sound like me too | Edit | Review sheet | drawn |

## Job 2 · Get thoughts out of my head

| # | When | I want | So that | Workflow | Screen | How far |
|---|---|---|---|---|---|---|
| 2.1 | I am walking, phone in pocket | to talk and have it kept | nothing is lost | Speak | The instrument | was |
| 2.2 | I pause mid-thought | it to wait before writing | half a thought is not filed | Speak | Holding a thought | was |
| 2.3 | I glance at the phone | to see it heard me | I trust it and keep walking | Speak | The instrument | drawn |
| 2.4 | the laptop is unreachable | what I say kept on the phone | a dead connection costs nothing | Speak | Documents, no answer | built |
| 2.5 | I am in another app | to speak into its field | I do not type on glass | Speak | Floating button, Keyboard | was |
| 2.6 | I name the assistant | it to act and not type | "Bobby, add…" is not sent to a person | Speak | Answered card | was |
| 2.7 | I am about to leave | to know a walk will work | I do not find out half a mile away | Set up | Checks | was |
| 2.8 | something went wrong | to undo the last thing | a slip costs one press | Speak | Walk | was |
| 2.9 | spelling is hard for me and I have written a message | one tap to put it right | I am understood, and it still sounds like me | Speak | Floating button | built |
| 2.10 | somebody gives me a code to their laptop | to point the camera at it and be in | I type no address and no key | Set up | Settings | built |

## Job 3 · Structure projects

| # | When | I want | So that | Workflow | Screen | How far |
|---|---|---|---|---|---|---|
| 3.1 | I start a known kind of document | its headings from my template | I talk into a plan | Start | New document | drawn |
| 3.2 | I planned on paper | a photo of it to become the headings | the sketch is the plan | Start | From a photo | drawn |
| 3.3 | the walk is over | to see everything said, and hear it | I can settle what I meant | Order | After · Said | was |
| 3.4 | things are in the wrong place | to move them with a finger | the shape is right | Order | After · Shape | was |
| 3.5 | I have the pen out | to mark a place and say what I want there | asking is as quick as marking paper | Edit | The page, pencil on | built |
| 3.6 | the list is not enough | to lay things out as a map | I can see groups | Order | The map | idea |
| 3.7 | I do not know the order | the editor to suggest one | I have something to react to | Edit | Suggestions | drawn |
| 3.8 | I use Obsidian | every document a note in my folder | it is mine, anywhere | Set up | The folder | drawn |

## Workflows

**Set up** (once). Laptop: install, choose the folder, get a key. Phone: can it hear you, where
is the laptop, where else. Then: will a walk work?

**Start** (per document). New document → a template, a photo of a sketch, or blank → start
talking.

**Speak** (many times a day). Press, or it is already on → speak → it holds the thought → words
land: in the document, in the field, or with the assistant → a tick, and one line saying what
was done → undo if wrong.

**Order** (after a walk). After → Said, to check → Shape with a finger →
to writing.

**Edit** (before it goes out). Review → one suggestion at a time → accept, stet, or say your
own → whose words.

## What this shows

- Job 1 is the one with the most that is new, and the least that exists. Only the unattended
  half is built.
- Job 2 mostly exists in the old app. It needs carrying over, not inventing.
- Job 3 has the most open design questions: the pen, the map, the photo.
- Not yet covered by any story: sharing a document with someone else, and reading it back aloud.
