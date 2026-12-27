------------------------------- MODULE Whose -------------------------------
(* Whose words they are, when one note stands on two computers: what `Spine::received` and
   `Follow::round` promise about the marks beside the note.

   A side knows of some words whose they are: said, or the editor's. A word it does not know
   about it counts as typed by hand. So a side that forgets, or is not told, says of a word of
   the editor's that it is yours. When and in what order the notes themselves travel is the
   business of `Follow.tla`; here a round is one step.

   Three promises:
     NotForgotten    what a side knows of a word it goes on knowing for as long as the word stands
     TheSameCount    when the two have come to rest they count the same
     NotByMistake    and a word somebody still knew about is not taken for typed by hand *)
EXTENDS FiniteSets, Naturals

CONSTANTS Words, MaxSteps

VARIABLES here, there,    \* [text, knows]: the words that stand, and those it knows whose they are
          base,           \* what the two last agreed on, or None
          settled, steps
vars == <<here, there, base, settled, steps>>

None == {"none"}
Side == {s \in [text : SUBSET Words, knows : SUBSET Words] : s.knows \subseteq s.text}

\* Before they met, each may have had the note, with or without a record of whose words it is.
Init == /\ here \in Side /\ there \in Side
        /\ base = None /\ settled = FALSE /\ steps = 0

Step == steps < MaxSteps /\ steps' = steps + 1 /\ settled' = FALSE /\ UNCHANGED base

\* In Erle, whose it is is known as it is written; in another program it is not.
Write(side, w, known) == [text |-> side.text \cup {w}, knows |-> IF known THEN side.knows \cup {w} ELSE side.knows]
Without(side, w) == [text |-> side.text \ {w}, knows |-> side.knows \ {w}]

Writers ==
    /\ Step
    /\ \E w \in Words :
        \/ /\ w \notin here.text \cup there.text
           /\ \E known \in BOOLEAN : \/ here' = Write(here, w, known) /\ there' = there
                                     \/ there' = Write(there, w, known) /\ here' = here
        \/ w \in here.text /\ here' = Without(here, w) /\ there' = there
        \/ w \in there.text /\ there' = Without(there, w) /\ here' = here

\* The note as it now reads, on a side that knew what `mine` knows and is told what `other` knows.
Received(text, mine, other) == [text |-> text, knows |-> (mine.knows \cup other.knows) \cap text]

Merge(was, m, o) == {x \in m \cup o : (x \in m /\ x \in o) \/ x \notin was}

\* One look at both. Once they read the same and know the same, they are left alone.
Round ==
    /\ ~settled
    /\ LET m == here.text  o == there.text
           was == IF base = None THEN m \cap o ELSE base
           now == IF m = o THEN m ELSE IF m = was THEN o ELSE IF o = was THEN m ELSE Merge(was, m, o)
       IN /\ here' = (IF m = o \/ now # m THEN Received(now, here, there) ELSE here)
          /\ there' = (IF m = o \/ now # o THEN Received(now, there, here) ELSE there)
          /\ base' = now
          /\ settled' = (m = o)
    /\ UNCHANGED steps

Next == Writers \/ Round
Spec == Init /\ [][Next]_vars /\ WF_vars(Round)

-----------------------------------------------------------------------------
TypeOK == here \in Side /\ there \in Side /\ base \in SUBSET Words \cup {None} /\ steps \in 0..MaxSteps

NotForgotten == [][/\ here.knows \cap here'.text \subseteq here'.knows
                   /\ there.knows \cap there'.text \subseteq there'.knows]_vars

TheSameCount == settled => here = there

NotByMistake == [][settled' /\ ~settled => (here.knows \cup there.knows) \cap here'.text \subseteq here'.knows \cap there'.knows]_vars

InTheEnd == <>[]settled
=============================================================================
