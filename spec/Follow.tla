------------------------------ MODULE Follow ------------------------------
(* Two computers, one folder: what `crates/service/src/follow.rs` promises about one note.

   The note stands on the server (`there`) and on a computer that follows it (`here`). Either
   may be written in at any time, the other in reach or not. The follower looks at both, and
   then writes: between the look and the write either side may have changed, and it may stop
   in the middle. A note is the set of things typed in it, each a number of its own. `base` is
   what the two last agreed on, kept on the follower's disk. Before they ever agreed there is
   none, and what the two have in common stands in for it.

   Four promises:
     OnlyTyped      nothing stands in the note that nobody typed
     NothingLost    what was typed and never cut stands on one side at least, always
     CutStaysCut    what was cut after the two agreed is not back when they agree again
     Settles        when the writing stops, the two come to read the same and stay so *)
EXTENDS Naturals

CONSTANTS MaxTyped,     \* the last number typed
          MaxCuts, MaxStops

VARIABLES here, there, base, pc, look, typed, gone, cut, fresh, cuts, stops

vars == <<here, there, base, pc, look, typed, gone, cut, fresh, cuts, stops>>

Start == {1, 2}
None == [known |-> FALSE, text |-> {}]
Agreed(text) == [known |-> TRUE, text |-> text]

\* What each side changed since `was`, together.
Merge(was, mine, other) ==
    {x \in mine \cup other : (x \in mine /\ x \in other) \/ (x \in mine /\ x \notin was) \/ (x \in other /\ x \notin was)}

Was(mine, other) == IF base.known THEN base.text ELSE mine \cap other

Init ==
    /\ here \in SUBSET Start /\ there \in SUBSET Start
    /\ base = None /\ pc = "idle" /\ look = [m |-> {}, o |-> {}, was |-> {}]
    /\ typed = here \cup there /\ gone = {} /\ cut = {}
    /\ fresh = 3 /\ cuts = 0 /\ stops = 0

\* ---- the writers, on either side, whenever they like
TypeHere ==
    /\ fresh <= MaxTyped
    /\ here' = here \cup {fresh} /\ typed' = typed \cup {fresh} /\ fresh' = fresh + 1
    /\ UNCHANGED <<there, base, pc, look, gone, cut, cuts, stops>>

TypeThere ==
    /\ fresh <= MaxTyped
    /\ there' = there \cup {fresh} /\ typed' = typed \cup {fresh} /\ fresh' = fresh + 1
    /\ UNCHANGED <<here, base, pc, look, gone, cut, cuts, stops>>

Cut(t) ==
    /\ cuts < MaxCuts /\ cuts' = cuts + 1
    /\ gone' = gone \cup {t}
    /\ cut' = IF base.known THEN cut \cup {t} ELSE cut
    /\ \/ t \in here /\ here' = here \ {t} /\ there' = there
       \/ t \in there /\ there' = there \ {t} /\ here' = here
    /\ UNCHANGED <<base, pc, look, typed, fresh, stops>>

\* ---- the follower
Look ==
    /\ pc = "idle"
    /\ look' = [m |-> here, o |-> there, was |-> Was(here, there)] /\ pc' = "looked"
    /\ UNCHANGED <<here, there, base, typed, gone, cut, fresh, cuts, stops>>

\* The same on both sides: that is what they agree on.
Same ==
    /\ pc = "looked" /\ look.m = look.o
    /\ base' = Agreed(look.m) /\ pc' = "idle"
    /\ UNCHANGED <<here, there, look, typed, gone, cut, fresh, cuts, stops>>

\* Only the server changed: its words come here, unless this side was written in meanwhile.
Down ==
    /\ pc = "looked" /\ look.m # look.o /\ look.m = look.was
    /\ IF here = look.m THEN here' = look.o /\ base' = Agreed(look.o) ELSE UNCHANGED <<here, base>>
    /\ pc' = "idle"
    /\ UNCHANGED <<there, look, typed, gone, cut, fresh, cuts, stops>>

\* Only this side changed: its words go up, unless the server's changed meanwhile.
Up ==
    /\ pc = "looked" /\ look.m # look.o /\ look.m # look.was /\ look.o = look.was
    /\ IF there = look.o THEN there' = look.m /\ base' = Agreed(look.m) ELSE UNCHANGED <<there, base>>
    /\ pc' = "idle"
    /\ UNCHANGED <<here, look, typed, gone, cut, fresh, cuts, stops>>

\* Both changed. Here first; from then on the server's words are what was agreed.
Together ==
    /\ pc = "looked" /\ look.m # look.o /\ look.m # look.was /\ look.o # look.was
    /\ IF here = look.m
       THEN here' = Merge(look.was, look.m, look.o) /\ base' = Agreed(look.o) /\ pc' = "there"
       ELSE UNCHANGED <<here, base>> /\ pc' = "idle"
    /\ UNCHANGED <<there, look, typed, gone, cut, fresh, cuts, stops>>

\* And then there, unless the server's changed meanwhile.
TogetherThere ==
    /\ pc = "there"
    /\ IF there = look.o
       THEN there' = Merge(look.was, look.m, look.o) /\ base' = Agreed(Merge(look.was, look.m, look.o))
       ELSE UNCHANGED <<there, base>>
    /\ pc' = "idle"
    /\ UNCHANGED <<here, look, typed, gone, cut, fresh, cuts, stops>>

\* The follower stops in the middle (the laptop sleeps, the program ends) and starts again.
Stop ==
    /\ pc # "idle" /\ stops < MaxStops
    /\ pc' = "idle" /\ stops' = stops + 1
    /\ UNCHANGED <<here, there, base, look, typed, gone, cut, fresh, cuts>>

Follows == Look \/ Same \/ Down \/ Up \/ Together \/ TogetherThere

Next == TypeHere \/ TypeThere \/ (\E t \in 1..MaxTyped : Cut(t)) \/ Follows \/ Stop

Spec == Init /\ [][Next]_vars /\ WF_vars(Follows)

-----------------------------------------------------------------------------
TypeOK ==
    /\ here \subseteq 1..MaxTyped /\ there \subseteq 1..MaxTyped
    /\ pc \in {"idle", "looked", "there"}

\* The follower goes on looking; what rests is the note.
InStep == here = there /\ base = Agreed(here)

OnlyTyped == here \cup there \subseteq typed

NothingLost == typed \ gone \subseteq here \cup there

CutStaysCut == InStep => here \cap cut = {}

Settles == <>[]InStep
=============================================================================
