------------------------------ MODULE Window ------------------------------
(* One note, written in the Blood window and somewhere else at the same time. `docs/blood.md`
   says what is built; this says what it promises where three programs have to agree: the window
   (`apps/blood`), the desk it asks (`crates/desk`), and the service, over a line that loses things.

   The window has no disk. The desk has one, and writes there before it answers. Either can be
   killed, and the service can be away.

   A text is the set of words in it, as in `Phone.tla`: where they stand is the business of
   `merge.rs` and its tests. Each word is written once, so that a word that is missing or back
   again is seen. Where something that was said goes is a place of its own, 0 or 1.

     WrittenIsKept      a word typed in the window is in the window, at the desk or in the note
                        until it is cut. A window that is killed takes only what the desk had
                        not been handed yet: what was typed since the last pause
     NobodyOverwritten  nothing the window or the desk sends takes away what was written elsewhere
     CutStaysCut        a word cut elsewhere does not come back because the desk sent twice
     SaidIsKept         a recording is at the desk until its words are in the note, or it is silence
     HeardOnce          and its words are in the note once
     SaidWhereAsked     after the paragraph the caret was in when it was said, wherever it is now
     InTheEnd           when nobody writes any more, the window, the desk and the note read the same *)
EXTENDS Naturals, FiniteSets

CONSTANTS Typed, Away, Said,     \* the words there are to write, by where they are written
          MaxCuts, MaxTroubles   \* how often a word is cut; how often a line or a program breaks

VARIABLES
    note, done, heard, placed,   \* the service: the note, the writings and recordings it has taken, and where it put them
    base, now, sent, id,         \* the desk, in memory
    disk,                        \* and what of that is on its disk
    page, seen, asked, caret,    \* the window: what it shows, what the desk last told it, what it waits for, and the paragraph the caret is in
    air, asking,                 \* requests to the service on their way, and the one the desk waits for an answer to
    voices, voiceAir, voiceAsk,  \* recordings at the desk, on their way, and the one waited for
    where,                       \* the paragraph each was said in: kept with the recording
    hearing,                     \* recordings the service is listening to, which takes a while
    ears, silent,                \* whether speech can be read now, and which recordings are silence
    written, cut, awayCut,       \* not in the program: what was ever written, and what was cut, and where
    times, ids, cuts, troubles   \* not in the program: how often it was heard, and what is left to happen

service == <<note, done, heard, placed>>
sheet == <<base, now, sent, id>>
window == <<page, seen, asked, caret>>
voice == <<voices, voiceAir, voiceAsk, where, hearing, times>>
world == <<ears, silent>>
ghost == <<written, cut, awayCut>>
vars == <<service, sheet, disk, window, air, asking, voice, world, ghost, ids, cuts, troubles>>

None == {"none"}                 \* nothing is on its way; no text is this
Waiting == sent # None \/ now # base

\* What was changed from `was` to `mine`, done to `theirs`.
Merge(was, mine, theirs) == (theirs \cup (mine \ was)) \ (was \ mine)

Init ==
    /\ note = {} /\ done = {} /\ heard = {} /\ placed = [v \in Said |-> 0]
    /\ base = {} /\ now = {} /\ sent = None /\ id = 0
    /\ disk = [base |-> {}, now |-> {}, sent |-> None, id |-> 0]
    /\ page = {} /\ seen = {} /\ asked = {} /\ caret = 0
    /\ air = {} /\ asking = {} /\ voices = {} /\ voiceAir = {} /\ voiceAsk = {} /\ hearing = {}
    /\ where = [v \in Said |-> 0]
    /\ ears = TRUE /\ silent \in SUBSET Said
    /\ written = {} /\ cut = {} /\ awayCut = {} /\ times = [v \in Said |-> 0]
    /\ ids = 0 /\ cuts = 0 /\ troubles = 0

\* ── the writer, in the window ────────────────────────────────────────────

\* A key is on the screen at once. It waits for nothing.
Type(w) ==
    /\ w \notin written /\ page' = page \cup {w} /\ written' = written \cup {w}
    /\ UNCHANGED <<service, sheet, disk, seen, asked, caret, air, asking, voice, world, cut, awayCut, ids, cuts, troubles>>

CutHere(w) ==
    /\ cuts < MaxCuts /\ w \in page /\ page' = page \ {w}
    /\ cut' = cut \cup {w} /\ cuts' = cuts + 1
    /\ UNCHANGED <<service, sheet, disk, seen, asked, caret, air, asking, voice, world, written, awayCut, ids, troubles>>

Move == caret' = 1 - caret
    /\ UNCHANGED <<service, sheet, disk, page, seen, asked, air, asking, voice, world, ghost, ids, cuts, troubles>>

\* ── the window and the desk ──────────────────────────────────────────────

\* After a pause the window tells the desk what was typed: how the text read, and how it reads.
\* It goes on taking keys while it waits.
Hand ==
    /\ asked = {} /\ page # seen /\ asked' = {[was |-> seen, now |-> page]}
    /\ UNCHANGED <<service, sheet, disk, page, seen, caret, air, asking, voice, world, ghost, ids, cuts, troubles>>

\* The desk does that change to what it has, writes it down, and answers how the text reads now.
\* If nothing was typed meanwhile, the page reads as the answer does. If something was, the page
\* is left alone, and what is new elsewhere comes with the answer to the next hand: the window
\* never has to put two texts together. That is the desk's work, and the service's.
Take(r) ==
    /\ r \in asked
    /\ LET new == Merge(r.was, r.now, now)
           still == page = r.now
       IN  /\ now' = new
           /\ disk' = [disk EXCEPT !.now = new]
           /\ page' = (IF still THEN new ELSE page) /\ seen' = (IF still THEN new ELSE r.now) /\ asked' = {}
    /\ UNCHANGED <<service, base, sent, id, caret, air, asking, voice, world, ghost, ids, cuts, troubles>>

\* The note was changed elsewhere, and the window is told. If it has something to hand first, the answer to that brings it.
Show == asked = {} /\ page = seen /\ page # now /\ page' = now /\ seen' = now
    /\ UNCHANGED <<service, sheet, disk, asked, caret, air, asking, voice, world, ghost, ids, cuts, troubles>>

\* The window is killed, and opened again. What the desk was not handed goes with it. A word
\* that was cut there and not handed is back.
WindowKilled ==
    /\ troubles < MaxTroubles /\ troubles' = troubles + 1
    /\ page' = now /\ seen' = now /\ asked' = {}
    /\ cut' = (cut \cup {w \in (Typed \cap written) : w \notin now \cup note \cup UNION {r.now : r \in air}}) \ (now \ awayCut)
    /\ UNCHANGED <<service, sheet, disk, caret, air, asking, voice, world, written, awayCut, ids, cuts>>

\* The desk is killed, and started again by the window. It has what is on its disk.
DeskKilled ==
    /\ troubles < MaxTroubles /\ troubles' = troubles + 1
    /\ base' = disk.base /\ now' = disk.now /\ sent' = disk.sent /\ id' = disk.id
    /\ asking' = {} /\ voiceAsk' = {}
    /\ UNCHANGED <<service, disk, window, air, voices, voiceAir, where, hearing, times, world, ghost, ids, cuts>>

\* ── the writer, elsewhere: the phone, an assistant, another window ───────

Write(w) ==
    /\ w \notin written /\ note' = note \cup {w} /\ written' = written \cup {w}
    /\ UNCHANGED <<done, heard, placed, sheet, disk, window, air, asking, voice, world, cut, awayCut, ids, cuts, troubles>>

CutThere(w) ==
    /\ cuts < MaxCuts /\ w \in note /\ note' = note \ {w}
    /\ cut' = cut \cup {w} /\ awayCut' = awayCut \cup {w} /\ cuts' = cuts + 1
    /\ UNCHANGED <<done, heard, placed, sheet, disk, window, air, asking, voice, world, written, ids, troubles>>

\* ── what was typed, to the service ───────────────────────────────────────

\* What is sent, and under which name, is on the disk before it goes. A request sent again is
\* another copy of it, and the first may still be on its way: `copy` tells them apart.
Send ==
    /\ Waiting /\ asking = {}
    /\ LET new == sent = None
           text == IF new THEN now ELSE sent
           name == IF new THEN ids + 1 ELSE id
           r == [was |-> base, now |-> text, id |-> name, copy |-> troubles]
       IN  /\ sent' = text /\ id' = name /\ ids' = IF new THEN ids + 1 ELSE ids
           /\ disk' = [base |-> base, now |-> now, sent |-> text, id |-> name]
           /\ air' = air \cup {r}
           /\ asking' = {r}
    /\ UNCHANGED <<service, base, now, window, voice, world, ghost, cuts, troubles>>

\* A request comes to the service, perhaps long after the desk gave up on it. The answer finds
\* the desk if it still waits for one, and there it can be lost. `told` is how the note reads,
\* or None if the service had done it already.
Arrive(r) ==
    /\ air' = air \ {r}
    /\ LET had == r.id \in done
           new == IF had THEN note ELSE Merge(r.was, r.now, note)
           told == IF had THEN None ELSE new
           keep == now # sent \/ told = None
           b == IF keep THEN sent ELSE told
           n == IF keep THEN now ELSE told
       IN  /\ note' = new /\ done' = done \cup {r.id}
           /\ \/ /\ r \in asking
                 /\ base' = b /\ now' = n /\ sent' = None /\ id' = 0 /\ asking' = {}
                 /\ disk' = [base |-> b, now |-> n, sent |-> None, id |-> 0]
                 /\ UNCHANGED troubles
              \/ r \notin asking /\ UNCHANGED <<sheet, disk, asking, troubles>>
              \/ r \in asking /\ troubles < MaxTroubles /\ troubles' = troubles + 1 /\ asking' = {} /\ UNCHANGED <<sheet, disk>>
    /\ UNCHANGED <<heard, placed, window, voice, world, ghost, ids, cuts>>

\* The desk stops waiting: the service is away. The request may be lost, or still be on its way.
GiveUp ==
    /\ asking # {} /\ troubles < MaxTroubles /\ troubles' = troubles + 1 /\ asking' = {}
    /\ air' \in {air, air \ asking}
    /\ UNCHANGED <<service, sheet, disk, window, voice, world, ghost, ids, cuts>>

Read ==
    /\ ~Waiting /\ asking = {} /\ base # note /\ base' = note /\ now' = note
    /\ disk' = [disk EXCEPT !.base = note, !.now = note]
    /\ UNCHANGED <<service, sent, id, window, air, asking, voice, world, ghost, ids, cuts, troubles>>

\* ── what was said ────────────────────────────────────────────────────────

\* The paragraph the caret is in when speaking begins goes with the recording.
Record(v) ==
    /\ v \notin written /\ voices' = voices \cup {v} /\ written' = written \cup {v}
    /\ where' = [where EXCEPT ![v] = caret]
    /\ UNCHANGED <<service, sheet, disk, window, air, asking, voiceAir, voiceAsk, hearing, times, world, cut, awayCut, ids, cuts, troubles>>

SendVoice(v) ==
    /\ voiceAsk = {}
    /\ LET r == [v |-> v, at |-> where[v], copy |-> troubles] IN voiceAsk' = {r} /\ voiceAir' = voiceAir \cup {r}
    /\ UNCHANGED <<service, sheet, disk, window, air, asking, voices, where, hearing, times, world, ghost, ids, cuts, troubles>>

\* An answer, if anyone still waits for it. `over`: the desk need not keep the recording.
Answer(r, over) ==
    \/ r \in voiceAsk /\ voiceAsk' = {} /\ voices' = (IF over THEN voices \ {r.v} ELSE voices) /\ UNCHANGED troubles
    \/ r \in voiceAsk /\ troubles < MaxTroubles /\ troubles' = troubles + 1 /\ voiceAsk' = {} /\ UNCHANGED voices
    \/ r \notin voiceAsk /\ UNCHANGED <<voiceAsk, voices, troubles>>

\* A second copy waits until the first has been listened to, and then is not listened to.
Listen(r) ==
    /\ \A o \in hearing : o.v # r.v
    /\ voiceAir' = voiceAir \ {r}
    /\ IF r.v \in heard THEN Answer(r, TRUE) /\ UNCHANGED hearing
       ELSE hearing' = hearing \cup {r} /\ UNCHANGED <<voiceAsk, voices, troubles>>
    /\ UNCHANGED <<service, sheet, disk, window, air, asking, where, times, world, ghost, ids, cuts>>

\* Its words go into the note, and reach the window from there as anything written elsewhere
\* does. The window never puts them in itself: then they would be there twice.
Hear(r) ==
    /\ hearing' = hearing \ {r}
    /\ LET words == ears /\ r.v \notin silent
           unread == ~ears
       IN  /\ note' = IF words THEN note \cup {r.v} ELSE note
           /\ heard' = IF words THEN heard \cup {r.v} ELSE heard
           /\ placed' = IF words THEN [placed EXCEPT ![r.v] = r.at] ELSE placed
           /\ times' = IF words THEN [times EXCEPT ![r.v] = @ + 1] ELSE times
           /\ Answer(r, ~unread)
    /\ UNCHANGED <<done, sheet, disk, window, air, asking, voiceAir, where, world, ghost, ids, cuts>>

VoiceGivesUp ==
    /\ voiceAsk # {} /\ troubles < MaxTroubles /\ troubles' = troubles + 1 /\ voiceAsk' = {}
    /\ voiceAir' \in {voiceAir, voiceAir \ voiceAsk}
    /\ UNCHANGED <<service, sheet, disk, window, air, asking, voices, where, hearing, times, world, ghost, ids, cuts>>

EarsStop == ears /\ troubles < MaxTroubles /\ troubles' = troubles + 1 /\ ears' = FALSE
    /\ UNCHANGED <<service, sheet, disk, window, air, asking, voice, silent, ghost, ids, cuts>>
EarsStart == ~ears /\ ears' = TRUE
    /\ UNCHANGED <<service, sheet, disk, window, air, asking, voice, silent, ghost, ids, cuts, troubles>>

\* ─────────────────────────────────────────────────────────────────────────

Works == Hand \/ Show \/ Send \/ Read \/ EarsStart \/ (\E r \in asked : Take(r)) \/ (\E r \in air : Arrive(r))
         \/ (\E v \in voices : SendVoice(v)) \/ (\E r \in voiceAir : Listen(r)) \/ (\E r \in hearing : Hear(r))

Next ==
    \/ Works \/ Move \/ GiveUp \/ WindowKilled \/ DeskKilled \/ VoiceGivesUp \/ EarsStop
    \/ \E w \in Typed : Type(w)
    \/ \E w \in Away : Write(w)
    \/ \E v \in Said : Record(v)
    \/ \E w \in Typed \cup Away \cup Said : CutHere(w) \/ CutThere(w)

Fair ==
    /\ WF_vars(Hand) /\ WF_vars(\E r \in asked : Take(r)) /\ WF_vars(Show)
    /\ WF_vars(Send) /\ SF_vars(Read) /\ WF_vars(EarsStart)
    /\ WF_vars(\E r \in air : Arrive(r)) /\ WF_vars(\E r \in voiceAir : Listen(r)) /\ WF_vars(\E r \in hearing : Hear(r))
    /\ \A v \in Said : SF_vars(v \in voices /\ SendVoice(v))

Spec == Init /\ [][Next]_vars /\ Fair

\* ── the promises ─────────────────────────────────────────────────────────

TypeOK ==
    /\ note \subseteq written /\ page \subseteq written /\ now \subseteq written /\ voices \subseteq Said
    /\ Cardinality(asking) <= 1 /\ (asking # {} => sent # None) /\ Cardinality(asked) <= 1

WrittenIsKept == \A w \in (Typed \cap written) \ cut : w \in page \cup now \cup note
NobodyOverwritten == \A w \in (Away \cap written) \ cut : w \in note
CutStaysCut == awayCut \cap note = {}
SaidIsKept == \A v \in (Said \cap written) \ cut : v \in voices \cup note \cup silent
HeardOnce == \A v \in Said : times[v] <= 1
SaidWhereAsked == \A v \in heard : placed[v] = where[v]
InTheEnd == <>[](page = now /\ now = note /\ voices = {})
==========================================================================
