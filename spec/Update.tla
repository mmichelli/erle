------------------------------ MODULE Update ------------------------------
(* Erle puts in its own new versions, and nobody is asked: docs/updates.md. On the phone this is
   `Update.kt`. A version is a number. What the server has is anything at all: whoever took it over
   can offer what they like, except a list that the key signed and nobody signed.

     NeverInTheMiddle  the program is not changed while something is recorded, or typed and not
                       written down
     NothingLost       what was said is being said, in the memory, on the disk or has arrived
     OnlyOurs          nothing is put in that is not the very file of a signed list
     NeverBack         a lower version is never put in, and nor is one that does not work
     ItEnds            a version is tried so many times and no more, and so is its download: when
                       the server has nothing else any more, nothing is fetched or put in
     InTheEnd          what is there to be had, and works, is in at last, if there is ever a
                       quiet moment

   The writer may begin to speak after the new one was handed over and before it is in. Then it is
   taken back. What Android has begun by then cannot be taken back: that moment is left out here,
   and is in docs/updates.md.

   A new one shows that it works before it is put in: on a computer it is started where it was
   unpacked, and on the phone Android looks at it. So there is no way back, and none is needed. *)
EXTENDS Naturals, FiniteSets

CONSTANTS Versions, MaxTries, MaxSaid, MaxServed

VARIABLES
    broken,     \* the versions that do not work, or that the system does not take
    served,     \* what the server has: [v, signed, whole]. Not whole is another file under that name
    serves,     \* how often it changed
    here,       \* the version that runs
    list,       \* the version of the signed list that was taken last, or None
    file,       \* its download: "none", "right" or "wrong"
    going,      \* the version that was handed over, or None
    given,      \* whether that was the very file of the list
    tries,      \* how often each was tried
    doing,      \* "nothing" or "recording"
    memory,     \* what is typed or said and not written down
    disk,       \* what waits to be sent
    came,       \* what has arrived
    n,          \* how much was said
    ran,        \* only this account: what was put in, and whether it was the very file
    signed      \* only this account: the versions that were ever in a signed list
vars == <<broken, served, serves, here, list, file, going, given, tries, doing, memory, disk, came, n, ran, signed>>

None == 0
First == 2
Offers == [v : Versions, signed : BOOLEAN, whole : BOOLEAN]

Init == /\ broken \in SUBSET (Versions \ {First}) /\ served \in Offers /\ serves = 0
        /\ here = First /\ list = None /\ file = "none" /\ going = None /\ given = FALSE
        /\ tries = [v \in Versions |-> 0]
        /\ doing = "nothing" /\ memory = {} /\ disk = {} /\ came = {} /\ n = 0
        /\ ran = {} /\ signed = {o.v : o \in {o \in {served} : o.signed}}

\* What is said and typed, and sent. None of it waits for an update.
Said == UNCHANGED <<doing, memory, disk, came, n>>
Quiet == doing = "nothing" /\ memory = {}

Serve(o) == /\ serves < MaxServed /\ serves' = serves + 1 /\ served' = o
            /\ signed' = (IF o.signed THEN signed \cup {o.v} ELSE signed)
            /\ UNCHANGED <<broken, here, list, file, going, given, tries, ran>> /\ Said

\* The list is looked at, the signature before anything in it.
Look == /\ served.signed /\ served.v > here /\ served.v # list
        /\ list' = served.v /\ file' = "none"
        /\ UNCHANGED <<broken, served, serves, here, going, given, tries, ran, signed>> /\ Said

Get == /\ list # None /\ file = "none" /\ tries[list] < MaxTries
       /\ file' = (IF served.v = list /\ served.whole THEN "right" ELSE "wrong")
       /\ UNCHANGED <<broken, served, serves, here, list, going, given, tries, ran, signed>> /\ Said

\* The size and the sum are not those of the list: it is deleted, and that was a try.
Throw == /\ file = "wrong" /\ file' = "none" /\ tries' = [tries EXCEPT ![list] = @ + 1]
         /\ UNCHANGED <<broken, served, serves, here, list, going, given, ran, signed>> /\ Said

\* It is counted before it is begun, so that one that ends the program is counted too.
Hand == /\ file = "right" /\ going = None /\ list # None /\ tries[list] < MaxTries /\ Quiet
        /\ going' = list /\ given' = (file = "right") /\ tries' = [tries EXCEPT ![list] = @ + 1]
        /\ UNCHANGED <<broken, served, serves, here, list, file, ran, signed>> /\ Said

\* It works, and the old one ends here, and its memory with it.
Replace == /\ going # None /\ going \notin broken /\ here' = going /\ going' = None
           /\ ran' = ran \cup {[v |-> going, right |-> given]}
           /\ doing' = "nothing" /\ memory' = {}
           \* What was fetched meanwhile is left alone, unless it is no longer newer.
           /\ IF list > going THEN UNCHANGED <<list, file>> ELSE list' = None /\ file' = "none"
           /\ UNCHANGED <<broken, served, serves, given, tries, disk, came, n, signed>>

\* It does not work here, and is deleted. The old one goes on as if nothing had been, and that
\* version is not tried again.
Fails == /\ going # None /\ going \in broken /\ going' = None /\ tries' = [tries EXCEPT ![going] = MaxTries]
         /\ file' = (IF list = going THEN "none" ELSE file)
         /\ UNCHANGED <<broken, served, serves, here, list, given, ran, signed>> /\ Said

\* The computer goes off in the middle, or something else holds the files. The old one is there as
\* it was, and it was a try. It is not so every time, or no new one would ever be in.
Stops == /\ going # None /\ tries[going] < MaxTries /\ going' = None
         /\ UNCHANGED <<broken, served, serves, here, list, file, given, tries, ran, signed>> /\ Said

Begin == /\ doing = "nothing" /\ n < MaxSaid /\ n' = n + 1 /\ doing' = "recording"
         \* What was handed over is taken back, and that was no try.
         /\ going' = None /\ tries' = (IF going = None THEN tries ELSE [tries EXCEPT ![going] = @ - 1])
         /\ UNCHANGED <<broken, served, serves, here, list, file, given, memory, disk, came, ran, signed>>

End == /\ doing = "recording" /\ doing' = "nothing" /\ memory' = memory \cup {n}
       /\ UNCHANGED <<broken, served, serves, here, list, file, going, given, tries, disk, came, n, ran, signed>>

Write == /\ doing = "nothing" /\ memory # {} /\ disk' = disk \cup memory /\ memory' = {}
         /\ UNCHANGED <<broken, served, serves, here, list, file, going, given, tries, doing, came, n, ran, signed>>

Send(x) == /\ x \in disk /\ disk' = disk \ {x} /\ came' = came \cup {x}
           /\ UNCHANGED <<broken, served, serves, here, list, file, going, given, tries, doing, memory, n, ran, signed>>

Next == (\E o \in Offers : Serve(o)) \/ Look \/ Get \/ Throw \/ Hand \/ Replace \/ Fails \/ Stops
        \/ Begin \/ End \/ Write \/ \E x \in 1..MaxSaid : Send(x)
Spec == Init /\ [][Next]_vars /\ WF_vars(Look) /\ WF_vars(Get) /\ WF_vars(Throw) /\ WF_vars(Hand) /\ WF_vars(Replace)
             /\ WF_vars(Fails) /\ WF_vars(End) /\ WF_vars(Write)

-----------------------------------------------------------------------------
NeverInTheMiddle == [][here' # here => Quiet]_vars
NothingLost == 1..n = (IF doing = "recording" THEN {n} ELSE {}) \cup memory \cup disk \cup came
OnlyOurs == \A one \in ran : one.right /\ one.v \in signed
NeverBack == [][here' >= here /\ here' \notin broken]_vars
TriedEnough == \A v \in Versions : tries[v] <= MaxTries
ItEnds == <>[][FALSE]_<<file, going, here>>
\* For as long as the server has it. One that was tried before may have no tries left.
InTheEnd == \A v \in Versions : LET there == served = [v |-> v, signed |-> TRUE, whole |-> TRUE] IN
    there /\ v \notin broken /\ tries[v] = 0 ~> here >= v \/ ~there
=============================================================================
