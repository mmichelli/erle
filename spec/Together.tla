----------------------------- MODULE Together -----------------------------
(* Two places write in one note: the phone and the desk. What `Vault::change_as_seen` and the
   service's `once=` promise about it.

   Each place holds the note as it last read it, and writes in that. A change says which part it
   means and how that part read (`was`). While the laptop is out of reach changes are kept, in
   order, and sent again until an answer comes. Words are not modelled: each text is a number of
   its own, so two parts read the same only if they hold the same typing.

   Four promises:
     NothingWrittenOver   a part's words go away only by a change from somebody who had read them
     WrittenOnce          a change sent twice is written once
     NothingLost          when nothing waits to be sent, everything typed has been written
     TypedOverIsGone      and nothing a writer typed over or cut still stands *)
EXTENDS Naturals, Sequences

CONSTANTS MaxChanges   \* how many changes are made, by both together

Writers == {"phone", "desk"}

VARIABLES doc,     \* the note at the laptop: parts, in order
          next,    \* the id the next new part gets
          seen,    \* the note as each place last read it, with its own typing in it
          kept,    \* each place's changes not yet answered, oldest first
          reach,   \* whether each place reaches the laptop
          done,    \* the changes the laptop has written, by their `once`
          typed,   \* what each place has typed
          over,    \* what each place has typed over, or cut
          landed,  \* every text that has stood in the note
          took,    \* the words the laptop's last change was told it replaces
          fresh    \* the next text, and the next `once`

vars == <<doc, next, seen, kept, reach, done, typed, over, landed, took, fresh>>

Texts(d) == {d[i].text : i \in DOMAIN d}
Meant(d, id, was) == {i \in DOMAIN d : d[i].id = id /\ d[i].text = was}
Reads(d, was) == {i \in DOMAIN d : d[i].text = was}

\* The part a change means: the one it names, if it still reads as it did. If not, the one that
\* reads so, wherever it is (a typing that was put beside has another id than its writer knows).
Where(d, id, was) ==
    IF Meant(d, id, was) # {} THEN CHOOSE i \in Meant(d, id, was) : TRUE
    ELSE IF Reads(d, was) # {} THEN CHOOSE i \in Reads(d, was) : TRUE ELSE 0

Named(d, id) == IF \E i \in DOMAIN d : d[i].id = id THEN CHOOSE i \in DOMAIN d : d[i].id = id ELSE Len(d)
After(d, i, part) == SubSeq(d, 1, i) \o <<part>> \o SubSeq(d, i + 1, Len(d))
Without(d, i) == SubSeq(d, 1, i - 1) \o SubSeq(d, i + 1, Len(d))

Init ==
    /\ doc = <<[id |-> 0, text |-> 0]>> /\ next = 1
    /\ seen = [w \in Writers |-> doc]
    /\ kept = [w \in Writers |-> <<>>]
    /\ reach \in [Writers -> BOOLEAN]
    /\ done = {} /\ landed = {0} /\ took = {} /\ fresh = 1
    /\ typed = [w \in Writers |-> {}] /\ over = [w \in Writers |-> {}]

\* A place reads the note, when nothing of its own waits.
Read(w) ==
    /\ reach[w] /\ kept[w] = <<>> /\ seen[w] # doc
    /\ seen' = [seen EXCEPT ![w] = doc] /\ took' = {}
    /\ UNCHANGED <<doc, next, kept, reach, done, typed, over, landed, fresh>>

\* The writer types in a part. It is kept whether or not the laptop is in reach.
Type(w, i) ==
    /\ fresh <= MaxChanges /\ i \in DOMAIN seen[w]
    /\ kept' = [kept EXCEPT ![w] = Append(@, [what |-> "rework", id |-> seen[w][i].id, was |-> seen[w][i].text, text |-> fresh, once |-> fresh])]
    /\ seen' = [seen EXCEPT ![w][i].text = fresh]
    /\ typed' = [typed EXCEPT ![w] = @ \cup {fresh}]
    /\ over' = [over EXCEPT ![w] = @ \cup {seen[w][i].text}]
    /\ fresh' = fresh + 1 /\ took' = {}
    /\ UNCHANGED <<doc, next, reach, done, landed>>

Cut(w, i) ==
    /\ fresh <= MaxChanges /\ i \in DOMAIN seen[w]
    /\ kept' = [kept EXCEPT ![w] = Append(@, [what |-> "cut", id |-> seen[w][i].id, was |-> seen[w][i].text, text |-> 0, once |-> fresh])]
    /\ seen' = [seen EXCEPT ![w] = Without(@, i)]
    /\ over' = [over EXCEPT ![w] = @ \cup {seen[w][i].text}]
    /\ fresh' = fresh + 1 /\ took' = {}
    /\ UNCHANGED <<doc, next, reach, done, typed, landed>>

\* The laptop writes a change. A part that reads otherwise than the change says is left as it
\* is: new words go beside it, and a cut is refused.
Write(c) ==
    LET i == Where(doc, c.id, c.was) IN
    IF i # 0
    THEN /\ doc' = IF c.what = "rework" THEN [doc EXCEPT ![i].text = c.text] ELSE Without(doc, i)
         /\ next' = next /\ took' = {c.was} /\ done' = done \cup {c.once}
    ELSE IF c.what = "rework"
         THEN /\ doc' = After(doc, Named(doc, c.id), [id |-> next, text |-> c.text])
              /\ next' = next + 1 /\ took' = {} /\ done' = done \cup {c.once}
         ELSE /\ UNCHANGED <<doc, next, done>> /\ took' = {}

\* A place sends its oldest kept change. It may not arrive, and the answer may not come back:
\* either way the change stays kept and is sent again.
Send(w, arrives, answers) ==
    /\ reach[w] /\ kept[w] # <<>>
    /\ IF arrives /\ Head(kept[w]).once \notin done
       THEN Write(Head(kept[w]))
       ELSE /\ UNCHANGED <<doc, next, done>> /\ took' = {}
    /\ landed' = landed \cup Texts(doc')
    /\ kept' = IF arrives /\ answers THEN [kept EXCEPT ![w] = Tail(@)] ELSE kept
    /\ UNCHANGED <<seen, reach, typed, over, fresh>>

Walk(w) ==
    /\ reach' = [reach EXCEPT ![w] = ~@] /\ took' = {}
    /\ UNCHANGED <<doc, next, seen, kept, done, typed, over, landed, fresh>>

Next == \E w \in Writers :
    \/ Read(w) \/ Walk(w)
    \/ \E i \in 1..(MaxChanges + 1) : Type(w, i) \/ Cut(w, i)
    \/ \E a, b \in BOOLEAN : Send(w, a, b)

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
TypeOK ==
    /\ Len(doc) <= MaxChanges + 1 /\ next <= MaxChanges + 1 /\ fresh <= MaxChanges + 1
    /\ \A w \in Writers : Len(kept[w]) <= MaxChanges

Quiet(w) == kept[w] = <<>>

NothingWrittenOver == [][Texts(doc) \ Texts(doc') \subseteq took']_vars

WrittenOnce == \A i, j \in DOMAIN doc : i # j => doc[i].text # doc[j].text

NothingLost == \A w \in Writers : Quiet(w) => typed[w] \subseteq landed

TypedOverIsGone == \A w \in Writers : Quiet(w) => over[w] \cap Texts(doc) = {}
=============================================================================
