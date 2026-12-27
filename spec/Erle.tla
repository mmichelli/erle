------------------------------ MODULE Erle ------------------------------
(***************************************************************************)
(* The laptop end: requests come in from a phone, some with the key and    *)
(* some without, and each is a recording to hear, words to type, or a      *)
(* question for the assistant.  The recogniser, the cleaner, the decoder,  *)
(* the keyboard and the clipboard may each fail.                           *)
(*                                                                         *)
(* WHAT IT PROMISES                                                        *)
(*  1. NO KEY, NO KEYS - without the right key nothing is written to disk, *)
(*     heard, typed, forwarded or logged.  No key configured is no key.    *)
(*  2. TOO BIG IS REFUSED - an upload over the cap never reaches the disk. *)
(*  3. ONE PLACE - the words go where the request said and nowhere else:   *)
(*     typed here, back to the phone, or to the assistant.                 *)
(*  4. SAID IS NOT LOST - what the recogniser heard lands, whether or not  *)
(*     the cleaner answers, as long as a keyboard or the clipboard works.  *)
(*  5. CLIPBOARD LAST - the clipboard is used only when no keyboard works. *)
(*  6. NOTHING KEPT - when a request is over, however it ended, there is   *)
(*     no recording of it on disk.  One that is held until something can   *)
(*     hear it is in Held.tla.                                             *)
(*  7. NOTHING WRITTEN DOWN - the words are in the log only when logging   *)
(*     them was turned on.                                                 *)
(*  8. NAMES YOUR WAY - what lands has the names spelled from the table,   *)
(*     also when the cleaner rewrote one.                                  *)
(*  9. YOUR WORDS - every word that lands was said.  The cleaner may take  *)
(*     words out; an answer with a word of its own in it is not used.      *)
(* 10. ANSWERED IN THE END - every request gets an answer.                 *)
(* 11. NOT INTO A LOCK - nothing is typed while the screen is locked: the  *)
(*     window with focus is then the one that asks for the password.       *)
(* 12. NOT HEARD IS NOT SILENCE - a recording with words in it that could   *)
(*     not be heard is never answered as one with none: the phone keeps    *)
(*     what it is told was not heard, and lets silence go.                 *)
(*                                                                         *)
(* WHAT IT DOES NOT PROMISE: anything once somebody else has the key, and  *)
(* a recording on disk when the server is killed in the middle of one, and *)
(* a screen that locks while a sentence is already being typed.            *)
(***************************************************************************)
EXTENDS Naturals

CONSTANTS
    Requests   \* how many requests are in flight at once   (model checking only)

Reqs  == 1..Requests
Paths == {"say", "transcribe", "type", "bobby"}

VARIABLES
    env,      \* how it was started, and which of the things around it work
    req,      \* what each request is: where it is posted, its key, its size, and
              \* whether nothing was said in it
    stage,    \* how far each request has come
    disk,     \* whether a recording of it is on disk
    heard,    \* whether the recogniser made words of it
    text,     \* the names in those words: "none", "raw" as heard, "fixed" from the table
    landed,   \* where the words ended up
    logged,   \* whether the words are in the log
    own,      \* whether the words hold one the cleaner made up
    told      \* what the phone is told came of its recording

vars == <<env, req, stage, disk, heard, text, landed, logged, own, told>>

Envs == [keySet : BOOLEAN, logText : BOOLEAN, assistant : BOOLEAN, typer : BOOLEAN, clip : BOOLEAN,
         locked : BOOLEAN]
Final == {"refused", "done"}

TypeOK ==
    /\ env \in Envs
    /\ req \in [Reqs -> [path : Paths, key : BOOLEAN, big : BOOLEAN, quiet : BOOLEAN]]
    /\ stage \in [Reqs -> {"away", "in", "decoding", "listening", "cleaning", "ready"} \cup Final]
    /\ disk \in [Reqs -> BOOLEAN] /\ heard \in [Reqs -> BOOLEAN]
    /\ text \in [Reqs -> {"none", "raw", "fixed"}]
    /\ landed \in [Reqs -> {"nowhere", "typed", "clipboard", "phone", "assistant"}]
    /\ logged \in [Reqs -> BOOLEAN] /\ own \in [Reqs -> BOOLEAN]
    /\ told \in [Reqs -> {"nothing yet", "words", "silence", "not heard"}]

Init ==
    /\ env \in Envs
    /\ req \in [Reqs -> [path : Paths, key : BOOLEAN, big : BOOLEAN, quiet : BOOLEAN]]
    /\ stage = [r \in Reqs |-> "away"]
    /\ disk = [r \in Reqs |-> FALSE] /\ heard = [r \in Reqs |-> FALSE]
    /\ text = [r \in Reqs |-> "none"]
    /\ landed = [r \in Reqs |-> "nowhere"]
    /\ logged = [r \in Reqs |-> FALSE]
    /\ own = [r \in Reqs |-> FALSE]
    /\ told = [r \in Reqs |-> "nothing yet"]

(***************************************************************************)
(* The door.                                                               *)
(***************************************************************************)

Opens(r) == env.keySet /\ req[r].key

\* A refusal is an answer: an upload that is too big is read and thrown away, not hung up on.
Arrive(r) ==
    /\ stage[r] = "away"
    /\ stage' = [stage EXCEPT ![r] = IF Opens(r) /\ ~req[r].big THEN "in" ELSE "refused"]
    /\ UNCHANGED <<env, req, disk, heard, text, landed, logged, own, told>>

(***************************************************************************)
(* Words that are already words.                                           *)
(***************************************************************************)

CanType == env.typer /\ ~env.locked

\* The keyboards in order, then the clipboard, then nothing.
Land == IF CanType THEN "typed" ELSE IF env.clip THEN "clipboard" ELSE "nowhere"

TypeIt(r) ==
    /\ stage[r] = "in" /\ req[r].path = "type"
    /\ landed' = [landed EXCEPT ![r] = Land]
    /\ logged' = [logged EXCEPT ![r] = env.logText]
    /\ stage' = [stage EXCEPT ![r] = "done"]
    /\ UNCHANGED <<env, req, disk, heard, text, own, told>>

Forward(r) ==
    /\ stage[r] = "in" /\ req[r].path = "bobby"
    /\ landed' = [landed EXCEPT ![r] = IF env.assistant THEN "assistant" ELSE "nowhere"]
    /\ logged' = [logged EXCEPT ![r] = env.assistant /\ env.logText]
    /\ stage' = [stage EXCEPT ![r] = "done"]
    /\ UNCHANGED <<env, req, disk, heard, text, own, told>>

(***************************************************************************)
(* A recording: onto the disk, decoded, heard, cleaned, and off the disk.  *)
(***************************************************************************)

Fix(t) == IF t = "raw" THEN "fixed" ELSE t

Write(r) ==
    /\ stage[r] = "in" /\ req[r].path \in {"say", "transcribe"}
    /\ disk' = [disk EXCEPT ![r] = TRUE]
    /\ stage' = [stage EXCEPT ![r] = "decoding"]
    /\ UNCHANGED <<env, req, heard, text, landed, logged, own, told>>

DecodeOk(r) ==
    /\ stage[r] = "decoding"
    /\ stage' = [stage EXCEPT ![r] = "listening"]
    /\ UNCHANGED <<env, req, disk, heard, text, landed, logged, own, told>>

DecodeFails(r) ==
    /\ stage[r] = "decoding"
    /\ disk' = [disk EXCEPT ![r] = FALSE] /\ stage' = [stage EXCEPT ![r] = "done"]
    /\ told' = [told EXCEPT ![r] = "not heard"]
    /\ UNCHANGED <<env, req, heard, text, landed, logged, own>>

\* The names are put right before the cleaner sees them: it leaves a name it knows alone.
Hear(r) ==
    /\ stage[r] = "listening" /\ ~req[r].quiet
    /\ heard' = [heard EXCEPT ![r] = TRUE]
    /\ text' = [text EXCEPT ![r] = Fix("raw")]
    /\ stage' = [stage EXCEPT ![r] = "cleaning"]
    /\ UNCHANGED <<env, req, disk, landed, logged, own, told>>

HearNothing(r) ==
    /\ stage[r] = "listening" /\ req[r].quiet
    /\ disk' = [disk EXCEPT ![r] = FALSE] /\ stage' = [stage EXCEPT ![r] = "done"]
    /\ told' = [told EXCEPT ![r] = "silence"]
    /\ UNCHANGED <<env, req, heard, text, landed, logged, own>>

\* The recogniser does not answer, whatever is in the recording.
NotHeard(r) ==
    /\ stage[r] = "listening"
    /\ disk' = [disk EXCEPT ![r] = FALSE] /\ stage' = [stage EXCEPT ![r] = "done"]
    /\ told' = [told EXCEPT ![r] = "not heard"]
    /\ UNCHANGED <<env, req, heard, text, landed, logged, own>>

\* The cleaner may answer or not, and when it answers it may have rewritten a name, or put in
\* a word of its own.
Clean(r) ==
    /\ stage[r] = "cleaning"
    /\ \E answered \in BOOLEAN, rewrote \in BOOLEAN, invented \in BOOLEAN :
         \* An answer with a word in it that was not said is not used: what was heard stands.
         /\ LET used == answered /\ ~invented
            IN /\ text' = [text EXCEPT ![r] = IF used /\ rewrote THEN Fix("raw") ELSE @]
               /\ own' = [own EXCEPT ![r] = FALSE]
         /\ stage' = [stage EXCEPT ![r] = "ready"]
    /\ UNCHANGED <<env, req, disk, heard, landed, logged, told>>

Deliver(r) ==
    /\ stage[r] = "ready"
    /\ landed' = [landed EXCEPT ![r] = IF req[r].path = "say" THEN Land ELSE "phone"]
    /\ logged' = [logged EXCEPT ![r] = env.logText]
    /\ disk' = [disk EXCEPT ![r] = FALSE] /\ stage' = [stage EXCEPT ![r] = "done"]
    /\ told' = [told EXCEPT ![r] = "words"]
    /\ UNCHANGED <<env, req, heard, text, own>>

Next == \E r \in Reqs :
    \/ Arrive(r) \/ TypeIt(r) \/ Forward(r) \/ Write(r) \/ DecodeOk(r) \/ DecodeFails(r)
    \/ Hear(r) \/ HearNothing(r) \/ NotHeard(r) \/ Clean(r) \/ Deliver(r)

Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

(***************************************************************************)
(* The promises.                                                           *)
(***************************************************************************)

HasKey(r) == req[r].key /\ env.keySet

NoKeyNoKeys == \A r \in Reqs : ~HasKey(r) =>
    ~disk[r] /\ ~heard[r] /\ landed[r] = "nowhere" /\ ~logged[r]

TooBigIsRefused == \A r \in Reqs : req[r].big =>
    ~disk[r] /\ ~heard[r] /\ landed[r] = "nowhere"

\* /say also answers the phone with what it typed, to be shown; this is about where the words are put.
OnePlace == \A r \in Reqs : landed[r] \in
    CASE req[r].path \in {"say", "type"} -> {"nowhere", "typed", "clipboard"}
      [] req[r].path = "transcribe"      -> {"nowhere", "phone"}
      [] req[r].path = "bobby"           -> {"nowhere", "assistant"}

SaidIsNotLost == \A r \in Reqs : stage[r] = "done" =>
    /\ (req[r].path = "say" /\ heard[r]) \/ req[r].path = "type" =>
          (CanType \/ env.clip => landed[r] \in {"typed", "clipboard"})
    /\ req[r].path = "transcribe" /\ heard[r] => landed[r] = "phone"

ClipboardLast == \A r \in Reqs :
    /\ landed[r] = "typed" => CanType
    /\ landed[r] = "clipboard" => ~CanType /\ env.clip

NotIntoALock == \A r \in Reqs : landed[r] = "typed" => ~env.locked

NothingKept == \A r \in Reqs : stage[r] \in Final => ~disk[r]

NothingWrittenDown == \A r \in Reqs : logged[r] => env.logText

NamesHisWay == \A r \in Reqs : heard[r] /\ stage[r] \in {"ready", "done"} => text[r] = "fixed"

YourWords == \A r \in Reqs : ~own[r]

NotHeardIsNotSilence == \A r \in Reqs : stage[r] = "done" /\ req[r].path \in {"say", "transcribe"} =>
    IF heard[r] THEN told[r] = "words" ELSE told[r] = "not heard" \/ (told[r] = "silence" /\ req[r].quiet)

AnsweredInTheEnd == <>(\A r \in Reqs : stage[r] \in Final)
=============================================================================
