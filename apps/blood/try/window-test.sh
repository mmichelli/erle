#!/usr/bin/env bash
# window-test.sh: the real window on a desktop nobody sees, with the stand-in for Erle's desk. A note is opened and typed in
# at once, the window is killed, the desk is killed, the program is told to end, and each time the folder is looked at.
# B1 (written is kept), B2 (nobody is overwritten) and B6 (no words where they do not belong), for real.
set -u
. "$(dirname "$0")/hidden.sh"
hidden_start || exit 2
NOTES="$HID/notes"; rm -rf "$NOTES" "$HID/home" "$HID/app.log" "$HID/desk.log"; mkdir -p "$NOTES" "$HID/home"
export NOTES
note="$NOTES/Plan.md"
printf 'One.' > "$note"
bad=0
say() { if [ "$1" = ok ]; then echo "  ok    $2"; else echo "  WRONG $2"; bad=1; fi; }
has() { grep -q -- "$1" "$note" && echo ok || echo no; }
hasnt() { grep -q -- "$1" "$note" && echo no || echo ok; }

echo "A note is opened and typed in at once, before the desk has answered (it takes 1.5 s here)"
ERLE_DESK_SLOW=1.5 note_open Plan; window_there
keys -M ctrl -k End -m ctrl; keys -d 15 " gooseberry"; sleep 0.4
say "$([ "$(cat "$note")" = 'One.' ] && ! grep -q '"write"' "$HID/desk.log" && echo ok || echo no)" "nothing is handed before the note has come"
sleep 4.6
say "$(has 'One. gooseberry')" "when it has come the keys are put in where they were typed, in their order, and after a pause the folder has them"

echo "The window is killed (SIGKILL) in the middle of a word"
# The stand-in is slow here, and sees that nobody listens only when it has slept.
keys -d 15 " quince"; kill -9 "$(cat "$HID/app.pid")"; sleep 2.5
say "$(has gooseberry)" "what was typed before the last pause is in the note"
say "$(hasnt quince)" "what was typed since is gone with the window, and no half of it is there"
say "$(pgrep -f "$STAND_IN" >/dev/null && echo no || echo ok)" "the desk it started ended with it"

echo "It is opened again and typed in at once, while the phone writes too"
note_open Plan; window_there
keys -M ctrl -k End -m ctrl; sleep 1.2
printf '\n\nFrom the phone.\n' >> "$note"
keys -d 15 " damson"; sleep 1.8
say "$(has 'One. gooseberry damson')" "what is typed now is kept"
say "$(has 'From the phone.')" "what the phone wrote is still there"
say "$(has gooseberry)" "and what was there before"

echo "The desk is killed (SIGKILL) while the window is open"
kill -9 "$(desk_pid)"; keys -d 15 " medlar"; sleep 3
say "$(has medlar)" "it is started again, and gets what was typed"
say "$([ -n "$(desk_pid)" ] && echo ok || echo no)" "a desk is there again"

echo "The program is told to end (SIGTERM) before any pause"
keys -d 15 " sloe"; kill -TERM "$(cat "$HID/app.pid")"; sleep 1.5
say "$(has sloe)" "the desk got the last words on the way out"
say "$(kill -0 "$(cat "$HID/app.pid")" 2>/dev/null && echo no || echo ok)" "and the program is gone"

echo "Where the words are"
words='gooseberry|quince|damson|medlar|sloe|phone'
say "$(grep -E -q "$words" "$HID/app.log" 2>/dev/null && echo no || echo ok)" "none in what the program printed"
say "$(grep -E -v '"(write|read|changed)": ' "$HID/desk.log" | grep -E -q "$words" && echo no || echo ok)" "none in a line to the desk that is not about the note or what was changed in it"
say "$(grep -q '"changed": "Plan"' "$HID/desk.log" && echo ok || echo no)" "what was changed in the note is handed to the desk"
say "$(grep -q '"words": {}' "$HID/desk.log" && grep -q '"left": {}' "$HID/desk.log" && grep -q '"kept": "text-size"' "$HID/desk.log" && grep -q '"kept": "text-language:Plan"' "$HID/desk.log" && echo ok || echo no)" "the desk is asked for the writer's own words, what was left alone, how the page looks and which language the note is in"
say "$(find "$HID/home" -type f -not -path "*/.cache/*" | grep -q . && echo no || echo ok)" "the window has no file of its own"
say "$(command ls "$NOTES" | grep -v '^Plan.md$' | grep -q . && echo no || echo ok)" "and the folder has the note and nothing else"

hidden_stop
[ $bad = 0 ] && echo "window-test: all as it should be" || { echo "window-test: something is wrong. The note:"; cat "$note"; }
exit $bad
