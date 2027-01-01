#!/usr/bin/env bash
# window-desk-test.sh: the real window with the real desk (`erle-desk`) and the real service, on a desktop nobody sees.
# The service runs on a folder of its own with a stand-in for the recogniser (crates/desk/examples/stand-in-service.rs),
# and the desk has a home of its own: nothing of whoever sits here is touched. Typed, killed (the window, the desk, the
# service), opened again, and each time the folder is looked at. Rows 1, 2 and 4 of spec/parity.md.
#   DESK_BIN   where cargo put `erle-desk` and `examples/stand-in-service` (default: the debug folder of CARGO_TARGET_DIR)
set -u
. "$(dirname "$0")/hidden.sh"
BIN="${DESK_BIN:-${CARGO_TARGET_DIR:-$TRY/../../../target}/debug}"
[ -x "$BIN/erle-desk" ] && [ -x "$BIN/examples/stand-in-service" ] || { echo "window-desk-test: no erle-desk or no stand-in-service in $BIN" >&2; exit 2; }
hidden_start || exit 2
rm -rf "$HID/world" "$HID/state" "$HID/app.log"; mkdir -p "$HID/world"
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

echo "The program is told to end (SIGTERM) before any pause"
sleep 1; keys -M ctrl -k End -m ctrl; keys -d 15 "rowan"; kill -TERM "$(cat "$HID/app.pid")"
say "$(reads rowan)" "the desk got the last words on the way out"
sleep 1
say "$(kill -0 "$(cat "$HID/app.pid")" 2>/dev/null && echo no || echo ok)" "and the program is gone"

echo "Where the words are"
words='gooseberry|quince|damson|elder|medlar|sloe|rowan|phone'
say "$(grep -E -q "$words" "$HID/app.log" 2>/dev/null && echo no || echo ok)" "none in what the program printed"
say "$(grep -E -r -q "$words" "$HID/state" "$XDG_CONFIG_HOME" 2>/dev/null && echo no || echo ok)" "none in what the editor keeps for itself, and none in the settings"
say "$(grep -E -r -q "$words" "$XDG_DATA_HOME" 2>/dev/null && echo no || echo ok)" "none left with the desk"
say "$(command ls "$WORLD/Notes" | grep -v '^Plan.md$' | grep -q . && echo no || echo ok)" "and the folder has the note and nothing else"

[ $bad = 0 ] && echo "window-desk-test: all as it should be" || { echo "window-desk-test: something is wrong. The note:"; cat "$note"; }
over
exit $bad
