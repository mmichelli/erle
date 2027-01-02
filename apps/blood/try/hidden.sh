# hidden.sh: a desktop that nobody sees, for trying the window. It is sway without a screen, with a runtime folder and a home
# of its own, so that it is never the desktop somebody sits at. Sourced by the other scripts here:
#   . hidden.sh; hidden_start; ...; hidden_stop
# It draws with the Intel card, or with the processor where there is none. Never with an NVIDIA card: that one may be busy.
#   ERLE_BLOOD_RUN   where it keeps its own things (default ~/.cache/erle-blood-run). A short path: sockets are in it.
#   PENPAL           a built Penpal, for the checker, the fonts and the rules (default ~/code/easy-to-mix-up/app/out/penpal)

HID="${ERLE_BLOOD_RUN:-${XDG_CACHE_HOME:-$HOME/.cache}/erle-blood-run}"
OUT="${OUT:-${XDG_CACHE_HOME:-$HOME/.cache}/erle-blood-target}"
PENPAL="${PENPAL:-$HOME/code/easy-to-mix-up/app/out/penpal}"
TRY="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# The stand-in for the desk comes with the editor: see ../get-editor.sh.
STAND_IN="$TRY/../penpal-editor/try/desk-stand-in.py"

hidden_env() {
    mkdir -p "$HID/run" "$HID/home"; chmod 700 "$HID/run"
    export XDG_RUNTIME_DIR="$HID/run" HOME="$HID/home"
    unset DISPLAY WAYLAND_DISPLAY HYPRLAND_INSTANCE_SIGNATURE DBUS_SESSION_BUS_ADDRESS SWAYSOCK
    export CUDA_VISIBLE_DEVICES= __EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json
    local node=
    for d in /sys/class/drm/renderD*; do
        [ "$(cat "$d/device/vendor" 2>/dev/null)" = 0x8086 ] && { node="/dev/dri/${d##*/}"; break; }
    done
    if [ -n "$node" ] && [ -f /usr/share/vulkan/icd.d/intel_icd.json ]; then
        export WLR_RENDER_DRM_DEVICE="$node" VK_DRIVER_FILES=/usr/share/vulkan/icd.d/intel_icd.json
    elif [ -f /usr/share/vulkan/icd.d/lvp_icd.json ]; then
        export WLR_RENDERER=pixman VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
    else
        echo "hidden.sh: no Intel card and no lavapipe to draw with" >&2; return 1
    fi
}

hidden_find() {
    local w s
    w=$(cd "$XDG_RUNTIME_DIR" && command ls | grep -E '^wayland-[0-9]+$' | tail -1); [ -z "$w" ] || export WAYLAND_DISPLAY="$w"
    s=$(command ls "$XDG_RUNTIME_DIR"/sway-ipc.* 2>/dev/null | head -1); [ -z "$s" ] || export SWAYSOCK="$s"
}

# hidden_start [WIDTHxHEIGHT]
hidden_start() {
    command -v sway >/dev/null && command -v wtype >/dev/null || { echo "hidden.sh: sway and wtype are needed" >&2; return 1; }
    hidden_env || return 1
    if [ -f "$HID/sway.pid" ] && kill -0 "$(cat "$HID/sway.pid")" 2>/dev/null; then hidden_find; return 0; fi
    rm -f "$XDG_RUNTIME_DIR"/wayland-* "$XDG_RUNTIME_DIR"/sway-ipc.*
    printf 'xwayland disable\noutput HEADLESS-1 resolution %s\ndefault_border none\ninput * xkb_layout "no"\n' "${1:-1280x800}" > "$HID/sway.conf"
    WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 setsid sway -c "$HID/sway.conf" > "$HID/sway.log" 2>&1 < /dev/null &
    echo $! > "$HID/sway.pid"
    for _ in $(seq 40); do hidden_find; [ -n "${WAYLAND_DISPLAY:-}" ] && [ -n "${SWAYSOCK:-}" ] && return 0; sleep 0.1; done
    echo "hidden.sh: the desktop did not start. See $HID/sway.log" >&2; return 1
}

hidden_stop() {
    for f in app.pid sway.pid; do [ -f "$HID/$f" ] && kill "$(cat "$HID/$f")" 2>/dev/null; rm -f "$HID/$f"; done
    return 0
}

click() { swaymsg -q seat - cursor set "$1" "$2"; swaymsg -q seat - cursor press button1; swaymsg -q seat - cursor release button1; }

# note_open NAME: starts the window on a note of the folder $NOTES, with the stand-in for Erle's desk. Its id is in app.pid.
# With NOTE_DEBUG=1 it writes down every word it has with the desktop, which is what key-to-frame.py reads.
note_open() {
    export ERLE_NOTE_SHARE="$PENPAL/share/penpal" ERLE_NOTE_CHECKER="$PENPAL/bin/penpal-checker"
    export ERLE_NOTE_DESK="${ERLE_NOTE_DESK:-$STAND_IN}" ERLE_DESK_FOLDER="$NOTES" ERLE_DESK_LOG="$HID/desk.log"
    READS=$(cat "$HID/desk.log" 2>/dev/null | grep -c '"read"')
    WAYLAND_DEBUG="${NOTE_DEBUG:-}" nice -n 10 "$OUT/bin/erle-note" "$1" >> "$HID/app.log" 2>&1 < /dev/null &
    echo $! > "$HID/app.pid"
    disown
}

# keys ARGS: wtype, with a key first that means nothing. Every run of wtype is a new keyboard to the desktop, and sway
# can hand a program the first key of a new keyboard as "already down" (in wl_keyboard.enter) without ever saying that
# it was pressed. No program types such a key, and a real keyboard never does this. So the first key is one to lose.
keys() { wtype -k Shift_L -s 60 "$@"; }

# window_there: waits until the window is on the desktop and has the keys. Before that a key goes nowhere at all.
# It waits for nothing else: it is right to type before the note is on the page.
window_there() {
    for _ in $(seq 300); do
        swaymsg -t get_tree | python3 -c '
import json, sys
def any_in(n): return (n.get("name") or "").endswith(" – Erle") and n.get("focused") or any(any_in(c) for c in n.get("nodes", []) + n.get("floating_nodes", []))
sys.exit(0 if any_in(json.load(sys.stdin)) else 1)' && return 0
        sleep 0.05
    done
    echo "hidden.sh: the window did not come" >&2; return 1
}

# note_shown: waits until the window has asked the desk for the note and the answer has had time to get on the page, and
# goes to the end of the text. For measuring, where the keys have to be typed in the note and not before it.
note_shown() {
    window_there
    for _ in $(seq 300); do
        [ "$(cat "$HID/desk.log" 2>/dev/null | grep -c '"read"')" -gt "$READS" ] && break
        sleep 0.1
    done
    sleep "$(awk -v s="${ERLE_DESK_SLOW:-0}" 'BEGIN { print s + 2 }')"
    keys -M ctrl -k End -m ctrl; sleep 0.3
}

# The stand-in that the window started.
desk_pid() { pgrep -P "$(cat "$HID/app.pid")" -f desk-stand-in | head -1; }
