----------------------------- MODULE Document -----------------------------
(* The document, and what `crates/core/src/spine.rs` promises about it.

   A document is blocks. Each knows who put its words there. Words are not modelled: a block's
   text is a number that goes up when the text changes, and `foreign` says whether a word stands
   in it that the writer neither said, typed nor accepted.

   Three promises:
     YoursStaysYours        no block ever holds a word that is nobody's but a machine's
     HandIsNotWrittenOver   a machine never changes a block that was done by hand
     UndoIsExact            undo puts back exactly what stood before Erle's last change still
                            standing, one change at a time,
     NotPastAHandEdit       and never reaches past a hand edit made outside
     RedoIsExact            redo puts back exactly what undo took,
     NotOverANewChange      and only while nothing else has changed since *)
EXTENDS Naturals, Sequences

CONSTANTS MaxBlocks, MaxText, MaxChanges

VARIABLES doc,      \* the blocks, in order
          journal,  \* one entry for each change: what stood before, and whether undo stops there
          undone,   \* what was taken back and may be put back, the last one last
          next,     \* the number the next block gets
          prev,     \* not in the program: what stood before the last step
          last      \* not in the program: what the last step was

vars == <<doc, journal, undone, next, prev, last>>

Kinds == {"said", "repaired", "edited", "hand"}
Block == [id : 0..MaxBlocks, kind : Kinds, text : 0..MaxText, foreign : BOOLEAN]

Init ==
    /\ doc = <<>> /\ journal = <<>> /\ undone = <<>> /\ next = 0 /\ prev = "none" /\ last = "none"

Room == Len(journal) < MaxChanges

\* Every change Erle makes is written down with what stood before, and may be taken back.
Wrote(step) ==
    /\ journal' = Append(journal, [before |-> doc, wall |-> FALSE])
    /\ undone' = <<>>
    /\ prev' = doc /\ last' = step

Put(i, block) == [doc EXCEPT ![i] = block]

\* Something said, typed in Erle, or written by an assistant, as a new block at the end.
Add(kind) ==
    /\ Room /\ Len(doc) < MaxBlocks /\ next < MaxBlocks
    /\ doc' = Append(doc, [id |-> next, kind |-> kind, text |-> 0, foreign |-> FALSE])
    /\ next' = next + 1
    /\ Wrote("add")

\* The cleaner offers a tidier block. It may have made a word up (`brings`).
Repair(i, brings) ==
    /\ Room /\ i \in DOMAIN doc /\ doc[i].text < MaxText
    /\ IF doc[i].kind # "hand" /\ ~brings
       THEN /\ doc' = Put(i, [doc[i] EXCEPT !.kind = "repaired", !.text = @ + 1])
            /\ next' = next
            /\ Wrote("machine")
       ELSE /\ UNCHANGED <<doc, journal, undone, next, prev>> /\ last' = "refused"

\* The writer changes a block by hand, in Erle.
Hand(i) ==
    /\ Room /\ i \in DOMAIN doc /\ doc[i].text < MaxText
    /\ doc' = Put(i, [doc[i] EXCEPT !.kind = "hand", !.text = @ + 1])
    /\ next' = next
    /\ Wrote("hand")

\* The writer accepts a suggestion from the editor, or an assistant they asked writes it (`erle mcp`).
Accept(i) ==
    /\ Room /\ i \in DOMAIN doc /\ doc[i].text < MaxText
    /\ doc' = Put(i, [doc[i] EXCEPT !.kind = "edited", !.text = @ + 1])
    /\ next' = next
    /\ Wrote("accept")

\* The writer takes an answer that is about two blocks: one stands instead, and it is one change.
AcceptOver(i) ==
    /\ Room /\ i \in DOMAIN doc /\ i + 1 \in DOMAIN doc /\ next <= MaxBlocks
    /\ doc' = SubSeq(doc, 1, i - 1) \o <<[id |-> next, kind |-> "edited", text |-> 0, foreign |-> FALSE]>> \o SubSeq(doc, i + 2, Len(doc))
    /\ next' = next + 1
    /\ Wrote("accept")

\* The first block goes last. No word changes.
Move ==
    /\ Room /\ Len(doc) > 1
    /\ doc' = Append(Tail(doc), Head(doc))
    /\ next' = next
    /\ Wrote("move")

Cut ==
    /\ Room /\ Len(doc) > 0
    /\ doc' = Tail(doc)
    /\ next' = next
    /\ Wrote("cut")

\* The note was changed outside Erle. It is by hand now, and undo does not go past it.
Absorb(i) ==
    /\ Room /\ i \in DOMAIN doc /\ doc[i].text < MaxText
    /\ doc' = Put(i, [doc[i] EXCEPT !.kind = "hand", !.text = @ + 1])
    /\ next' = next
    /\ journal' = Append(journal, [before |-> doc, wall |-> TRUE])
    /\ undone' = <<>>
    /\ prev' = doc /\ last' = "absorb"

\* Take back the last change still standing, if it is Erle's to take back. Asked again, it takes
\* back the one before.
Undo ==
    /\ Len(journal) > 0
    /\ ~journal[Len(journal)].wall
    /\ doc' = journal[Len(journal)].before
    /\ journal' = SubSeq(journal, 1, Len(journal) - 1)
    /\ undone' = Append(undone, doc)
    /\ next' = next
    /\ prev' = doc /\ last' = "undo"

\* Put back what was last taken back. It can be taken back again.
Redo ==
    /\ Len(undone) > 0
    /\ doc' = undone[Len(undone)]
    /\ undone' = SubSeq(undone, 1, Len(undone) - 1)
    /\ journal' = Append(journal, [before |-> doc, wall |-> FALSE])
    /\ next' = next
    /\ prev' = doc /\ last' = "redo"

Next ==
    \/ \E k \in {"said", "hand", "edited"} : Add(k)
    \/ \E i \in 1..MaxBlocks : \E b \in BOOLEAN : Repair(i, b)
    \/ \E i \in 1..MaxBlocks : Hand(i) \/ Accept(i) \/ AcceptOver(i) \/ Absorb(i)
    \/ Move \/ Cut \/ Undo \/ Redo

Spec == Init /\ [][Next]_vars

-----------------------------------------------------------------------------
TypeOK ==
    /\ doc \in Seq(Block) /\ Len(doc) <= MaxBlocks
    /\ Len(journal) <= MaxChanges

YoursStaysYours == \A i \in DOMAIN doc : ~doc[i].foreign

HandIsNotWrittenOver ==
    [][last' = "machine" => \A i \in DOMAIN doc : doc[i].kind = "hand" => doc'[i] = doc[i]]_vars

UndoIsExact ==
    [][last' = "undo" => Len(journal) > 0 /\ ~journal[Len(journal)].wall /\ doc' = journal[Len(journal)].before
                         /\ Len(journal') = Len(journal) - 1]_vars

NotPastAHandEdit == [][last = "absorb" => last' # "undo"]_vars

\* Straight after an undo, what stands is what stood before it; and an undo after a redo gives
\* back what the redo was made on.
RedoIsExact ==
    [][/\ last = "undo" /\ last' = "redo" => doc' = prev
       /\ last = "redo" /\ last' = "undo" => doc' = prev]_vars

NotOverANewChange == [][last' = "redo" => last \in {"undo", "redo", "refused"}]_vars
=============================================================================
