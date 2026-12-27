#!/usr/bin/env bash
# The website's pictures of the Linux app, taken from the real window, light and dark, at double
# size. Needs xvfb, xdotool, imagemagick, a session bus and the fonts in design/fonts installed:
#   dbus-run-session -- xvfb-run -a -s "-screen 0 2240x1520x24" scripts/site-shots.sh target/release
set -euo pipefail
bin="$(realpath "$1")"; cd "$(dirname "$0")/.."
T="$(mktemp -d)"; trap 'kill $(jobs -p) 2>/dev/null || true; rm -rf "$T"' EXIT
mkdir -p "$T/config/erle"
printf '%s\n' ERLE_KEY=key-for-the-pictures ERLE_PORT=8465 "ERLE_FOLDER=$T/vault" ERLE_EDITOR_URL=127.0.0.1:8466 \
    ERLE_EDITOR_MODEL=stand-in ERLE_EDITOR_KEY=key-for-the-test > "$T/config/erle/env"
python3 scripts/ci-editor.py 8466 key-for-the-test "$T/asked" \
    "change:If we have to move, I'd rather nudge the small plans than go near the big ones.=If we have to move, nudge the small plans." &
key() { for one in "$@"; do xdotool key "$one"; sleep 0.4; done; }
shot() { import -window "$window" "$T/now.png"; convert "$T/now.png" -shave 10x10 -strip "design/linux-app$1.png"; }
for how in light dark; do
    d=$([ $how = dark ] && echo -dark || true)
    rm -rf "$T/vault"; mkdir "$T/vault"
    cat > "$T/vault/Board paper.md" <<'N'
## Pricing

The lira dropped twenty per cent in March and we ate all of it. I don't want to touch prices before April, becuase half our customers are on yearly deals.

If we have to move, I'd rather nudge the small plans than go near the big ones.

- small plan: up a bit
- big plan: leave it alone

## Go-live

Istanbul goes live on the ninth. Nobody on the board knows yet.

## Hiring

We need two more people in support before the summer, or we'll drown.
N
    printf '%s\n\n' "What do we charge the ones who came in January?" "If we have to move, I'd rather nudge the small plans than go near the big ones." > "$T/vault/Pricing.md"
    echo "The hiring bit is way too long." > "$T/vault/Walk notes.md"
    touch -d '1 hour ago' "$T/vault/Pricing.md" "$T/vault/Walk notes.md"
    env $(cat "$T/config/erle/env") "$bin/erle" > /dev/null 2>&1 & service=$!
    sleep 2
    XDG_CONFIG_HOME="$T/config" XDG_RUNTIME_DIR="$T" GDK_SCALE=2 GSK_RENDERER=cairo ADW_DEBUG_COLOR_SCHEME=prefer-$how \
        "$bin/erle-app" --folder "$T/vault" > /dev/null 2>&1 & app=$!
    timeout 30 xdotool search --sync --onlyvisible --name Erle > /dev/null; sleep 6
    window=$(xdotool search --onlyvisible --name Erle | tail -1)
    xdotool mousemove 1000 1100 click 1 mousemove 2200 1300; sleep 2; key ctrl+Home Down; sleep 1
    shot "$d"
    key ctrl+shift+o; sleep 1; shot "-order$d"; key ctrl+shift+o
    key ctrl+shift+p; sleep 1; shot "-actions$d"; key Escape
    # Small enough to be read at half its size.
    xdotool windowsize "$window" 1420 1000; sleep 2
    key ctrl+Page_Down; sleep 1; key ctrl+End shift+Up shift+Home ctrl+i; xdotool type --delay 30 "Shorter"; sleep 1; shot "-ask$d"
    key Return; sleep 3; shot "-answer$d"
    kill $app $service; wait $app $service 2>/dev/null || true
done
