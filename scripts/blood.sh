#!/usr/bin/env bash
# blood.sh: all that tries the Blood editor (docs/blood.md).
# The editor itself is penpal-editor at the version in apps/blood/get-editor.sh, from a clone beside Erle or from GitHub.
#   scripts/blood.sh test     Penpal's promises on the brain, Erle's promises on the seam (B1, B2, B3, B5, B6, B7, each with a
#                             twin that is broken on purpose), the window against a toy desk, the stand-in for the desk
#                             against spec/desk-lines.txt, and then the real window on a desktop nobody sees: opened,
#                             typed in, killed, opened again; first with the stand-in, then with `erle-desk` and the real
#                             service on a folder of its own (cargo builds those two)
#   scripts/blood.sh speed    B4: every key a frame within 50 ms, in a note of 20,000 letters, with a desk that is slow, hangs
#                             and is killed
#   scripts/blood.sh build    only builds ~/.cache/erle-blood-target/bin/erle-note
#   scripts/blood.sh page     builds the page for the phone, apps/blood/web/out/index.html, which Gradle puts in the app
# Nothing else is fetched. BLOOD, KIT and WGPU say where Blood 0.0.25, its kit and wgpu-native are (see apps/blood/build.sh);
# PENPAL a built Penpal, for the checker and the fonts. Without sway and wtype the real window is left out, and it says so:
# ERLE_BLOOD_WINDOW=must makes that a failure.
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)/apps/blood"
export BLOOD="${BLOOD:-$HOME/.cache/easy-to-mix-up-blood/v/blood}"
export KIT="${KIT:-$HOME/.local/share/penpal-dev/blood-0.0.25/pkg}"
export WGPU="${WGPU:-$HOME/.local/share/penpal-dev/wgpu-29.0.1.1}"

hidden() {
    if command -v sway >/dev/null && command -v wtype >/dev/null; then return 0; fi
    echo "blood.sh: no sway or no wtype here, so the real window is not tried"
    [ "${ERLE_BLOOD_WINDOW:-}" = must ] && exit 1
    return 1
}

case "${1:-}" in
    build) "$here/build.sh" ;;
    page) shift; "$here/web/build.sh" "$@" ;;
    test)
        shift
        bad=0
        "$here/build.sh" test "$@" || bad=1
        if [ $# = 0 ]; then
            echo "== the stand-in for the desk"
            lines="$(mktemp -d "${TMPDIR:-/tmp}/erle-lines.XXXXXX")"
            python3 "$here/penpal-editor/try/stand-in-lines.py" "$here/../../spec/desk-lines.txt" "$lines" || bad=1
            rm -rf "$lines"
            echo "== the lines here and in penpal-editor are the same lines"
            diff <(grep -v '^#' "$here/../../spec/desk-lines.txt" | grep .) <(grep -v '^#' "$here/penpal-editor/spec/lines.txt" | grep .) && echo "  ok" || bad=1
            echo "== every text Erle shows has a Norwegian line"
            python3 "$here/try/words.py" || bad=1
        fi
        if [ $# = 0 ]; then
            echo "== the page for the phone"
            "$here/web/build.sh" test page || bad=1
            "$here/web/build.sh" test site || bad=1
            if command -v node >/dev/null && command -v "${CHROME:-google-chrome-stable}" >/dev/null; then
                "$here/web/build.sh" > /dev/null && node "$here/web/test/chrome.mjs" || bad=1
            else
                echo "blood.sh: no node or no Chrome here, so the page is not tried in a browser"
            fi
        fi
        if [ $# = 0 ] && hidden; then
            "$here/build.sh" > /dev/null
            echo "== the real window"
            bash "$here/try/window-test.sh" || bad=1
            echo "== the real window with the real desk and the real service"
            if command -v cargo >/dev/null && (cd "$here/../.." && nice -n 10 cargo build --offline -q -p erle-desk --bin erle-desk --example stand-in-service); then
                bash "$here/try/window-desk-test.sh" || bad=1
            else
                echo "blood.sh: erle-desk could not be built here, so the window is not tried with it"
                [ "${ERLE_BLOOD_WINDOW:-}" = must ] && bad=1
            fi
        fi
        [ $bad = 0 ] && echo "blood.sh: all of it passes" || echo "blood.sh: something FAILED"
        exit $bad ;;
    speed)
        hidden || exit 0
        "$here/build.sh" > /dev/null
        bash "$here/try/speed.sh" ;;
    *) sed -n '2,15p' "$0"; exit 2 ;;
esac
