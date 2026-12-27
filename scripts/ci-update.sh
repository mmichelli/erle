#!/usr/bin/env bash
# Erle on Windows puts in its own next version, with two installers made here and releases that come
# from this machine. Needs target/Erle-windows, and that no Erle is installed or open.
#   scripts/ci-update.sh            in MSYS2 (UCRT64)
set -euo pipefail
cd "$(dirname "$0")/.."
export MSYS2_ARG_CONV_EXCL='*'
local="$(cygpath -u "$LOCALAPPDATA")"; settings="$(cygpath -u "$APPDATA")/erle/env"
home="$local/Programs/Erle"; update="$local/erle/update"
entry='HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Erle'
once='HKCU\Software\Microsoft\Windows\CurrentVersion\RunOnce'
here="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"; next=9.9.9; bad=9.9.10
T=target/updating; rm -rf "$T"; mkdir -p "$T/next" "$T/bad" "$T/vault"
end() {
    status=$?
    if [ $status != 0 ]; then
        echo "WHERE IT STOPPED"; ls -la "$update" "$local/Programs" "$home" || true
        cat "$update/state.json" "$update/went" "$T/app.log" "$T/offer.log" || true; tasklist | grep -i erle || true
    fi
    kill $(jobs -p) 2> /dev/null || true
}
trap end EXIT

# Built for tests it can be told where releases are and which key to trust. A real one cannot.
# The app is named too, so that what both are built on is the same as before and is not built again.
service() { cargo build --release -p erle-app -p erle-service --config 'profile.release.package.erle-service.debug-assertions=true'; }
setup() { makensis -V2 "-DVERSION=$1" "-DFROM=target\\updating\\$2\\*" "-DOUT=$3" packaging/windows/erle.nsi; }
cp -r target/Erle-windows "$T/a"; cp -r target/Erle-windows "$T/b"; cp -r target/Erle-windows "$T/c"
service; cp target/release/erle.exe "$T/a/bin/erle-service.exe"; touch "$T/a/share/only the old one has this"
cp crates/service/Cargo.toml "$T/Cargo.toml"
sed -i "s/^version.workspace = true/version = \"$next\"/" crates/service/Cargo.toml
service; cp target/release/erle.exe "$T/b/bin/erle-service.exe"; touch "$T/b/share/only the new one has this"
cp "$T/Cargo.toml" crates/service/Cargo.toml
# One that is signed and does not work.
cp /c/Windows/System32/whoami.exe "$T/c/bin/erle-service.exe"
setup "$here" a "$T/old-setup.exe"; setup "$next" b "$T/next/Erle-setup.exe"; setup "$bad" c "$T/bad/Erle-setup.exe"
rm -r "$T/a" "$T/b" "$T/c"

wait_for() { local what="$1" limit="$2"; shift 2; for _ in $(seq "$limit"); do if "$@" > /dev/null 2>&1; then echo "$what"; return 0; fi; sleep 1; done; echo "never: $what"; return 1; }
not() { if "$@"; then return 1; fi; }
# Not `grep -q` after a pipe: it hangs up early, and that would count as a failure.
installed() { reg query "$entry" /v DisplayVersion | tr -d '\r' | grep " $1\$" > /dev/null; }
runs() { tasklist | grep -i "$1" > /dev/null; }
open() { PATH="/c/Windows/System32:/c/Windows" "$home/bin/Erle.exe" --folder "$(cygpath -m "$PWD/$T/vault")" > "$T/app.log" 2>&1 & }
# As a person closes it: it is asked to, and writes down what was typed.
close() { taskkill /IM Erle.exe; }
ask() { curl -sS --max-time 20 -X POST -H "X-Erle-Key: $key" --data-binary "$2" "http://127.0.0.1:8439$1"; }
answers() { ask /check "I definately want to come" | grep definitely > /dev/null; }
offer() { python scripts/ci-offer.py "$T/$1" "$2" 8470 "$T/key.pem" > "$T/offer.log" 2>&1 & offers=$!; wait_for "$2 is offered" 30 curl -sSf http://127.0.0.1:8470/latest.json; }
whole() { [ "$(stat -c %s "$update/$1-Erle-setup.exe")" = "$(stat -c %s "$T/$2/Erle-setup.exe")" ]; }
held() { find "$local/erle/held" -name '00000001-*' | grep . > /dev/null; }
tidy() { [ ! -e "$home.old" ] && [ ! -e "$home.new" ] && not reg query "$once" /v Erle; }

taskkill /F /IM Erle.exe || true; taskkill /F /IM erle-service.exe || true
rm -rf "$local/erle/held" "$update" "$settings"; mkdir -p "$(dirname "$settings")"
printf 'Written before the update.\n' > "$T/vault/Plan.md"
offer next "$next"
key=a-key-for-the-update-test
printf '%s\n' "ERLE_KEY=$key" "ERLE_FOLDER=$(cygpath -m "$PWD/$T/vault")" ERLE_UPDATES_FROM=http://127.0.0.1:8470/ "ERLE_UPDATES_KEY=$(cat "$T/key.pem.pub")" > "$settings"
"$T/old-setup.exe" /S; installed "$here"

echo "== It is fetched while Erle is open, and nothing is touched"
open; wait_for "the service answers" 60 answers
python -c 'import sys, wave; w = wave.open(sys.argv[1], "wb"); w.setparams((1, 2, 16000, 0, "NONE", "")); w.writeframes(b"\7\7" * 16000)' "$T/said.wav"
curl -sS --max-time 60 -X POST -H "X-Erle-Key: $key" --data-binary "@$T/said.wav" "http://127.0.0.1:8439/doc/say?name=Plan&later=1&once=said-before-it"; echo
held; echo "a recording waits, for nothing here can hear it"
wait_for "the next one is here" 120 whole "$next" next; sleep 5
installed "$here"; test -f "$home/share/only the old one has this"; answers; tidy

echo "== Erle is opened again while the next one is unpacked: that goes on, and the next one waits"
close; wait_for "it is unpacked beside the old" 60 test -d "$home.new/bin"
open; wait_for "the installer has left it" 180 grep -q open "$update/went"
wait_for "the service answers" 60 answers
installed "$here"; runs "^Erle.exe"; test -f "$home/share/only the old one has this"; tidy

echo "== It is closed, and the next one is put in"
sleep 5; close; wait_for "it is the next one" 180 installed "$next"
wait_for "nothing is left beside it" 30 tidy
test -f "$home/share/only the new one has this"; test ! -e "$home/share/only the old one has this"
wait_for "nothing opened by itself" 20 not runs erle
held; grep -q "Written before the update" "$T/vault/Plan.md"
open; wait_for "the new service answers" 60 answers
ask /update '{}' | grep '"stuck":false'
wait_for "what brought it is thrown away" 60 test ! -e "$update/$next-Erle-setup.exe"
held; echo "and the recording still waits"

echo "== One that does not work is not put in, and not tried again"
kill "$offers"; close; wait_for "it is closed" 30 not runs erle-service
rm "$update/state.json"; offer bad "$bad"
open; wait_for "the bad one is here" 120 whole "$bad" bad; sleep 5
close; wait_for "it was refused" 180 grep -q broken "$update/went"
installed "$next"; tidy
open; wait_for "the service answers" 60 answers
wait_for "that is remembered" 30 grep -q "\"$bad\":3" "$update/state.json"
wait_for "and it is thrown away" 30 test ! -e "$update/$bad-Erle-setup.exe"
close; sleep 5; not runs setup; installed "$next"

echo "== Stopped while it unpacks, and between the two names"
"$T/next/Erle-setup.exe" /S & wait_for "it unpacks" 60 test -d "$home.new/bin"
taskkill /F /IM Erle-setup.exe; sleep 1
"$home/bin/erle-service.exe" try "$next"; echo "the old one works"
mv "$home" "$home.old"
"$T/next/Erle-setup.exe" /S /UPDATE; tidy; "$home/bin/erle-service.exe" try "$next"; echo "it is whole again"

"$home/Remove Erle.exe" /S; wait_for "it is removed" 60 test ! -e "$home"
test ! -e "$update"; held; test -f "$T/vault/Plan.md"
