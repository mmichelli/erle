------------------------------ MODULE Phone ------------------------------
(* One note, written on a phone and at the desk at the same time, over a line that loses things.
   What `Shelf.kt`, `Sheet.kt` and `Page.kt` do on the phone, and `/doc/write` and `/doc/say` do
   on the laptop.

   A text is the set of words in it: where they stand is the business of `merge.rs` and its
   tests. Each word is written once, so that a word that is missing or back again is seen.

     TypedIsNotLost     a word typed on the phone is on the phone or in the note until it is cut
     DeskIsNotLost      nothing the phone sends takes away what was written at the desk
     CutStaysCut        a word cut at the desk does not come back because the phone sent twice
     SaidIsKept         a recording is on the phone until its words are in the note, or it is silence
     HeardOnce          and its words are in the note once
     InTheEnd           when nobody writes any more, the page and the note come to read the same *)
EXTENDS Naturals, FiniteSets

CONSTANTS Typed, Desk, Said,     \* the words there are to write, by where they are written
          MaxCuts, MaxTroubles   \* how often a word is cut; how often the line or the app breaks

VARIABLES
    note, done, heard,           \* the laptop: the note, and the writings and recordings it has taken
    base, now, sent, id,         \* the phone, in memory: Sheet
    disk,                        \* and what of that is on its disk
    page,                        \* what the screen shows
    air, asking,                 \* requests on their way, and the one the phone waits for an answer to
    voices, voiceAir, voiceAsk,  \* recordings on the phone, on their way, and the one waited for
    hearing,                     \* recordings the laptop is listening to, which takes a while
    ears, silent,                \* whether speech can be read now, and which recordings are silence
    written, cut, deskCut,       \* not in the program: what was ever written, and what was cut, and where
    times, ids, cuts, troubles   \* not in the program: how often it was heard, and what is left to happen

laptop == <<note, done, heard>>
sheet == <<base, now, sent, id>>
voice == <<voices, voiceAir, voiceAsk, hearing, times>>
world == <<ears, silent>>
ghost == <<written, cut, deskCut>>
vars == <<laptop, sheet, disk, page, air, asking, voice, world, ghost, ids, cuts, troubles>>

None == {"none"}                 \* nothing is on its way; no text is this
Sheet == [base |-> base, now |-> now, sent |-> sent, id |-> id]
Waiting == sent # None \/ now # base

\* What was changed from `was` to `mine`, done to `theirs`.
Merge(was, mine, theirs) == (theirs \cup (mine \ was)) \ (was \ mine)

Init ==
    /\ note = {} /\ done = {} /\ heard = {} /\ base = {} /\ now = {} /\ sent = None /\ id = 0 /\ page = {}
    /\ disk = [base |-> {}, now |-> {}, sent |-> None, id |-> 0]
    /\ air = {} /\ asking = {} /\ voices = {} /\ voiceAir = {} /\ voiceAsk = {} /\ hearing = {}
    /\ ears = TRUE /\ silent \in SUBSET Said
    /\ written = {} /\ cut = {} /\ deskCut = {} /\ times = [v \in Said |-> 0]
    /\ ids = 0 /\ cuts = 0 /\ troubles = 0

\* ── the writer, on the phone ─────────────────────────────────────────────

\* A key changes the page. What came from the laptop may be in the sheet and not on the page yet:
\* the change is done to the sheet, and the sheet is not made to read as the page does.
Key(new) ==
    /\ page' = new
    /\ now' = Merge(page, new, now)
    /\ UNCHANGED <<base, sent, id>>

Type(w) ==
    /\ w \notin written /\ Key(page \cup {w}) /\ written' = written \cup {w}
    /\ UNCHANGED <<laptop, disk, air, asking, voice, world, cut, deskCut, ids, cuts, troubles>>

CutHere(w) ==
    /\ cuts < MaxCuts /\ w \in page /\ Key(page \ {w})
    /\ cut' = cut \cup {w} /\ cuts' = cuts + 1
    /\ UNCHANGED <<laptop, disk, air, asking, voice, world, written, deskCut, ids, troubles>>

Show == page # now /\ page' = now
    /\ UNCHANGED <<laptop, sheet, disk, air, asking, voice, world, ghost, ids, cuts, troubles>>

Save == disk # Sheet /\ disk' = Sheet
    /\ UNCHANGED <<laptop, sheet, page, air, asking, voice, world, ghost, ids, cuts, troubles>>

\* ── the writer, at the desk ──────────────────────────────────────────────

Write(w) ==
    /\ w \notin written /\ note' = note \cup {w} /\ written' = written \cup {w}
    /\ UNCHANGED <<done, heard, sheet, disk, page, air, asking, voice, world, cut, deskCut, ids, cuts, troubles>>

CutThere(w) ==
    /\ cuts < MaxCuts /\ w \in note /\ note' = note \ {w}
    /\ cut' = cut \cup {w} /\ deskCut' = deskCut \cup {w} /\ cuts' = cuts + 1
    /\ UNCHANGED <<done, heard, sheet, disk, page, air, asking, voice, world, written, ids, troubles>>

\* ── what was typed, to the laptop ────────────────────────────────────────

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
    /\ UNCHANGED <<laptop, base, now, page, voice, world, ghost, cuts, troubles>>

Landed(told) ==      \* told: how the note reads, or None if the laptop had it already
    LET rest == now # sent
    IN  /\ base' = IF rest \/ told = None THEN sent ELSE told
        /\ now' = IF rest \/ told = None THEN now ELSE told
        /\ sent' = None /\ id' = 0 /\ asking' = {}

\* A request comes to the laptop, perhaps long after the phone gave up on it. The answer finds
\* the phone if it still waits for one, and there it can be lost.
Arrive(r) ==
    /\ air' = air \ {r}
    /\ LET had == r.id \in done
           new == IF had THEN note ELSE Merge(r.was, r.now, note)
       IN  /\ note' = new /\ done' = done \cup {r.id}
           /\ \/ r \in asking /\ Landed(IF had THEN None ELSE new) /\ UNCHANGED troubles
              \/ r \notin asking /\ UNCHANGED <<sheet, asking, troubles>>
              \/ r \in asking /\ troubles < MaxTroubles /\ troubles' = troubles + 1 /\ asking' = {} /\ UNCHANGED sheet
    /\ UNCHANGED <<heard, disk, page, voice, world, ghost, ids, cuts>>

\* The phone stops waiting. The request may be lost, or still be on its way.
GiveUp ==
    /\ asking # {} /\ troubles < MaxTroubles /\ troubles' = troubles + 1 /\ asking' = {}
    /\ air' \in {air, air \ asking}
    /\ UNCHANGED <<laptop, sheet, disk, page, voice, world, ghost, ids, cuts>>

Read ==
    /\ ~Waiting /\ asking = {} /\ base # note /\ base' = note /\ now' = note
    /\ UNCHANGED <<laptop, sent, id, disk, page, air, asking, voice, world, ghost, ids, cuts, troubles>>

\* The app is killed. What was typed in the last moment and not saved goes with it.
Killed ==
    /\ troubles < MaxTroubles /\ troubles' = troubles + 1
    /\ base' = disk.base /\ now' = disk.now /\ sent' = disk.sent /\ id' = disk.id /\ page' = disk.now
    /\ asking' = {} /\ voiceAsk' = {}
    /\ cut' = (cut \cup {w \in (Typed \cap written) : w \notin disk.now \cup note \cup UNION {r.now : r \in air}}) \ (disk.now \ deskCut)
    /\ UNCHANGED <<laptop, disk, air, voices, voiceAir, hearing, times, world, written, deskCut, ids, cuts>>

\* ── what was said ────────────────────────────────────────────────────────

Record(v) ==
    /\ v \notin written /\ voices' = voices \cup {v} /\ written' = written \cup {v}
    /\ UNCHANGED <<laptop, sheet, disk, page, air, asking, voiceAir, voiceAsk, hearing, times, world, cut, deskCut, ids, cuts, troubles>>

SendVoice(v) ==
    /\ voiceAsk = {}
    /\ LET r == [v |-> v, copy |-> troubles] IN voiceAsk' = {r} /\ voiceAir' = voiceAir \cup {r}
    /\ UNCHANGED <<laptop, sheet, disk, page, air, asking, voices, hearing, times, world, ghost, ids, cuts, troubles>>

\* An answer, if anyone still waits for it. `over`: the phone need not keep the recording.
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
    /\ UNCHANGED <<laptop, sheet, disk, page, air, asking, times, world, ghost, ids, cuts>>

Hear(r) ==
    /\ hearing' = hearing \ {r}
    /\ LET words == ears /\ r.v \notin silent
           unread == ~ears
       IN  /\ note' = IF words THEN note \cup {r.v} ELSE note
           /\ heard' = IF words THEN heard \cup {r.v} ELSE heard
           /\ times' = IF words THEN [times EXCEPT ![r.v] = @ + 1] ELSE times
           /\ Answer(r, ~unread)
    /\ UNCHANGED <<done, sheet, disk, page, air, asking, voiceAir, world, ghost, ids, cuts>>

VoiceGivesUp ==
    /\ voiceAsk # {} /\ troubles < MaxTroubles /\ troubles' = troubles + 1 /\ voiceAsk' = {}
    /\ voiceAir' \in {voiceAir, voiceAir \ voiceAsk}
    /\ UNCHANGED <<laptop, sheet, disk, page, air, asking, voices, hearing, times, world, ghost, ids, cuts>>

EarsStop == ears /\ troubles < MaxTroubles /\ troubles' = troubles + 1 /\ ears' = FALSE
    /\ UNCHANGED <<laptop, sheet, disk, page, air, asking, voice, silent, ghost, ids, cuts>>
EarsStart == ~ears /\ ears' = TRUE
    /\ UNCHANGED <<laptop, sheet, disk, page, air, asking, voice, silent, ghost, ids, cuts, troubles>>

\* ─────────────────────────────────────────────────────────────────────────

Works == Show \/ Save \/ Send \/ Read \/ EarsStart \/ (\E r \in air : Arrive(r))
         \/ (\E v \in voices : SendVoice(v)) \/ (\E r \in voiceAir : Listen(r)) \/ (\E r \in hearing : Hear(r))

Next ==
    \/ Works \/ GiveUp \/ Killed \/ VoiceGivesUp \/ EarsStop
    \/ \E w \in Typed : Type(w)
    \/ \E w \in Desk : Write(w)
    \/ \E v \in Said : Record(v)
    \/ \E w \in Typed \cup Desk \cup Said : CutHere(w) \/ CutThere(w)

Fair ==
    /\ WF_vars(Show) /\ WF_vars(Send) /\ SF_vars(Read) /\ WF_vars(EarsStart)
    /\ WF_vars(\E r \in air : Arrive(r)) /\ WF_vars(\E r \in voiceAir : Listen(r)) /\ WF_vars(\E r \in hearing : Hear(r))
    /\ \A v \in Said : SF_vars(v \in voices /\ SendVoice(v))

Spec == Init /\ [][Next]_vars /\ Fair

\* ── the promises ─────────────────────────────────────────────────────────

TypeOK ==
    /\ note \subseteq written /\ page \subseteq written /\ now \subseteq written /\ voices \subseteq Said
    /\ Cardinality(asking) <= 1 /\ (asking # {} => sent # None)

TypedIsNotLost == \A w \in (Typed \cap written) \ cut : w \in now \cup note
DeskIsNotLost == \A w \in (Desk \cap written) \ cut : w \in note
CutStaysCut == deskCut \cap note = {}
SaidIsKept == \A v \in (Said \cap written) \ cut : v \in voices \cup note \cup silent
HeardOnce == \A v \in Said : times[v] <= 1
InTheEnd == <>[](page = now /\ now = note /\ voices = {})
==========================================================================
