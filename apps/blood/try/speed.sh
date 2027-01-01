#!/usr/bin/env bash
# speed.sh: B4, a letter never waits. The real window on a desktop nobody sees, a note of 20,000 letters, and a desk that takes
# 2 seconds for every answer, then hangs, then is killed. Every key has to be a frame within 50 ms (ERLE_KEY_MS), or this fails.
set -u
. "$(dirname "$0")/hidden.sh"
hidden_start || exit 2
most="${ERLE_KEY_MS:-50}"
NOTES="$HID/notes-long"; rm -rf "$NOTES" "$HID/state" "$HID/app.log" "$HID/desk.log"; mkdir -p "$NOTES"
export NOTES ERLE_DESK_SLOW=2 NOTE_DEBUG=1
python3 - "$NOTES/Long.md" <<'PY'
import sys
words = "the boat was pulled up on the shingle before the weather turned and nobody thought more of it until morning".split()
out, n, i = [], 0, 0
while n < 20000:
    line = " ".join(words[(i + k) % len(words)] for k in range(14)) + "."
    out.append(line); n += sum(c.isalpha() for c in line); i += 3
text = ""
for k, line in enumerate(out): text += line + ("\n\n" if k % 4 == 3 else " ")
open(sys.argv[1], "w").write(text.rstrip() + "\n")
print(f"a note of {sum(c.isalpha() for c in text)} letters")
PY
note_open Long
note_shown
# A key every 40 ms: faster than anybody writes, and slow enough that each one is a frame of its own.
burst() { wtype -d 40 " $1 $1 $1 $1"; }
echo "typing while the desk is slow (2 s an answer)"
burst alder; sleep 0.9
burst birch; sleep 0.9
echo "typing while the desk hangs"
kill -STOP "$(desk_pid)"; burst cedar; sleep 0.9; burst dogwood; sleep 0.5
echo "typing while the desk is killed and started again"
kill -9 "$(desk_pid)"; burst elder; sleep 0.9; burst fir
sleep 7
bad=0
for word in alder birch cedar dogwood elder fir; do
    [ "$(grep -o "$word" "$NOTES/Long.md" | wc -l)" = 4 ] || { echo "  WRONG the note has not got all of '$word'"; bad=1; }
done
[ $bad = 0 ] && echo "  ok    all that was typed is in the note afterwards"
kill -TERM "$(cat "$HID/app.pid")" 2>/dev/null; sleep 1
hidden_stop
said="$(python3 "$TRY/key-to-frame.py" "$HID/app.log")"
echo "$said"
worst="$(echo "$said" | sed -n 's/.*worst \([0-9.]*\).*/\1/p')"
[ -n "$worst" ] || { echo "speed: no keys were seen"; exit 1; }
if awk -v w="$worst" -v m="$most" 'BEGIN { exit !(w <= m) }'; then echo "speed: the slowest key took $worst ms, and $most are allowed"; else echo "speed: TOO SLOW, a key took $worst ms, and $most are allowed"; bad=1; fi
exit $bad
