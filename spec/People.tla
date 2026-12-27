------------------------------ MODULE People ------------------------------
(* Several people on one server: `crates/service/src/people.rs`. The owner has the key and the
   folder the server was started with. Everybody else is added by name, with a key and a folder
   of their own and one more key for each device, and may be removed while the server runs.

   A request comes with a key. At the door it is let in as somebody or refused, and it is then
   done, perhaps much later. It is a note to write, or something for the owner's own computer:
   words to type into its window, or which server to follow.

     Apart        what is in somebody's folder, they wrote
     OwnersOwn    only the owner does anything to the owner's computer
     KeyOpens     nobody is let in with a key that is nobody's, or that was taken back
     NothingTaken who is removed keeps their notes, and finds them when added again
     Answered     every request is answered *)
EXTENDS Naturals

CONSTANTS Guests, Requests, MaxChanges

Owner == "owner"
None == "none"
People == Guests \cup {Owner}
\* The nth key somebody was given. One that is nobody's is the first of None.
Keys == [who : People \cup {None}, n : 1..MaxChanges]

VARIABLES
    given,    \* how many keys each was given
    good,     \* the keys that open the door
    req,      \* the requests: the key each came with, what it wants, how far it is, as whom
    notes,    \* what stands in the folders: [in, by, r]
    done,     \* who did something to the owner's computer
    wrote,    \* only this account: everything written
    late,     \* only this account: keys that let somebody in and were not good then
    changes
vars == <<given, good, req, notes, done, wrote, late, changes>>

Init ==
    /\ given = [p \in People |-> IF p = Owner THEN 1 ELSE 0] /\ good = {[who |-> Owner, n |-> 1]}
    /\ req = [r \in Requests |-> [key |-> [who |-> None, n |-> 1], wants |-> "note", at |-> "away", as |-> None]]
    /\ notes = {} /\ done = {} /\ wrote = {} /\ late = {} /\ changes = 0

Added(p) == \E k \in good : k.who = p

\* One more key: for somebody new, or for another device of theirs.
Add(p) ==
    /\ changes < MaxChanges /\ changes' = changes + 1
    /\ given' = [given EXCEPT ![p] = @ + 1]
    /\ good' = good \cup {[who |-> p, n |-> given[p] + 1]}
    /\ UNCHANGED <<req, notes, done, wrote, late>>

Remove(p) ==
    /\ changes < MaxChanges /\ changes' = changes + 1 /\ Added(p)
    /\ good' = {k \in good : k.who # p}
    /\ notes' = notes
    /\ UNCHANGED <<given, req, done, wrote, late>>

\* With a key that was given at some time, or one that is nobody's.
Ask(r, k, wants) ==
    /\ req[r].at = "away" /\ IF k.who = None THEN k.n = 1 ELSE k.n <= given[k.who]
    /\ req' = [req EXCEPT ![r] = [key |-> k, wants |-> wants, at |-> "door", as |-> None]]
    /\ UNCHANGED <<given, good, notes, done, wrote, late, changes>>

Known(k) == k \in good
May(k, wants) == wants = "note" \/ k.who = Owner

\* Who it is is settled here, once.
Door(r) ==
    /\ req[r].at = "door"
    /\ LET k == req[r].key  in == Known(k) /\ May(k, req[r].wants) IN
       /\ req' = [req EXCEPT ![r].at = (IF in THEN "in" ELSE "answered"), ![r].as = (IF in THEN k.who ELSE None)]
       /\ late' = IF in /\ k \notin good THEN late \cup {k} ELSE late
    /\ UNCHANGED <<given, good, notes, done, wrote, changes>>

Folder(r) == req[r].as

Do(r) ==
    /\ req[r].at = "in" /\ req' = [req EXCEPT ![r].at = "answered"]
    /\ LET note == [in |-> Folder(r), by |-> req[r].key.who, r |-> r] IN
       IF req[r].wants = "note"
       THEN notes' = notes \cup {note} /\ wrote' = wrote \cup {note} /\ done' = done
       ELSE done' = done \cup {req[r].key.who} /\ UNCHANGED <<notes, wrote>>
    /\ UNCHANGED <<given, good, late, changes>>

Next ==
    \/ \E p \in Guests : Add(p) \/ Remove(p)
    \/ \E r \in Requests : Door(r) \/ Do(r) \/ \E k \in Keys, w \in {"note", "computer"} : Ask(r, k, w)
Spec == Init /\ [][Next]_vars /\ \A r \in Requests : WF_vars(Door(r)) /\ WF_vars(Do(r))

-----------------------------------------------------------------------------
Apart == \A x \in notes : x.in = x.by
OwnersOwn == done \subseteq {Owner}
KeyOpens == late = {}
NothingTaken == wrote \subseteq notes
Answered == \A r \in Requests : req[r].at = "door" ~> req[r].at = "answered"
=============================================================================
