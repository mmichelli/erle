------------------------------ MODULE Suggest ------------------------------
(* What is suggested while somebody writes, and what is sent to the model for it, where that
   happens by itself: on the Mac, in `apps/mac/Sources/Erle/Offering.swift` and `Desk.swift`, and
   on Linux and Windows, in `crates/gtk/src/offering.rs` and `writing.rs`. There the checker's
   offers may be about any part. On the phone it is asked for each time.

   A document is parts, and each text a number of its own, so that two parts read the same only
   if they are the same typing. There are two sorts of offer: what the checker found, which is
   on this machine, and what the model suggests. One is shown at a time.

     OnlyWhenChosen     nothing is sent with no model chosen,
     NothingOfItsStays  and nothing it said is shown any more
     OnlyWhatIsWritten  a document that was only opened is not sent by itself
     OnlyWhatStands     what is shown is about words that stand as they were when they were read
     TurnedDown         what was turned down is not offered again
     Steady             what is shown changes only when the writer does something
     InTheEnd           what was written is read once the writing stops *)
EXTENDS Naturals, FiniteSets

CONSTANTS Parts, MaxText, MaxTurns

VARIABLES model,      \* whether one is chosen
          text,       \* what each part reads
          caret,      \* the part being written in
          read,       \* the texts that were there when it was opened, or were sent since
          flight,     \* what is with the model: the parts as they read when it was sent, or Nothing
          slips,      \* the texts in which the checker found something
          edits,      \* the texts the model has a suggestion about
          down,       \* the texts whose offers were turned down
          shown,      \* what is offered: [sort, part, text], or Nothing
          asked,      \* every text that was sent, or was the model's own; only this account knows
          fresh, turns, did
vars == <<model, text, caret, read, flight, slips, edits, down, shown, asked, fresh, turns, did>>

Nothing == [sort |-> "none", part |-> 0, text |-> 0]
Texts == 0..MaxText
Offers == [sort : {"slip", "edit"}, part : Parts, text : Texts]
Unread == \E p \in Parts : text[p] \notin read

\* Every offer about words that stand and were not turned down.
Standing(tx, sl, ed) == {o \in Offers : o.text = tx[o.part] /\ o.text \notin down'
                                        /\ (o.sort = "slip" => o.text \in sl /\ o.part = caret')
                                        /\ (o.sort = "edit" => o.text \in ed)}
\* What to show: what is shown already, for as long as it stands; or else the next one, the part
\* that is being written in first.
Offer(tx, sl, ed) ==
    LET all == Standing(tx, sl, ed)
        here == {o \in all : o.part = caret'}
        best == {o \in here : o.sort = "edit"}
    IN shown' \in (IF shown \in all THEN {shown}
                   ELSE IF best # {} THEN best ELSE IF here # {} THEN here
                   ELSE IF all # {} THEN all ELSE {Nothing})

Init ==
    /\ model \in BOOLEAN /\ caret \in Parts
    /\ text = [p \in Parts |-> 0] /\ read = {0} /\ flight = <<>>
    /\ slips = {} /\ edits = {} /\ down = {} /\ shown = Nothing /\ asked = {0} /\ fresh = 1 /\ turns = 0 /\ did = "open"

\* ---- the writer
Type(p) ==
    /\ fresh <= MaxText /\ fresh' = fresh + 1 /\ did' = "writer"
    /\ text' = [text EXCEPT ![p] = fresh] /\ caret' = p
    /\ UNCHANGED <<model, read, flight, slips, edits, down, asked, turns>>
    /\ Offer(text', slips, edits)

Go(p) ==
    /\ p # caret /\ caret' = p /\ did' = "writer"
    /\ UNCHANGED <<model, text, read, flight, slips, edits, down, asked, fresh, turns>>
    \* The writer looks elsewhere: an offer about there comes before the one that was shown.
    /\ LET all == Standing(text, slips, edits)  here == {o \in all : o.part = p}  best == {o \in here : o.sort = "edit"}
       IN shown' \in (IF best # {} THEN best ELSE IF here # {} THEN here ELSE IF all # {} THEN all ELSE {Nothing})

\* A fix is taken. Its words are the checker's or the model's own: they are not read again.
Take ==
    /\ shown # Nothing /\ fresh <= MaxText /\ fresh' = fresh + 1 /\ did' = "writer"
    /\ text' = [text EXCEPT ![shown.part] = fresh]
    /\ read' = (IF shown.sort = "edit" THEN read \cup {fresh} ELSE read)
    /\ asked' = (IF shown.sort = "edit" THEN asked \cup {fresh} ELSE asked)
    /\ UNCHANGED <<model, caret, flight, slips, edits, down, turns>>
    /\ Offer(text', slips, edits)

KeepMine ==
    /\ shown # Nothing /\ did' = "writer"
    /\ down' = down \cup {shown.text}
    /\ UNCHANGED <<model, text, caret, read, flight, slips, edits, asked, fresh, turns>>
    /\ Offer(text, slips, edits)

\* A model is chosen here or on the server that is followed, or none is any more.
Turn ==
    /\ turns < MaxTurns /\ turns' = turns + 1 /\ did' = "writer"
    /\ model' = ~model /\ edits' = {}
    /\ UNCHANGED <<text, caret, read, flight, slips, down, asked, fresh>>
    /\ Offer(text, slips, {})

\* ---- by itself
Check(p) ==
    /\ text[p] \notin slips /\ text[p] # 0 /\ did' = "itself"
    /\ slips' = slips \cup {text[p]}
    /\ UNCHANGED <<model, text, caret, read, flight, edits, down, asked, fresh, turns>>
    /\ Offer(text, slips', edits)

Send ==
    /\ model /\ flight = <<>> /\ Unread /\ did' = "sent"
    /\ flight' = <<text>> /\ read' = read \cup {text[p] : p \in Parts}
    /\ asked' = asked \cup {text[p] : p \in Parts}
    /\ UNCHANGED <<model, text, caret, slips, edits, down, shown, fresh, turns>>

\* An answer comes, with suggestions about some of what was read, or a failure, with none.
Answer ==
    /\ flight # <<>> /\ flight' = <<>> /\ did' = "itself"
    /\ \E some \in SUBSET {flight[1][p] : p \in Parts} :
          edits' = (IF model THEN edits \cup some ELSE edits)
    /\ UNCHANGED <<model, text, caret, read, slips, down, asked, fresh, turns>>
    /\ Offer(text, slips, edits')

Next == (\E p \in Parts : Type(p) \/ Go(p) \/ Check(p)) \/ Take \/ KeepMine \/ Turn \/ Send \/ Answer
Spec == Init /\ [][Next]_vars /\ WF_vars(Send) /\ WF_vars(Answer)

-----------------------------------------------------------------------------
TypeOK == /\ shown \in Offers \cup {Nothing} /\ caret \in Parts /\ text \in [Parts -> Texts]
          /\ edits \cup slips \cup read \cup down \subseteq Texts

OnlyWhenChosen == [][did' = "sent" => model]_vars
NothingOfItsStays == shown.sort = "edit" => model
OnlyWhatIsWritten == [][did' = "sent" => \E p \in Parts : text[p] # 0]_vars
OnlyWhatStands == shown # Nothing => shown.text = text[shown.part]
TurnedDown == shown.text \notin down \/ shown = Nothing
Steady == [][did' # "writer" => shown' = shown \/ shown = Nothing]_vars
InTheEnd == <>[](model => \A p \in Parts : text[p] \in asked)
=============================================================================
