------------------------------- MODULE Round -------------------------------
(* All the notes of a folder that follows a server: what `Follow::round` in
   `crates/service/src/follow.rs` promises about them together. What it does with one of them is
   in `Follow.tla`; here a note only differs on the two sides, or does not.

   A round goes through the notes in order. The server may refuse to write some of them. One it
   refused is left alone until it has rested or changed, and the round goes on with the next.
   Only a server that does not answer ends a round: there is no use in asking it about more.

   Three promises:
     LeftAlone      a note that was refused is not sent again before it has rested or changed
     Told           after a round, every note the server refuses and that waits is told of
     OthersGoOn     when the writing stops and the server answers, every note it does not go on
                    refusing comes to read the same on both sides, whatever it refuses beside *)
EXTENDS Naturals

CONSTANTS Notes,      \* how many notes there are
          MaxWrites

VARIABLES differs,    \* the notes that do not read the same on both sides
          refuses,    \* the notes the server refuses to write
          away,       \* whether the server is out of reach
          todo,       \* what is left of this round, or none
          resting,    \* the notes that were refused, and have not rested or changed since
          stuck,      \* the notes this round tells of
          calm,       \* only this account: whether nothing changed since the round began
          again,      \* only this account: whether one that rests was sent
          writes

vars == <<differs, refuses, away, todo, resting, stuck, calm, again, writes>>
All == 1..Notes

Init ==
    /\ differs \in SUBSET All /\ refuses \in SUBSET All /\ away \in BOOLEAN
    /\ todo = {} /\ resting = {} /\ stuck = {} /\ calm = FALSE /\ again = FALSE /\ writes = 0

\* ---- what happens around it
Write(n) ==
    /\ writes < MaxWrites /\ writes' = writes + 1
    /\ differs' = differs \cup {n} /\ resting' = resting \ {n} /\ calm' = FALSE
    /\ UNCHANGED <<refuses, away, todo, stuck, again>>

Minds(n) ==
    /\ refuses' = (IF n \in refuses THEN refuses \ {n} ELSE refuses \cup {n}) /\ calm' = FALSE
    /\ UNCHANGED <<differs, away, todo, resting, stuck, again, writes>>

Reach == away' = ~away /\ calm' = FALSE /\ UNCHANGED <<differs, refuses, todo, resting, stuck, again, writes>>

Rest(n) ==
    /\ n \in resting /\ resting' = resting \ {n}
    /\ UNCHANGED <<differs, refuses, away, todo, stuck, calm, again, writes>>

\* ---- the round
Begin ==
    /\ todo = {} /\ ~away
    /\ todo' = All /\ stuck' = {} /\ calm' = TRUE
    /\ UNCHANGED <<differs, refuses, away, resting, again, writes>>

One ==
    /\ todo # {}
    /\ LET n == CHOOSE x \in todo : \A y \in todo : x <= y IN
       IF n \notin differs THEN todo' = todo \ {n} /\ UNCHANGED <<differs, resting, stuck, again>>
       ELSE IF n \in resting THEN todo' = todo \ {n} /\ stuck' = stuck \cup {n} /\ UNCHANGED <<differs, resting, again>>
       ELSE IF away THEN todo' = {} /\ UNCHANGED <<differs, resting, stuck, again>>
       ELSE IF n \in refuses
            THEN /\ todo' = todo \ {n} /\ resting' = resting \cup {n} /\ stuck' = stuck \cup {n}
                 /\ again' = (again \/ n \in resting) /\ differs' = differs
            ELSE todo' = todo \ {n} /\ differs' = differs \ {n} /\ UNCHANGED <<resting, stuck, again>>
    /\ UNCHANGED <<refuses, away, calm, writes>>

Next == (\E n \in All : Write(n) \/ Minds(n) \/ Rest(n)) \/ Reach \/ Begin \/ One

Spec == Init /\ [][Next]_vars /\ WF_vars(Begin) /\ WF_vars(One) /\ \A n \in All : WF_vars(Rest(n))
-----------------------------------------------------------------------------
LeftAlone == ~again

Told == todo = {} /\ calm => differs \cap refuses \subseteq stuck

OthersGoOn == \A n \in All : <>[](~away /\ n \notin refuses) => <>[](n \notin differs)
=============================================================================
