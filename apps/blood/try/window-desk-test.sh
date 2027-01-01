#!/usr/bin/env bash
# window-desk-test.sh: the real window with the real desk (`erle-desk`) and the real service, on a desktop nobody sees.
# The service runs on a folder of its own with a stand-in for the recogniser (crates/desk/examples/stand-in-service.rs),
# and the desk has a home of its own: nothing of whoever sits here is touched. Typed, killed (the window, the desk, the
# service), opened again, and each time the folder is looked at; spoken into, with the recogniser of the tests.
# And it goes to another note through the list, and back. Rows 1, 2, 3, 4 and L1 of spec/parity.md.
#   DESK_BIN   where cargo put `erle-desk` and `examples/stand-in-service` (default: the debug folder of CARGO_TARGET_DIR)
set -u
. "$(dirname "$0")/hidden.sh"
BIN="${DESK_BIN:-${CARGO_TARGET_DIR:-$TRY/../../../target}/debug}"
[ -x "$BIN/erle-desk" ] && [ -x "$BIN/examples/stand-in-service" ] || { echo "window-desk-test: no erle-desk or no stand-in-service in $BIN" >&2; exit 2; }
hidden_start || exit 2
rm -rf "$HID/world" "$HID/home" "$HID/app.log"; mkdir -p "$HID/world" "$HID/home"
bad=0
say() { if [ "$1" = ok ]; then echo "  ok    $2"; else echo "  WRONG $2"; bad=1; fi; }

# The service, told what to do through a pipe: `service away`, `service back`. It says where its folder is.
mkfifo "$HID/world/tell"
TMPDIR="$HID/world" "$BIN/examples/stand-in-service" < "$HID/world/tell" > "$HID/world/said" 2> "$HID/world/service.log" &
SERVICE=$!
exec 9> "$HID/world/tell"
for _ in $(seq 100); do [ -s "$HID/world/said" ] && break; sleep 0.1; done
WORLD="$(head -1 "$HID/world/said")"
[ -d "$WORLD/Notes" ] || { echo "window-desk-test: the service did not start. See $HID/world/service.log" >&2; exit 2; }
world() { local n; n=$(wc -l < "$HID/world/said"); echo "$1" >&9; for _ in $(seq 100); do [ "$(wc -l < "$HID/world/said")" -gt "$n" ] && return 0; sleep 0.1; done; return 1; }
over() { exec 9>&-; kill "$SERVICE" 2>/dev/null; hidden_stop; rm -rf "$WORLD"; }

# The desk's own home: its settings say where the service is, and what waits is kept under its data folder.
export XDG_CONFIG_HOME="$WORLD/home/config" XDG_DATA_HOME="$WORLD/home/data" PATH="$WORLD/bin:$PATH"
export ERLE_NOTE_DESK="$BIN/erle-desk"
NOTES="$WORLD/Notes"; export NOTES
note="$NOTES/Plan.md"
printf 'One.\n' > "$note"
has() { grep -q -- "$1" "$note" && echo ok || echo no; }
hasnt() { grep -q -- "$1" "$note" && echo no || echo ok; }
# reads WORDS: waits until the note has them, ten seconds at most.
reads() { for _ in $(seq 100); do grep -q -- "$1" "$note" && { echo ok; return; }; sleep 0.1; done; echo no; }
real_desk() { pgrep -P "$(cat "$HID/app.pid")" -x erle-desk | head -1; }
waiting() { find "$XDG_DATA_HOME/erle/desk" -type f ! -name taken 2>/dev/null | grep -q . && echo yes || echo no; }

echo "A note is opened from the folder, and what is typed is written back through the desk"
note_open Plan; window_there; sleep 2
keys -M ctrl -k End -m ctrl; keys -d 15 "gooseberry"
say "$(reads gooseberry)" "after a pause the folder has what was typed"
say "$(grep -q '^One\.$' "$note" && echo ok || echo no)" "and what was there"
say "$([ -n "$(real_desk)" ] && echo ok || echo no)" "the window started the real desk"

echo "The window is killed (SIGKILL) in the middle of a word"
keys -d 15 " quince"; kill -9 "$(cat "$HID/app.pid")"; sleep 2
say "$(has gooseberry)" "what was typed before the last pause is in the note"
say "$(hasnt quince)" "what was typed since is gone with the window, and no half of it is there"
say "$(pgrep -f "^$BIN/erle-desk" >/dev/null && echo no || echo ok)" "the desk it started ended with it"

echo "It is opened again, and the phone writes in the note while it is open"
note_open Plan; window_there; sleep 2
keys -M ctrl -k End -m ctrl; sleep 0.3
printf '\nFrom the phone.\n' >> "$note"
sleep 2.5
keys -d 15 "damson"
say "$(reads 'gooseberrydamson')" "what is typed where the caret was is kept"
say "$(has 'From the phone.')" "what the phone wrote is still there"
# The caret goes to the end of the page. If the page has what the phone wrote, that is after it.
keys -M ctrl -k End -m ctrl; keys -d 15 "elder"
say "$(reads elder)" "what is typed at the end of the page is kept"
say "$(python3 -c 'import sys; t = open(sys.argv[1], encoding="utf-8").read(); sys.exit(0 if 0 <= t.find("From the phone.") < t.find("elder") else 1)' "$note" && echo ok || echo no)" "and the page had what the phone wrote: the end of the page is after it"

echo "Speaking into the note (the recogniser of the test hears one sentence, whatever is said)"
recorders() { pgrep -f "^/bin/sh $WORLD/bin/pw-record" | wc -l; }
# A paragraph of its own last, and the caret in the one before it.
keys -M ctrl -k End -m ctrl; keys -k Return -k Return; keys -d 15 "Last."; sleep 1.5
keys -M ctrl -k Home -m ctrl; sleep 0.3
keys -M ctrl -M shift -k space -m shift -m ctrl; sleep 1.2
say "$([ "$(recorders)" = 1 ] && echo ok || echo no)" "Ctrl+Shift+Space opens the microphone"
keys -M ctrl -k End -m ctrl; keys -d 15 " pear"
say "$(reads pear)" "what is typed while it listens is kept"
keys -M ctrl -M shift -k space -m shift -m ctrl
say "$(reads 'the list goes out on friday')" "pressed again, what was said is in the note"
sleep 1.5
say "$([ "$(grep -c 'the list goes out on friday' "$note")" = 1 ] && echo ok || echo no)" "once"
say "$(python3 -c 'import sys; t = open(sys.argv[1], encoding="utf-8").read(); sys.exit(0 if 0 <= t.find("elder") < t.find("\n\nthe list goes out on friday\n\n") < t.find("Last. pear") else 1)' "$note" && echo ok || echo no)" "after the paragraph the caret was in when speaking began, and what was typed meanwhile is where it was typed"
say "$([ "$(recorders)" = 0 ] && echo ok || echo no)" "and the microphone is closed"
say "$(grep -c ' ' "$note" | grep -q . && head -1 "$note" | grep -q '^One\.$' && echo ok || echo no)" "the key typed no space in the note"

echo "The desk is killed (SIGKILL) while the microphone is open"
keys -M ctrl -M shift -k space -m shift -m ctrl; sleep 1.2
say "$([ "$(recorders)" = 1 ] && echo ok || echo no)" "the microphone is open"
kill -9 "$(real_desk)"
for _ in $(seq 50); do [ "$(recorders)" = 0 ] && break; sleep 0.1; done
say "$([ "$(recorders)" = 0 ] && echo ok || echo no)" "the recorder is gone with the desk"
say "$(pgrep -f "^$BIN/erle-desk --mind" >/dev/null && echo no || echo ok)" "and nobody is left minding it"
sleep 1.5
say "$([ "$(grep -c 'the list goes out on friday' "$note")" = 1 ] && echo ok || echo no)" "and nothing more was put in the note"

echo "The desk is killed (SIGKILL) while the window is open"
kill -9 "$(real_desk)"; keys -d 15 " medlar"
say "$(reads medlar)" "it is started again, and the folder gets what was typed"
say "$([ -n "$(real_desk)" ] && echo ok || echo no)" "a desk is there again"

echo "The service is away, and then the window and the desk are killed too"
world "service away"
keys -d 15 " sloe"; sleep 3
say "$(hasnt sloe)" "the folder does not have what was typed: nobody is there to write it"
say "$([ "$(waiting)" = yes ] && echo ok || echo no)" "it is kept by the desk on this device"
kill -9 "$(real_desk)" "$(cat "$HID/app.pid")"; sleep 0.5
world "service back"
sleep 1
say "$(hasnt sloe)" "with nobody running, it is still only on this device"
note_open Plan; window_there
say "$(reads sloe)" "opened again, the folder has it"
sleep 1.5
say "$([ "$(waiting)" = no ] && echo ok || echo no)" "and nothing of it is left on this device"

echo "Another note in the same window"
other="$NOTES/Other.md"
# reads_in FILE WORDS: waits until that note has them, ten seconds at most.
reads_in() { for _ in $(seq 100); do grep -q -- "$2" "$1" 2>/dev/null && { echo ok; return; }; sleep 0.1; done; echo no; }
title() { swaymsg -t get_tree | python3 -c '
import json, sys
def names(n): return [n.get("name") or ""] + [x for c in n.get("nodes", []) + n.get("floating_nodes", []) for x in names(c)]
print("\n".join(x for x in names(json.load(sys.stdin)) if x.endswith(" – Erle")))'; }
keys -M ctrl -k End -m ctrl; keys -d 15 " fig"
keys -M ctrl -k p -m ctrl; sleep 0.8
keys -d 15 "Other"; sleep 0.8
keys -k Return
say "$(for _ in $(seq 100); do [ -f "$other" ] && { echo ok; break; }; sleep 0.1; done)" "Ctrl+P, a name that no note has, and Enter: the desk makes the note"
say "$(reads fig)" "what was typed in the first note just before is in it"
sleep 1.5
say "$(title | grep -q '^Other – Erle$' && echo ok || echo no)" "the window says which note it is on"
keys -d 15 "cherry"
say "$(reads_in "$other" cherry)" "what is typed now is in the new note"
say "$(hasnt cherry)" "and not in the first"
keys -M ctrl -k p -m ctrl; sleep 0.8
keys -d 15 "Plan"; sleep 0.8
keys -k Return; sleep 2.5
keys -M ctrl -k End -m ctrl; keys -d 15 " plum"
say "$(reads plum)" "back in the first note through the list, what is typed is in it"
say "$(grep -q plum "$other" && echo no || echo ok)" "and not in the other"
say "$(grep -q '^cherry$' "$other" && echo ok || echo no)" "which reads as it was left"

echo "How the page looks is kept by the desk"
keys -M ctrl -k plus -m ctrl; sleep 1
say "$(grep -q '"text-size":2' "$XDG_CONFIG_HOME/erle/window" 2>/dev/null && echo ok || echo no)" "Ctrl and + makes the text bigger, and the desk has it among the settings"

echo "The program is told to end (SIGTERM) before any pause"
sleep 1; keys -M ctrl -k End -m ctrl; keys -d 15 "rowan"; kill -TERM "$(cat "$HID/app.pid")"
say "$(reads rowan)" "the desk got the last words on the way out"
sleep 1
say "$(kill -0 "$(cat "$HID/app.pid")" 2>/dev/null && echo no || echo ok)" "and the program is gone"

echo "Where the words are"
words='gooseberry|quince|damson|elder|medlar|sloe|rowan|phone|pear|friday|Last|fig|cherry|plum'
say "$(grep -E -q "$words" "$HID/app.log" 2>/dev/null && echo no || echo ok)" "none in what the program printed"
say "$(find "$HID/home" -type f -not -path "*/.cache/*" | grep -q . && echo no || echo ok)" "the window has no file of its own"
say "$(grep -E -r -q "$words" "$XDG_CONFIG_HOME" 2>/dev/null && echo no || echo ok)" "none in the settings"
say "$(grep -E -r -q "$words" "$XDG_DATA_HOME/erle/desk" 2>/dev/null && echo no || echo ok)" "none left among what waited for the service"
changes="$(grep -l rowan "$XDG_DATA_HOME/erle/taught/changes"/* 2>/dev/null | head -1)"
say "$([ -n "$changes" ] && [ "$(stat -c %a "$changes")" = 600 ] && echo ok || echo no)" "what was changed in the note is kept by the desk, for this person alone to read"
say "$(grep -l cherry "$XDG_DATA_HOME/erle/taught/changes"/* 2>/dev/null | xargs -r grep -l -E 'rowan|plum|fig' | grep -q . && echo no || echo ok)" "and what was changed in one note is not among the changes of the other"
# What was heard is also kept as it was heard, in the day's note under Walks: that is the service's doing, as always.
others() { command ls -A "$WORLD/Notes" | grep -v -x -e 'Plan.md' -e 'Other.md' -e 'Walks' -e '.erle'; }
say "$(others | grep -q . && echo no || echo ok)" "and the folder has the two notes, what the service keeps of what it heard, and nothing else"
others | sed 's/^/        also there: /' 

[ $bad = 0 ] && echo "window-desk-test: all as it should be" || { echo "window-desk-test: something is wrong. The note:"; cat "$note"; }
over
exit $bad
