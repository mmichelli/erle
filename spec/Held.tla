------------------------------- MODULE Held -------------------------------
(* What is said into a document while nothing can hear it: `crates/service/src/hearing.rs`. The
   service holds it, the oldest first, and tries until its words are in the document.

   A recording is a number, in the order they were said, and the part it becomes has the same
   number. The writer says each one where the caret is: after some part, or with no caret at the
   end. When its words are there at once, the window puts the caret in them.

     SaidOnce     a recording is held or its words are in the document, and not both, until it
                  is cut. A document that was deleted meanwhile is made anew for it
     InOrder      what was said without going anywhere in between stands in the order it was said,
                  whichever way it came there
     InPlace      what was said after a part stands after it, for as long as that part is there
     InTheEnd     when something can hear for long enough, nothing is held any more

   It is held in memory, so none of this is promised once the service ends: what is held then is
   lost, though the writer was told that it was kept. *)
EXTENDS Naturals, Sequences

CONSTANTS MaxSaid, MaxCuts, MaxChanges, MaxGoes

VARIABLES doc,      \* the parts, in order; 0 stood there before anything was said
          held,     \* [n, after]: what waits, oldest first
          moved,    \* where what was held for a part came to stand: the next goes after that
          ears,     \* whether something can hear now
          caret,    \* the part it is in, or End
          n, cuts, changes,
          turn,     \* how often the writer went somewhere
          place,    \* only this account: which part each was said after, and in which turn
          gone      \* only this account: the parts that were cut
vars == <<doc, held, moved, ears, caret, n, cuts, changes, turn, place, gone>>

End == 99
First == 98
In(d, x) == \E i \in DOMAIN d : d[i] = x
At(d, x) == CHOOSE i \in DOMAIN d : d[i] = x
After(d, i, x) == SubSeq(d, 1, i) \o <<x>> \o SubSeq(d, i + 1, Len(d))
\* It stands after the part it was said after. If that was cut, at the end.
Put(d, after, x) == IF after = First THEN After(d, 0, x) ELSE IF In(d, after) THEN After(d, At(d, after), x) ELSE Append(d, x)
\* The part to stand after, past what was held for the same place and stands there already.
RECURSIVE Past(_)
Past(after) == IF after \in DOMAIN moved /\ In(doc, moved[after]) THEN Past(moved[after]) ELSE after
\* The end is the part that is last when it is said, not when it lands.
Now(after) == IF after # End THEN after ELSE IF doc = <<>> THEN First ELSE doc[Len(doc)]

Init == /\ doc \in {<<>>, <<0>>} /\ held = <<>> /\ moved = <<>> /\ ears \in BOOLEAN
        /\ n = 0 /\ cuts = 0 /\ changes = 0 /\ place = <<>> /\ gone = {} /\ caret = End /\ turn = 0

Say ==
    /\ n < MaxSaid /\ n' = n + 1
    /\ LET after == Now(caret) IN
       /\ place' = Append(place, [after |-> after, turn |-> turn])
       /\ IF ears
          THEN doc' = Put(doc, Past(after), n') /\ caret' = (IF caret = End THEN End ELSE n') /\ held' = held
          ELSE held' = Append(held, [n |-> n', after |-> after]) /\ UNCHANGED <<doc, caret>>
    /\ UNCHANGED <<moved, ears, cuts, changes, turn, gone>>

Go(x) ==
    /\ turn < MaxGoes /\ x # caret /\ (x = End \/ In(doc, x))
    /\ caret' = x /\ turn' = turn + 1
    /\ UNCHANGED <<doc, held, moved, ears, n, cuts, changes, place, gone>>

\* The oldest is heard.
Land ==
    /\ ears /\ held # <<>> /\ held' = Tail(held)
    /\ LET one == Head(held)  after == Past(one.after) IN
       /\ doc' = Put(doc, after, one.n)
       /\ moved' = [x \in DOMAIN moved \cup {after} |-> IF x = after THEN one.n ELSE moved[x]]
    /\ UNCHANGED <<ears, caret, n, cuts, changes, turn, place, gone>>

Cut(x) ==
    /\ cuts < MaxCuts /\ cuts' = cuts + 1 /\ In(doc, x)
    /\ doc' = SubSeq(doc, 1, At(doc, x) - 1) \o SubSeq(doc, At(doc, x) + 1, Len(doc)) /\ gone' = gone \cup {x}
    /\ caret' = (IF caret = x THEN End ELSE caret)
    /\ UNCHANGED <<held, moved, ears, n, changes, turn, place>>

Ears == /\ changes < MaxChanges /\ changes' = changes + 1 /\ ears' = ~ears
        /\ UNCHANGED <<doc, held, moved, caret, n, cuts, turn, place, gone>>

Next == Say \/ (\E x \in 0..MaxSaid \cup {End} : Go(x)) \/ (\E x \in 0..MaxSaid : Cut(x)) \/ Land \/ Ears
Spec == Init /\ [][Next]_vars /\ WF_vars(Land)

-----------------------------------------------------------------------------
Waits(x) == \E i \in DOMAIN held : held[i].n = x
SaidOnce == \A x \in 1..n : /\ (IF Waits(x) THEN 1 ELSE 0) + (IF In(doc, x) THEN 1 ELSE 0) + (IF x \in gone THEN 1 ELSE 0) = 1
                            /\ \A i, j \in DOMAIN doc : doc[i] = doc[j] => i = j
InOrder == \A x, y \in 1..n : x < y /\ In(doc, x) /\ In(doc, y) /\ place[x].turn = place[y].turn /\ gone = {} => At(doc, x) < At(doc, y)
InPlace == \A x \in 1..n : In(doc, x) /\ In(doc, place[x].after) => At(doc, place[x].after) < At(doc, x)
InTheEnd == <>[]ears => <>(held = <<>>)
=============================================================================
