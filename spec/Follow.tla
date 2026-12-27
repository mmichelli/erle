------------------------------ MODULE Follow ------------------------------
(* Two computers, one folder: what `crates/service/src/follow.rs` promises about one note.

   The note stands on the server (`there`) and on a computer that follows it (`here`). Either
   may be written in at any time, the other in reach or not. The follower looks at both, and
   then writes: between the look and the write either side may have changed, and it may stop
   in the middle. A note is the set of things typed in it, each a number of its own. `base` is
   what the two last agreed on, kept on the follower's disk. Before they ever agreed there is
   none, and what the two have in common stands in for it. `sent` is what was last sent to the
   server without an answer: if the note reads so there, it arrived, and that was agreed.

   The server may also refuse to write this note, for a while or for good (its folder cannot have
   the name, or cannot be written in). Then nothing is agreed, and both sides stay as they are.
   That the other notes do not wait for it is in `Round.tla`.

   Either side may also take the note away. No note is `Away`, which is not the same as a note
   with nothing in it. What the follower takes away is moved, not deleted; here it is gone.

   Five promises:
     OnlyTyped      nothing stands in the note that nobody typed
     NothingLost    what was typed and never cut stands on one side at least, always
     CutStaysCut    what was cut after the two agreed is not back when they agree again
     TakenStays     a note taken away, that nobody wrote in, does not come back
     Settles        when the writing stops and the server does not go on refusing, the two
                    come to read the same and stay so *)
EXTENDS Naturals

CONSTANTS MaxTyped,     \* the last number typed
          MaxCuts, MaxTaken, MaxStops

VARIABLES here, there, base, pc, look, typed, gone, cut, fresh, cuts, taken, stays, stops, sent, unsure,
          refuses       \* whether the server refuses to write this note

vars == <<here, there, base, pc, look, typed, gone, cut, fresh, cuts, taken, stays, stops, sent, unsure, refuses>>

Start == {1, 2}
Away == {0}
None == [known |-> FALSE, text |-> {}]
Agreed(text) == [known |-> TRUE, text |-> text]

\* What each side changed since `was`, together.
Merge(was, mine, other) ==
    {x \in mine \cup other : (x \in mine /\ x \in other) \/ (x \in mine /\ x \notin was) \/ (x \in other /\ x \notin was)}

Init ==
    /\ here \in SUBSET Start \cup {Away} /\ there \in SUBSET Start \cup {Away}
    /\ base = None /\ pc = "idle" /\ look = [m |-> {}, o |-> {}, was |-> {}]
    /\ typed = (here \cup there) \ Away /\ gone = {} /\ cut = {}
    /\ fresh = 3 /\ cuts = 0 /\ taken = 0 /\ stays = FALSE /\ stops = 0 /\ sent = None /\ unsure = FALSE /\ refuses \in BOOLEAN

\* It was sent and written, and the follower does not know. If somebody writes there before it
\* looks again, it cannot find out either: what is cut or taken away then may come back. That is
\* `unsure`, which only this account of it knows. Words too many, not too few.
Pending == sent.known /\ there = sent.text
CutNow(set, u) == cut' = (IF u THEN {} ELSE set) /\ unsure' = u
\* The same when something else is sent before it looks again: only the last is remembered.
Remembers(new) ==
    /\ sent' = new
    /\ IF Pending /\ new # sent THEN CutNow({}, TRUE) /\ stays' = FALSE ELSE UNCHANGED <<cut, unsure, stays>>

\* ---- the writers, on either side, whenever they like
TypeHere ==
    /\ fresh <= MaxTyped /\ CutNow(cut, unsure)
    /\ here' = (here \ Away) \cup {fresh} /\ typed' = typed \cup {fresh} /\ fresh' = fresh + 1 /\ stays' = FALSE
    /\ UNCHANGED <<there, base, pc, look, gone, cuts, taken, stops, sent>>

TypeThere ==
    /\ fresh <= MaxTyped /\ CutNow(cut, unsure \/ Pending)
    /\ there' = (there \ Away) \cup {fresh} /\ typed' = typed \cup {fresh} /\ fresh' = fresh + 1 /\ stays' = FALSE
    /\ UNCHANGED <<here, base, pc, look, gone, cuts, taken, stops, sent>>

Cut(t) ==
    /\ cuts < MaxCuts /\ cuts' = cuts + 1 /\ stays' = FALSE
    /\ gone' = gone \cup {t}
    /\ LET all == IF base.known THEN cut \cup {t} ELSE cut IN
       \/ t \in here /\ here' = here \ {t} /\ there' = there /\ CutNow(all, unsure)
       \/ t \in there /\ there' = there \ {t} /\ here' = here /\ CutNow(all, unsure \/ Pending)
    /\ UNCHANGED <<base, pc, look, typed, fresh, taken, stops, sent>>

\* Take the note away. If it was written in on the other side it comes back as it stands there,
\* with what was cut here before: words too many, not too few. It should stay away if the other side reads as was agreed, or is away.
Stays(other, u) == ~u /\ (IF other = Away THEN stays ELSE base.known /\ other = base.text)

TakeHere ==
    /\ taken < MaxTaken /\ taken' = taken + 1
    /\ here # Away /\ here' = Away /\ gone' = gone \cup here /\ CutNow({}, unsure) /\ stays' = (Stays(there, unsure) \/ (Pending /\ ~unsure))
    /\ UNCHANGED <<there, base, pc, look, typed, fresh, cuts, stops, sent>>

TakeThere ==
    /\ taken < MaxTaken /\ taken' = taken + 1
    /\ there # Away /\ there' = Away /\ gone' = gone \cup there /\ CutNow({}, unsure \/ Pending) /\ stays' = Stays(here, unsure \/ Pending)
    /\ UNCHANGED <<here, base, pc, look, typed, fresh, cuts, stops, sent>>

\* ---- the follower
\* Whenever something is agreed, what was sent before does not matter any more.
Settled == IF base' = base THEN UNCHANGED <<sent, unsure>> ELSE sent' = None /\ unsure' = FALSE

Look ==
    /\ pc = "idle"
    /\ base' = (IF Pending THEN sent ELSE base) /\ sent' = (IF Pending THEN None ELSE sent)
    /\ look' = [m |-> here, o |-> there, was |-> IF base'.known THEN base'.text ELSE here \cap there] /\ pc' = "looked"
    /\ UNCHANGED <<here, there, typed, gone, cut, fresh, cuts, taken, stays, stops, unsure>>

Both == look.m # Away /\ look.o # Away

\* The same on both sides: that is what they agree on.
Same ==
    /\ pc = "looked" /\ look.m = look.o
    /\ base' = (IF look.m = Away THEN None ELSE Agreed(look.m)) /\ pc' = "idle"
    /\ Settled
    /\ UNCHANGED <<here, there, look, typed, gone, cut, fresh, cuts, taken, stays, stops>>

\* Only the server changed: its words come here, unless this side was written in meanwhile.
Down ==
    /\ pc = "looked" /\ Both /\ look.m # look.o /\ look.m = look.was
    /\ IF here = look.m THEN here' = look.o /\ base' = Agreed(look.o) ELSE UNCHANGED <<here, base>>
    /\ pc' = "idle"
    /\ Settled
    /\ UNCHANGED <<there, look, typed, gone, cut, fresh, cuts, taken, stays, stops>>

\* Only this side changed: its words go up, unless the server's changed meanwhile.
Up ==
    /\ ~refuses /\ pc = "looked" /\ Both /\ look.m # look.o /\ look.m # look.was /\ look.o = look.was
    /\ IF there = look.o THEN there' = look.m /\ base' = Agreed(look.m) ELSE UNCHANGED <<there, base>>
    /\ pc' = "idle"
    /\ Settled
    /\ UNCHANGED <<here, look, typed, gone, cut, fresh, cuts, taken, stays, stops>>

\* Both changed. Here first; from then on the server's words are what was agreed.
Together ==
    /\ pc = "looked" /\ Both /\ look.m # look.o /\ look.m # look.was /\ look.o # look.was
    /\ IF here = look.m
       THEN here' = Merge(look.was, look.m, look.o) /\ base' = Agreed(look.o) /\ pc' = "there"
       ELSE UNCHANGED <<here, base>> /\ pc' = "idle"
    /\ Settled
    /\ UNCHANGED <<there, look, typed, gone, cut, fresh, cuts, taken, stays, stops>>

\* And then there, unless the server's changed meanwhile.
TogetherThere ==
    /\ ~refuses /\ pc = "there"
    /\ IF there = look.o
       THEN there' = Merge(look.was, look.m, look.o) /\ base' = Agreed(Merge(look.was, look.m, look.o))
       ELSE UNCHANGED <<there, base>>
    /\ pc' = "idle"
    /\ Settled
    /\ UNCHANGED <<here, look, typed, gone, cut, fresh, cuts, taken, stays, stops>>

\* Not on the server. If it reads here as was agreed, it was taken away there, and is here too;
\* otherwise it is new, or was written in since, and goes up.
OnlyHere ==
    /\ pc = "looked" /\ look.o = Away /\ look.m # Away /\ (refuses => base.known /\ look.m = base.text)
    /\ IF base.known /\ look.m = base.text
       THEN /\ IF here = look.m THEN here' = Away /\ base' = None ELSE UNCHANGED <<here, base>>
            /\ there' = there
       ELSE /\ IF there = Away THEN there' = look.m /\ base' = Agreed(look.m) ELSE UNCHANGED <<there, base>>
            /\ here' = here
    /\ pc' = "idle"
    /\ Settled
    /\ UNCHANGED <<look, typed, gone, cut, fresh, cuts, taken, stays, stops>>

\* Not here: the same, the other way.
OnlyThere ==
    /\ pc = "looked" /\ look.m = Away /\ look.o # Away /\ (refuses => ~(base.known /\ look.o = base.text))
    /\ IF base.known /\ look.o = base.text
       THEN /\ IF there = look.o THEN there' = Away /\ base' = None ELSE UNCHANGED <<there, base>>
            /\ here' = here
       ELSE /\ IF here = Away THEN here' = look.o /\ base' = Agreed(look.o) ELSE UNCHANGED <<here, base>>
            /\ there' = there
    /\ pc' = "idle"
    /\ Settled
    /\ UNCHANGED <<look, typed, gone, cut, fresh, cuts, taken, stays, stops>>

\* The server refuses what is sent. What was sent is remembered, as when no answer comes, but
\* nothing was agreed. It looks again later.
Refuse(text) ==
    /\ refuses /\ pc' = "idle" /\ Remembers(text)
    /\ UNCHANGED <<here, there, base, look, typed, gone, fresh, cuts, taken, stops>>

Refused ==
    \/ pc = "looked" /\ Both /\ look.m # look.o /\ look.m # look.was /\ look.o = look.was /\ Refuse(Agreed(look.m))
    \/ pc = "there" /\ Refuse(Agreed(Merge(look.was, look.m, look.o)))
    \/ pc = "looked" /\ look.o = Away /\ look.m # Away /\ ~(base.known /\ look.m = base.text) /\ Refuse(Agreed(look.m))
    \/ pc = "looked" /\ look.m = Away /\ look.o # Away /\ base.known /\ look.o = base.text /\ Refuse(sent)

\* It is sent, and no answer comes: it arrived, or it did not.
Unheard(text) ==
    /\ stops < MaxStops /\ stops' = stops + 1 /\ pc' = "idle"
    /\ \/ there = look.o /\ there' = text
       \/ there' = there
    /\ Remembers(Agreed(text))
    /\ UNCHANGED <<here, base, look, typed, gone, fresh, cuts, taken>>

NoAnswer ==
    \/ pc = "looked" /\ Both /\ look.m # look.o /\ look.m # look.was /\ look.o = look.was /\ Unheard(look.m)
    \/ pc = "there" /\ Unheard(Merge(look.was, look.m, look.o))
    \/ pc = "looked" /\ look.o = Away /\ look.m # Away /\ ~(base.known /\ look.m = base.text) /\ Unheard(look.m)
    \/ pc = "looked" /\ look.m = Away /\ look.o # Away /\ base.known /\ look.o = base.text
       /\ stops < MaxStops /\ stops' = stops + 1 /\ pc' = "idle" /\ there = look.o /\ there' = Away
       /\ UNCHANGED <<here, base, look, typed, gone, cut, fresh, cuts, taken, stays, sent, unsure>>

\* The follower stops in the middle (the laptop sleeps, the program ends) and starts again.
Stop ==
    /\ pc # "idle" /\ stops < MaxStops
    /\ pc' = "idle" /\ stops' = stops + 1
    /\ UNCHANGED <<here, there, base, look, typed, gone, cut, fresh, cuts, taken, stays, sent, unsure>>

\* The server begins to refuse, or takes the note after all.
Minds == refuses' = ~refuses /\ UNCHANGED <<here, there, base, pc, look, typed, gone, cut, fresh, cuts, taken, stays, stops, sent, unsure>>

Follows == (Look \/ Same \/ Down \/ Up \/ Together \/ TogetherThere \/ OnlyHere \/ OnlyThere \/ Refused) /\ UNCHANGED refuses

Writers == (TypeHere \/ TypeThere \/ TakeHere \/ TakeThere \/ (\E t \in 1..MaxTyped : Cut(t))) /\ UNCHANGED refuses

Next == Writers \/ Follows \/ ((Stop \/ NoAnswer) /\ UNCHANGED refuses) \/ Minds

Spec == Init /\ [][Next]_vars /\ WF_vars(Follows)

-----------------------------------------------------------------------------
TypeOK ==
    /\ here \in SUBSET (1..MaxTyped) \cup {Away} /\ there \in SUBSET (1..MaxTyped) \cup {Away}
    /\ pc \in {"idle", "looked", "there"} /\ refuses \in BOOLEAN

\* The follower goes on looking; what rests is the note.
InStep == here = there /\ base = (IF here = Away THEN None ELSE Agreed(here))

OnlyTyped == (here \cup there) \ Away \subseteq typed

NothingLost == typed \ gone \subseteq here \cup there

CutStaysCut == InStep => here \cap cut = {}

TakenStays == InStep /\ stays => here = Away

Settles == <>[]~refuses => <>[]InStep
=============================================================================
