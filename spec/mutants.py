#!/usr/bin/env python3
"""Break each spec here in one deliberate way at a time, and see that TLC notices.

A promise is only worth trusting when breaking it is caught.

Usage: ./mutants.py /path/to/tla2tools.jar ["part of a name" ...]
"""
from concurrent.futures import ThreadPoolExecutor
import os, re, shutil, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))

# (what is broken, text to find, replacement, promises of which one must catch it)
MUTANTS = [
 ("with no key configured the door is open", "Opens(r) == env.keySet /\\ req[r].key", "Opens(r) == ~env.keySet \\/ req[r].key", {"NoKeyNoKeys"}),
 ("the wrong key is let in", "Opens(r) == env.keySet /\\ req[r].key", "Opens(r) == env.keySet", {"NoKeyNoKeys"}),
 ("an upload that is too big is taken", "IF Opens(r) /\\ ~req[r].big THEN \"in\"", "IF Opens(r) THEN \"in\"", {"TooBigIsRefused"}),
 ("an upload that is too big is left hanging", "THEN \"in\" ELSE \"refused\"]", "THEN \"in\" ELSE IF req[r].big THEN \"away\" ELSE \"refused\"]", {"AnsweredInTheEnd"}),
 ("words for the phone are typed here as well", "IF req[r].path = \"say\" THEN Land ELSE \"phone\"", "Land", {"OnePlace", "SaidIsNotLost"}),
 ("a question for the assistant is typed here", "IF env.assistant THEN \"assistant\" ELSE \"nowhere\"", "Land", {"OnePlace"}),
 ("the cleaner not answering loses the words", "         /\\ stage' = [stage EXCEPT ![r] = \"ready\"]",
  "         /\\ stage' = [stage EXCEPT ![r] = IF answered THEN \"ready\" ELSE \"done\"]", {"SaidIsNotLost", "NothingKept"}),
 ("words are typed into the lock screen", "CanType == env.typer /\\ ~env.locked", "CanType == env.typer", {"NotIntoALock"}),
 ("no keyboard, and the clipboard is not tried", "ELSE IF env.clip THEN \"clipboard\" ELSE \"nowhere\"", "ELSE \"nowhere\"", {"SaidIsNotLost"}),
 ("the clipboard is used though a keyboard works", "IF CanType THEN \"typed\" ELSE IF env.clip THEN \"clipboard\" ELSE \"nowhere\"",
  "IF env.clip THEN \"clipboard\" ELSE IF CanType THEN \"typed\" ELSE \"nowhere\"", {"ClipboardLast"}),
 ("a recording that cannot be decoded stays on disk", "DecodeFails(r) ==\n    /\\ stage[r] = \"decoding\"\n    /\\ disk' = [disk EXCEPT ![r] = FALSE] /\\ stage'",
  "DecodeFails(r) ==\n    /\\ stage[r] = \"decoding\"\n    /\\ disk' = disk /\\ stage'", {"NothingKept"}),
 ("a recording with nothing said in it stays on disk", "HearNothing(r) ==\n    /\\ stage[r] = \"listening\" /\\ req[r].quiet\n    /\\ disk' = [disk EXCEPT ![r] = FALSE] /\\ stage'",
  "HearNothing(r) ==\n    /\\ stage[r] = \"listening\" /\\ req[r].quiet\n    /\\ disk' = disk /\\ stage'", {"NothingKept"}),
 ("a recording nobody could hear stays on disk", "NotHeard(r) ==\n    /\\ stage[r] = \"listening\"\n    /\\ disk' = [disk EXCEPT ![r] = FALSE] /\\ stage'",
  "NotHeard(r) ==\n    /\\ stage[r] = \"listening\"\n    /\\ disk' = disk /\\ stage'", {"NothingKept"}),
 ("a recording stays on disk after it is typed", "/\\ logged' = [logged EXCEPT ![r] = env.logText]\n    /\\ disk' = [disk EXCEPT ![r] = FALSE]",
  "/\\ logged' = [logged EXCEPT ![r] = env.logText]\n    /\\ disk' = disk", {"NothingKept"}),
 ("what was typed is logged with logging off", "/\\ logged' = [logged EXCEPT ![r] = env.logText]\n    /\\ stage'", "/\\ logged' = [logged EXCEPT ![r] = TRUE]\n    /\\ stage'", {"NothingWrittenDown"}),
 ("a question for the assistant is logged with logging off", "env.assistant /\\ env.logText]", "env.assistant]", {"NothingWrittenDown"}),
 ("a name the cleaner rewrote is left as it wrote it", "IF used /\\ rewrote THEN Fix(\"raw\") ELSE @", "IF used /\\ rewrote THEN \"raw\" ELSE @", {"NamesHisWay"}),
 ("a word the cleaner made up is typed", "/\\ own' = [own EXCEPT ![r] = FALSE]", "/\\ own' = [own EXCEPT ![r] = answered /\\ invented]", {"YourWords"}),
 ("a recording that was not heard is answered as silence", "NotHeard(r) ==\n    /\\ stage[r] = \"listening\"\n    /\\ disk' = [disk EXCEPT ![r] = FALSE] /\\ stage' = [stage EXCEPT ![r] = \"done\"]\n    /\\ told' = [told EXCEPT ![r] = \"not heard\"]",
  "NotHeard(r) ==\n    /\\ stage[r] = \"listening\"\n    /\\ disk' = [disk EXCEPT ![r] = FALSE] /\\ stage' = [stage EXCEPT ![r] = \"done\"]\n    /\\ told' = [told EXCEPT ![r] = \"silence\"]", {"NotHeardIsNotSilence"}),
]

DOCUMENT = [
 ("a repair brings a word nobody said", "IF doc[i].kind # \"hand\" /\\ ~brings\n       THEN /\\ doc' = Put(i, [doc[i] EXCEPT !.kind = \"repaired\", !.text = @ + 1])",
  "IF doc[i].kind # \"hand\"\n       THEN /\\ doc' = Put(i, [doc[i] EXCEPT !.kind = \"repaired\", !.text = @ + 1, !.foreign = brings])", {"YoursStaysYours"}),
 ("a machine writes over what was done by hand", "IF doc[i].kind # \"hand\" /\\ ~brings", "IF ~brings", {"HandIsNotWrittenOver"}),
 ("undo reaches past a hand edit made outside", "    /\\ ~journal[Len(journal)].wall\n", "", {"NotPastAHandEdit", "UndoIsExact"}),
 ("undo puts back something older than the last change", "    /\\ doc' = journal[Len(journal)].before\n", "    /\\ doc' = journal[1].before\n", {"UndoIsExact"}),
 ("a hand edit made outside can be taken back", "[before |-> doc, wall |-> TRUE])\n    /\\ undone' = <<>>\n    /\\ prev' = doc /\\ last' = \"absorb\"", "[before |-> doc, wall |-> FALSE])\n    /\\ undone' = <<>>\n    /\\ prev' = doc /\\ last' = \"absorb\"", {"NotPastAHandEdit", "UndoIsExact"}),
 ("a change taken back stays to be taken back again", "    /\\ journal' = SubSeq(journal, 1, Len(journal) - 1)\n", "    /\\ journal' = journal\n", {"UndoIsExact"}),
 ("something new is written over by a redo", "wall |-> FALSE])\n    /\\ undone' = <<>>", "wall |-> FALSE])\n    /\\ undone' = undone", {"NotOverANewChange"}),
 ("redo after a hand edit made outside", "wall |-> TRUE])\n    /\\ undone' = <<>>", "wall |-> TRUE])\n    /\\ undone' = undone", {"NotOverANewChange"}),
 ("redo puts back the first thing taken back, not the last", "    /\\ doc' = undone[Len(undone)]", "    /\\ doc' = undone[1]", {"RedoIsExact"}),
 ("a change put back cannot be taken back", "    /\\ journal' = Append(journal, [before |-> doc, wall |-> FALSE])\n    /\\ next' = next\n    /\\ prev' = doc /\\ last' = \"redo\"", "    /\\ journal' = journal\n    /\\ next' = next\n    /\\ prev' = doc /\\ last' = \"redo\"", {"RedoIsExact", "UndoIsExact", "NotPastAHandEdit"}),
]

TOGETHER = [
 ("a part that changed meanwhile is written over", "Meant(d, id, was) == {i \\in DOMAIN d : d[i].id = id /\\ d[i].text = was}",
  "Meant(d, id, was) == {i \\in DOMAIN d : d[i].id = id}", {"NothingWrittenOver"}),
 ("a part that changed meanwhile is cut", "    LET i == Where(doc, c.id, c.was) IN",
  "    LET i == IF c.what = \"cut\" /\\ Named(doc, c.id) # 0 /\\ doc[Named(doc, c.id)].id = c.id THEN Named(doc, c.id) ELSE Where(doc, c.id, c.was) IN", {"NothingWrittenOver"}),
 ("a change sent twice is written twice", "IF arrives /\\ Head(kept[w]).once \\notin done", "IF arrives", {"WrittenOnce"}),
 ("a change is dropped when no answer comes", "kept' = IF arrives /\\ answers THEN [kept EXCEPT ![w] = Tail(@)] ELSE kept",
  "kept' = [kept EXCEPT ![w] = Tail(@)]", {"NothingLost", "TypedOverIsGone"}),  # a dropped typing is lost; a dropped cut still stands
 ("what is typed out of reach is not kept", "    /\\ kept' = [kept EXCEPT ![w] = Append(@, [what |-> \"rework\",",
  "    /\\ kept' = IF ~reach[w] THEN kept ELSE [kept EXCEPT ![w] = Append(@, [what |-> \"rework\",", {"NothingLost"}),
 ("a second typing does not find the first, which was put beside", "ELSE IF Reads(d, was) # {} THEN CHOOSE i \\in Reads(d, was) : TRUE ELSE 0", "ELSE 0", {"TypedOverIsGone"}),
 ("new words for a part that changed are thrown away", "         THEN /\\ doc' = After(doc, Named(doc, c.id), [id |-> next, text |-> c.text])",
  "         THEN /\\ doc' = doc", {"NothingLost"}),
]

PHONE = [
 ("a key makes the sheet read as the page does", "now' = Merge(page, new, now)", "now' = new", {"DeskIsNotLost"}),
 ("the laptop writes what it was sent over what is there", "ELSE Merge(r.was, r.now, note)", "ELSE r.now", {"DeskIsNotLost"}),
 ("a change sent twice is done twice", "LET had == r.id \\in done", "LET had == FALSE", {"CutStaysCut", "DeskIsNotLost"}),
 ("it is sent before its name is on the disk", "/\\ disk' = [base |-> base, now |-> now, sent |-> text, id |-> name]", "/\\ disk' = disk", {"CutStaysCut", "TypedIsNotLost"}),
 ("an answer throws away what was typed meanwhile", "now' = IF rest \\/ told = None THEN now ELSE told", "now' = IF told = None THEN now ELSE told", {"TypedIsNotLost"}),
 ("reading the note throws away what waits", "    /\\ ~Waiting /\\ asking = {} /\\ base # note", "    /\\ asking = {} /\\ sent = None /\\ base # note", {"TypedIsNotLost"}),
 ("a recording nobody could read is thrown away", "Answer(r, ~unread)", "Answer(r, TRUE)", {"SaidIsKept"}),
 ("a recording is thrown away when it is sent", "voiceAir' = voiceAir \\cup {r}\n    /\\ UNCHANGED <<laptop, sheet, disk, page, air, asking, voices, hearing", "voiceAir' = voiceAir \\cup {r} /\\ voices' = voices \\ {v}\n    /\\ UNCHANGED <<laptop, sheet, disk, page, air, asking, hearing", {"SaidIsKept"}),
 ("a recording is listened to twice at once", "    /\\ \\A o \\in hearing : o.v # r.v\n", "", {"HeardOnce"}),
 ("a recording sent again is heard again", "IF r.v \\in heard THEN Answer(r, TRUE)", "IF FALSE THEN Answer(r, TRUE)", {"HeardOnce"}),
 ("what came from the laptop is never shown", "/\\ WF_vars(Show) /\\", "/\\", {"InTheEnd"}),
]

FOLLOW = [
 ("the server's words are put here over what was typed meanwhile", "    /\\ IF here = look.m THEN here' = look.o /\\ base' = Agreed(look.o) ELSE UNCHANGED <<here, base>>",
  "    /\\ here' = look.o /\\ base' = Agreed(look.o)", {"NothingLost"}),
 ("this side's words are put on the server over what changed there", "    /\\ IF there = look.o THEN there' = look.m /\\ base' = Agreed(look.m) ELSE UNCHANGED <<there, base>>",
  "    /\\ there' = look.m /\\ base' = Agreed(look.m)", {"NothingLost"}),
 ("where both changed, the server's words win", "       THEN here' = Merge(look.was, look.m, look.o) /\\ base' = Agreed(look.o) /\\ pc' = \"there\"",
  "       THEN here' = look.o /\\ base' = Agreed(look.o) /\\ pc' = \"idle\"", {"NothingLost"}),
 ("with no memory of what they were, what only one side has is dropped", "ELSE here \\cap there]", "ELSE here \\cup there]", {"NothingLost"}),
 ("what was cut on one side comes back from the other", "    {x \\in mine \\cup other : (x \\in mine /\\ x \\in other) \\/ (x \\in mine /\\ x \\notin was) \\/ (x \\in other /\\ x \\notin was)}",
  "    mine \\cup other", {"CutStaysCut"}),
 ("what was written here only is taken as agreed", "       THEN here' = Merge(look.was, look.m, look.o) /\\ base' = Agreed(look.o) /\\ pc' = \"there\"",
  "       THEN here' = Merge(look.was, look.m, look.o) /\\ base' = Agreed(Merge(look.was, look.m, look.o)) /\\ pc' = \"there\"", {"NothingLost", "CutStaysCut"}),
 ("after a write the server refused, it tries the same again and never looks", "    /\\ IF there = look.o THEN there' = look.m /\\ base' = Agreed(look.m) ELSE UNCHANGED <<there, base>>\n    /\\ pc' = \"idle\"",
  "    /\\ IF there = look.o THEN there' = look.m /\\ base' = Agreed(look.m) /\\ pc' = \"idle\" ELSE UNCHANGED <<there, base>> /\\ pc' = \"looked\"", {"Settles", "AnsweredInTheEnd"}),
 ("a note taken away there comes back from here", "    /\\ IF base.known /\\ look.m = base.text\n", "    /\\ IF FALSE\n", {"TakenStays"}),
 ("a note taken away here comes back from there", "    /\\ IF base.known /\\ look.o = base.text\n", "    /\\ IF FALSE\n", {"TakenStays"}),
 ("a note is taken away though it was written in since", "    /\\ IF base.known /\\ look.m = base.text\n", "    /\\ IF base.known\n", {"NothingLost"}),
 ("a note nobody agreed on is taken for one taken away", "    /\\ IF base.known /\\ look.o = base.text\n", "    /\\ IF TRUE\n", {"NothingLost"}),
 ("it is taken away over what was typed since the look", "THEN /\\ IF there = look.o THEN there' = Away /\\ base' = None ELSE UNCHANGED <<there, base>>", "THEN /\\ there' = Away /\\ base' = None", {"NothingLost"}),
 ("what was sent and not answered is not remembered", "    /\\ Remembers(Agreed(text))", "    /\\ UNCHANGED <<sent, cut, unsure, stays>>", {"CutStaysCut", "TakenStays"}),
 ("what was sent is taken as agreed though it did not arrive", "base' = (IF Pending THEN sent ELSE base) /\\ sent' = (IF Pending THEN None ELSE sent)",
  "base' = (IF sent.known THEN sent ELSE base) /\\ sent' = None", {"NothingLost", "CutStaysCut"}),
 ("what was refused is taken as agreed", "    /\\ refuses /\\ pc' = \"idle\" /\\ Remembers(text)\n    /\\ UNCHANGED <<here, there, base,", "    /\\ refuses /\\ pc' = \"idle\" /\\ Remembers(text) /\\ base' = text\n    /\\ UNCHANGED <<here, there,", {"NothingLost"}),
 ("where both changed, a mark that nobody typed is left between the two", "       THEN here' = Merge(look.was, look.m, look.o) /\\", "       THEN here' = Merge(look.was, look.m, look.o) \\cup {MaxTyped} /\\", {"OnlyTyped"}),
]

ROUND = [
 ("the first note that is refused ends the round, every time", "THEN /\\ todo' = todo \\ {n} /\\ resting' = resting \\cup {n}", "THEN /\\ todo' = {} /\\ resting' = resting", {"OthersGoOn", "AnsweredInTheEnd", "Told"}),
 ("a note that was refused is sent again every round", "ELSE IF n \\in resting THEN", "ELSE IF n \\in resting /\\ n \\notin refuses THEN", {"LeftAlone"}),
 ("a note that was refused is never tried again", " /\\ \\A n \\in All : WF_vars(Rest(n))", "", {"OthersGoOn", "AnsweredInTheEnd"}),
 ("a note that is left alone is not told of", "todo' = todo \\ {n} /\\ stuck' = stuck \\cup {n} /\\ UNCHANGED", "todo' = todo \\ {n} /\\ stuck' = stuck /\\ UNCHANGED", {"Told"}),
]

WHOSE = [
 ("the server's word is taken over what is known here", "Received(text, mine, other) == [text |-> text, knows |-> (mine.knows \\cup other.knows) \\cap text]",
  "Received(text, mine, other) == [text |-> text, knows |-> ((mine.knows \\ other.text) \\cup other.knows) \\cap text]", {"NotForgotten", "TheSameCount"}),
 ("a note that reads the same on both is left alone, whatever each knows", "here' = (IF m = o \\/ now # m", "here' = (IF now # m", {"TheSameCount", "NotByMistake"}),
 ("the server is not told", "there' = (IF m = o \\/ now # o THEN Received(now, there, here)", "there' = (IF now # o THEN Received(now, there, there)", {"TheSameCount", "NotByMistake"}),
 ("what comes from elsewhere is by hand", "THEN Received(now, here, there) ELSE here)", "THEN Received(now, here, here) ELSE here)", {"TheSameCount", "NotByMistake"}),
]

SUGGEST = [
 ("an offer that arrives takes the place of the one that is shown", "IF shown \\in all /\\ (shown.sort = \"answer\" \\/ said = {}) THEN {shown}\n", "IF FALSE THEN {shown}\n", {"Steady"}),
 ("what the model said is shown after it was turned off", "edits' = (IF model THEN edits \\cup some ELSE edits)", "edits' = edits \\cup some", {"NothingOfItsStays"}),
 ("it is sent though no model is chosen", "    /\\ model /\\ flight = <<>>", "    /\\ flight = <<>>", {"OnlyWhenChosen"}),
 ("a document that was only opened is sent", "/\\ read = {0} /\\", "/\\ read = {} /\\", {"OnlyWhatIsWritten"}),
 ("what was turned down is offered again", "o.text = tx[o.part] /\\ (o.sort = \"answer\" \\/ o.text \\notin down')", "o.text = tx[o.part]", {"TurnedDown"}),
 ("it is offered for words that were changed since", "{o \\in Offers : o.text = tx[o.part] /\\ (o", "{o \\in Offers : (o", {"OnlyWhatStands"}),
 ("what was written while it read is taken as read", "    /\\ UNCHANGED <<model, read, flight, slips, edits, wish, answers, down, asked, turns>>", "    /\\ read' = (IF flight # <<>> THEN read \\cup {fresh} ELSE read)\n    /\\ UNCHANGED <<model, flight, slips, edits, wish, answers, down, asked, turns>>", {"InTheEnd", "AnsweredInTheEnd"}),
]

ASKED = [
 ("an answer waits behind what is shown", "(shown.sort = \"answer\" \\/ said = {}) THEN {shown}", "TRUE THEN {shown}", {"AnswersFirst"}),
 ("the writer goes elsewhere, and what they asked for is not shown", "(IF said # {} THEN said ELSE IF best", "(IF best", {"AnswersFirst"}),
]

HELD = [
 ("what is held is thrown away once it was tried", "held' = Append(held, [n |-> n', after |-> after])", "held' = held", {"SaidOnce", "NothingKept"}),
 ("it lands and is held as well", "Half /\\ held' = Tail(held)", "Half /\\ FALSE /\\ held' = Tail(held)", {"SaidOnce", "InTheEnd", "AnsweredInTheEnd"}),
 ("it is said to be saved and is only in memory", "disk' = Append(disk, [n |-> n', after |-> after])", "disk' = disk", {"SaidOnce"}),
 ("what waits is forgotten when the service ends", "held' = disk", "held' = <<>>", {"SaidOnce", "NothingKept"}),
 ("the recording stays on the disk when it has landed", "disk' = Tail(disk)", "disk' = disk", {"NothingKept"}),
 ("the recording is deleted before its words are written", "    /\\ Half /\\ held' = Tail(held)", "    /\\ held # <<>> /\\ held' = Tail(held)", {"SaidOnce"}),
 ("what was written before it was stopped is written again", "    /\\ ears /\\ held # <<>> /\\ ~Half", "    /\\ ears /\\ held # <<>> /\\ (~Half \\/ stops > 0)", {"SaidOnce"}),
 ("where the ones before it stand is forgotten when the service ends", "UNCHANGED <<doc, disk, moved, ears, caret, n, cuts, changes, turn, place, gone>>", "moved' = <<>> /\\ UNCHANGED <<doc, disk, ears, caret, n, cuts, changes, turn, place, gone>>", {"InOrder"}),
 ("the next goes to the same place as the one before it", "Past(after) == IF after \\in DOMAIN moved /\\ In(doc, moved[after]) THEN Past(moved[after]) ELSE after", "Past(after) == after", {"InOrder"}),
 ("the last one held lands first", "one == Head(held)  after == Past(one.after) IN doc'", "one == held[Len(held)]  after == Past(one.after) IN doc'", {"SaidOnce", "InOrder"}),
 ("the end is where the document ends when it lands", "ELSE IF doc = <<>> THEN First ELSE doc[Len(doc)]", "ELSE End", {"InOrder"}),
 ("the caret stays before what was said", "caret' = (IF caret = End THEN End ELSE n')", "caret' = caret", {"InOrder"}),
 ("it lands before the part it was said after", "IF In(d, after) THEN After(d, At(d, after), x)", "IF In(d, after) THEN After(d, At(d, after) - 1, x)", {"InPlace"}),
]

PEOPLE = [
 ("a guest writes in the owner's folder", "Folder(r) == req[r].as", "Folder(r) == Owner", {"Apart"}),
 ("a guest types into the owner's window", "wants = \"note\" \\/ k.who = Owner", "TRUE", {"OwnersOwn"}),
 ("a key that was taken back still opens", "Known(k) == k \\in good", "Known(k) == k.who # None", {"KeyOpens"}),
 ("a key that is nobody's opens", "Known(k) == k \\in good", "Known(k) == k \\in good \\/ k.who = None", {"KeyOpens"}),
 ("who is removed loses their notes", "    /\\ notes' = notes\n", "    /\\ notes' = {x \\in notes : x.in # p}\n", {"NothingTaken"}),
 ("a request that is refused is not answered", "THEN \"in\" ELSE \"answered\"", "THEN \"in\" ELSE \"door\"", {"Answered", "AnsweredInTheEnd"}),
]

UPDATE = [
 ("it is put in while something is recorded", "tries[list] < MaxTries /\\ Quiet", "tries[list] < MaxTries /\\ memory = {}", {"NeverInTheMiddle", "NothingLost"}),
 ("it is put in while what was typed is not written down", "tries[list] < MaxTries /\\ Quiet", "tries[list] < MaxTries /\\ doing = \"nothing\"", {"NeverInTheMiddle", "NothingLost"}),
 ("the writer begins to speak, and it goes on", "/\\ going' = None /\\ tries' = (IF going = None THEN tries ELSE [tries EXCEPT ![going] = @ - 1])", "/\\ UNCHANGED <<going, tries>>", {"NeverInTheMiddle", "NothingLost"}),
 ("what waits to be sent goes with the old one", "/\\ UNCHANGED <<broken, served, serves, given, tries, disk, came, n, signed>>", "/\\ disk' = {} /\\ UNCHANGED <<broken, served, serves, given, tries, came, n, signed>>", {"NothingLost"}),
 ("a list that nobody signed is taken", "Look == /\\ served.signed /\\", "Look == /\\", {"OnlyOurs"}),
 ("a file with another sum is put in", "Hand == /\\ file = \"right\"", "Hand == /\\ file # \"none\"", {"OnlyOurs"}),
 ("an old release is offered as a new one", "served.v > here /\\ served.v # list", "served.v # here /\\ served.v # list", {"NeverBack"}),
 ("the older of two lists is put in after the newer", "IF list > going THEN UNCHANGED <<list, file>> ELSE list' = None /\\ file' = \"none\"", "UNCHANGED list /\\ file' = \"none\"", {"NeverBack"}),
 ("one that does not work is put in", "/\\ going \\notin broken /\\ here' = going", "/\\ here' = going", {"NeverBack"}),
 ("one that does not work is tried again", "![going] = MaxTries]", "![going] = 0]", {"AnsweredInTheEnd"}),
 ("one that fails is tried for ever", "given' = (file = \"right\") /\\ tries' = [tries EXCEPT ![list] = @ + 1]", "given' = (file = \"right\") /\\ tries' = tries", {"TriedEnough", "AnsweredInTheEnd"}),
 ("a wrong file is fetched for ever", "/\\ file' = \"none\" /\\ tries' = [tries EXCEPT ![list] = @ + 1]", "/\\ file' = \"none\" /\\ tries' = tries", {"AnsweredInTheEnd"}),
 ("one that was taken back counts as tried", "[tries EXCEPT ![going] = @ - 1])", "tries)", {"InTheEnd", "AnsweredInTheEnd"}),
 ("a wrong file is kept", " /\\ WF_vars(Throw)", "", {"InTheEnd", "AnsweredInTheEnd"}),
]

WINDOW = [
 ("the desk answers before it has written it down", "           /\\ disk' = [disk EXCEPT !.now = new]\n", "           /\\ disk' = disk\n", {"WrittenIsKept"}),
 ("the desk takes what the window sends over what it has", "LET new == Merge(r.was, r.now, now)", "LET new == r.now", {"NobodyOverwritten"}),
 ("an answer is shown over what was typed meanwhile", "still == page = r.now", "still == TRUE", {"WrittenIsKept"}),
 ("after an answer the window believes the desk has what was typed meanwhile", "seen' = (IF still THEN new ELSE r.now)", "seen' = (IF still THEN new ELSE page)", {"WrittenIsKept", "InTheEnd"}),
 ("news from elsewhere is shown over what was not handed yet", "Show == asked = {} /\\ page = seen /\\ page # now", "Show == asked = {} /\\ page # now", {"WrittenIsKept"}),
 ("the service writes what it was sent over what is there", "ELSE Merge(r.was, r.now, note)", "ELSE r.now", {"NobodyOverwritten"}),
 ("a change sent twice is done twice", "LET had == r.id \\in done", "LET had == FALSE", {"CutStaysCut", "NobodyOverwritten"}),
 ("it is sent before its name is on the disk", "/\\ disk' = [base |-> base, now |-> now, sent |-> text, id |-> name]", "/\\ disk' = disk", {"CutStaysCut", "WrittenIsKept"}),
 ("an answer from the service throws away what was typed meanwhile", "n == IF keep THEN now ELSE told", "n == IF told = None THEN now ELSE told", {"WrittenIsKept"}),
 ("reading the note throws away what waits", "    /\\ ~Waiting /\\ asking = {} /\\ base # note", "    /\\ asking = {} /\\ sent = None /\\ base # note", {"WrittenIsKept"}),
 ("it goes where the caret is when it is sent", "at |-> where[v], copy", "at |-> caret, copy", {"SaidWhereAsked"}),
 ("a recording is thrown away when nothing could hear it", "/\\ Answer(r, ~unread)", "/\\ Answer(r, TRUE)", {"SaidIsKept"}),
 ("a recording sent twice is heard twice", "/\\ IF r.v \\in heard THEN Answer(r, TRUE) /\\ UNCHANGED hearing", "/\\ IF FALSE THEN Answer(r, TRUE) /\\ UNCHANGED hearing", {"HeardOnce"}),
 ("the window never hands what was typed", "    /\\ WF_vars(Hand) /\\ WF_vars", "    /\\ WF_vars", {"InTheEnd"}),
 ("the window is never told what was written elsewhere", " /\\ WF_vars(Show)\n", "\n", {"InTheEnd"}),
]

def run(jar, d, name="Erle"):
    out = subprocess.run(["java", "-XX:+UseParallelGC", "-Djava.io.tmpdir=" + d, "-cp", jar, "tlc2.TLC", "-workers", "2",
                          "-metadir", os.path.join(d, "states"), "-config", name + ".cfg", name.split("-")[0]], cwd=d, capture_output=True, text=True).stdout
    hit = set(re.findall(r"(?:Invariant|Action property|Temporal property) (\w+) (?:is|was) violated", out))
    # Older versions do not say which: only this one is about what happens in the end.
    if "Temporal properties were violated" in out: hit.add("InTheEnd" if name in ("Phone", "Window") else "AnsweredInTheEnd")
    if not hit and "No error has been found" not in out:
        hit.add("TLC-ERROR: " + " | ".join(l for l in out.splitlines() if "rror" in l or "violated" in l)[:300])
    return hit

def one(jar, name, what, old, new, expect):
    """What became of one broken spec, and whether it was caught."""
    spec = open(os.path.join(HERE, name.split("-")[0] + ".tla")).read()
    if spec.count(old) != 1:
        return False, f"BROKEN   {what}: its text is there {spec.count(old)} times"
    with tempfile.TemporaryDirectory() as d:
        open(os.path.join(d, name.split("-")[0] + ".tla"), "w").write(spec.replace(old, new))
        shutil.copy(os.path.join(HERE, name + ".cfg"), d)
        hit = run(jar, d, name)
    ok = bool(hit & expect)
    return ok, f"{'caught  ' if ok else 'SURVIVED'} {what} -> {', '.join(sorted(hit)) or 'nothing'}"

def main():
    jar, only = os.path.abspath(sys.argv[1]), sys.argv[2:]
    all = [(jar, name, *m) for name, mutants in (("Erle", MUTANTS), ("Document", DOCUMENT), ("Together", TOGETHER), ("Phone", PHONE), ("Follow", FOLLOW), ("Round", ROUND), ("Whose", WHOSE), ("Suggest", SUGGEST), ("Suggest-asked", ASKED), ("Held", HELD), ("People", PEOPLE), ("Update", UPDATE), ("Window", WINDOW))
           for m in mutants if not only or any(o in m[0] for o in only)]
    survived = 0
    # Each has two threads of its own.
    with ThreadPoolExecutor(max(1, (os.cpu_count() or 2) // 2)) as pool:
        for ok, said in pool.map(lambda m: one(*m), all):
            survived += not ok
            print(said, flush=True)
    print(f"\n{survived} not caught as expected" if survived else f"\nall {len(all)} mutants caught")
    sys.exit(1 if survived else 0)

main()
