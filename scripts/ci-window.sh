#!/usr/bin/env bash
# The Linux app in its own window, asked for things with the keyboard as a person would, with
# stand-ins for the model and the microphone. Needs xvfb, xdotool and a session bus:
#   dbus-run-session -- xvfb-run -a -s "-screen 0 1120x760x24" scripts/ci-window.sh target/debug
set -euo pipefail
bin="$(realpath "$1")"; cd "$(dirname "$0")/.."
T="$(mktemp -d)"; note="$T/vault/Board paper.md"
mkdir -p "$T/vault" "$T/config/erle" "$T/bin" "$T/run"
end() {
    status=$?
    kill $(jobs -p) 2>/dev/null || true
    [ $status = 0 ] || tail -n 20 "$T/app.log" "$T/service.log" "$note"
    rm -rf "$T"
}
trap end EXIT
install -m 755 scripts/ci-recorder.py "$T/bin/pw-record"; export PATH="$T/bin:$PATH" RECORDER="$T/recorder"; echo works > "$RECORDER"
top=$'## Board paper\n\nThe lira dropped twenty percent in a week.\n\n'
first="$top"$'I do not want to touch prices before April.\n\nIstanbul goes live on the ninth.'
last="$top"$'Istanbul goes live on the ninth.\n\nNo new prices before April.'
echo "$first" > "$note"
printf '%s\n' ERLE_KEY=key-for-the-window-test ERLE_PORT=8463 "ERLE_FOLDER=$T/vault" ERLE_EDITOR_URL=127.0.0.1:8464 \
    ERLE_EDITOR_MODEL=stand-in ERLE_EDITOR_KEY=key-for-the-test ERLE_ASR=http://127.0.0.1:8464/v1/audio/transcriptions > "$T/config/erle/env"
echo "Shorter, and last." > "$T/said"; SAID="$T/said" python3 scripts/ci-editor.py 8464 key-for-the-test "$T/asked" \
    "change:I do not want to touch prices before April.=No new prices before April." "move:I do not want to touch prices=END" &
env $(cat "$T/config/erle/env") "$bin/erle" > "$T/service.log" 2>&1 &
sleep 2
XDG_CONFIG_HOME="$T/config" XDG_RUNTIME_DIR="$T/run" GSK_RENDERER=cairo "$bin/erle-app" --folder "$T/vault" > "$T/app.log" 2>&1 &
app=$!

key() { for one in "$@"; do xdotool key "$one"; sleep 0.4; done; }
# Until it is so, for as long as a slow machine may need.
wait_for() { for _ in $(seq 60); do if "$@"; then return 0; fi; sleep 0.25; done; echo "never: $*"; return 1; }
reads() { [ "$(cat "$note")" = "$1" ]; }
asked() { [ -f "$T/asked" ] && [ "$(wc -l < "$T/asked")" -eq "$1" ]; }
# The third paragraph is selected, and the line to say what is wanted is opened.
ask() { xdotool mousemove 500 300 click 1; sleep 0.4; key ctrl+Home Down Down Home shift+End ctrl+i; }
timeout 30 xdotool search --sync --onlyvisible --name Erle > /dev/null; sleep 3

ask; xdotool type --delay 40 "shorter, and last"; key Return
wait_for asked 1; tail -1 "$T/asked" | grep -q "Mark 1: .*prices before April.*shorter, and last"; sleep 1
key ctrl+period; sleep 1; key ctrl+period
wait_for reads "$last"; echo "asked in writing: changed and moved"
key ctrl+z; sleep 1; key ctrl+z
wait_for reads "$first"; echo "and taken back"

for stop in ctrl+shift+space Return itself; do
    before=$(wc -l < "$T/asked")
    [ $stop = itself ] && echo ends > "$RECORDER"
    ask; key ctrl+shift+space; sleep 1; [ $stop = itself ] || key "$stop"
    wait_for asked $((before + 1)); tail -1 "$T/asked" | grep -q "Shorter, and last."; sleep 1
    key ctrl+shift+period; sleep 1; key ctrl+shift+period; sleep 1
    # Nothing is left to take.
    key ctrl+period; sleep 1; reads "$first"; echo "asked by voice, stopped with $stop, and turned down"
done
# Half a screen: the bar fits, the same note is open and the caret is where it was.
echo "Another note." > "$T/vault/Zebra.md"; sleep 4
window=$(xdotool search --onlyvisible --name '^Erle$' | tail -1)
xdotool mousemove 500 300 click 1; key ctrl+End
xdotool windowsize "$window" 700 760; sleep 2; xdotool type " Half."; wait_for reads "$first Half."
xdotool windowsize "$window" 1120 760; sleep 2; xdotool type " Whole."; wait_for reads "$first Half. Whole."
echo "the caret stays when the window changes"
# Said one after the other from the middle of a note, it stands in the order it was said.
echo works > "$RECORDER"; xdotool mousemove 500 300 click 1; key ctrl+Home Down End
stands="$top"
for said in "One was said." "Then two." "And three."; do
    echo "$said" > "$T/said"; stands="$stands$said"$'\n\n'
    key ctrl+shift+space; sleep 1; key ctrl+shift+space
    wait_for reads "$stands${first#"$top"} Half. Whole."; sleep 1
done
echo "what is said goes after what was said before it"
for _ in 1 2 3; do key ctrl+z; sleep 1; done
wait_for reads "$first Half. Whole."; key ctrl+End
# A word spelt right that is the wrong one. Only the service's model knows; it is fetched the first time.
for _ in $(seq 240); do if grep -q "typing-1 ready" "$T/service.log"; then break; fi; sleep 0.5; done
xdotool type " I got a letter form my bank."; wait_for grep -q "checked .* 15 words, 1 found" "$T/service.log"; sleep 1; key ctrl+period
wait_for reads "$first Half. Whole. I got a letter from my bank."; echo "the word that was meant"
echo fails > "$RECORDER"; key ctrl+shift+space; sleep 3
kill -0 $app
# Speaking into another program, with no microphone and no notices: a small window says so, and goes.
[ "$(command -v notify-send)" ] && printf '#!/bin/sh\nexit 1\n' > "$T/bin/notify-send" && chmod +x "$T/bin/notify-send"
before=$(xdotool search --onlyvisible --name '^Erle$' | wc -l)
XDG_CONFIG_HOME="$T/config" XDG_RUNTIME_DIR="$T/run" GSK_RENDERER=cairo timeout 20 "$bin/erle-app" say 2> "$T/say.log" &
say=$!
more() { [ "$(xdotool search --onlyvisible --name '^Erle$' | wc -l)" -gt "$before" ]; }
wait_for more; [ -z "${SHOT:-}" ] || { sleep 1; import -window root "$SHOT"; }
if wait $say; then echo "it said it had worked"; exit 1; else [ $? = 1 ]; fi
grep -q "Couldn't open the microphone" "$T/say.log"; echo "and without a microphone it says so"
if grep -i "panicked\|critical" "$T/app.log"; then exit 1; fi
