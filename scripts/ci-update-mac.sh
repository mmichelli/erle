#!/usr/bin/env bash
# Erle on a Mac puts in its own next version, from releases that come from this machine, and what the
# person allowed the old one counts for the new. Needs target/Erle.app, and changes this Mac's
# permissions, so it is only for a machine that is thrown away.
#   scripts/ci-update-mac.sh
set -euo pipefail
cd "$(dirname "$0")/.."
app=/Applications/Erle.app; settings="$HOME/Library/Application Support/Erle/env"
here="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"; next=9.9.9; bad=9.9.10
T="$PWD/target/updating"; rm -rf "$T"; mkdir -p "$T/next" "$T/bad" "$T/vault"
kept="${XDG_DATA_HOME:-$HOME/.local/share}/erle"
end() {
    status=$?
    if [ $status != 0 ]; then
        echo "WHERE IT STOPPED"; ls -la /Applications | grep -i erle || true; ls -la "$kept/update" || true
        cat "$kept/update/state.json" "$T/offer.log" || true; pgrep -fl -i erle || true
    fi
    kill $(jobs -p) 2> /dev/null || true
}
trap end EXIT

# Built for tests it can be told where releases are and which key to trust. A real one cannot.
service() { cargo build --release -p erle-service -p erle-mcp --config 'profile.release.package.erle-service.debug-assertions=true'; }
# A certificate made here, which this Mac does not trust, as no Mac trusts the one of a release.
/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 30 -keyout "$T/c.key" -out "$T/c.pem" -config packaging/mac/certificate.cnf 2> /dev/null
/usr/bin/openssl pkcs12 -export -inkey "$T/c.key" -in "$T/c.pem" -out "$T/c.p12" -passout pass:try
security create-keychain -p try try.keychain; security unlock-keychain -p try try.keychain
# It locks itself after five minutes, and then signing waits for somebody to type the password.
security set-keychain-settings try.keychain
security import "$T/c.p12" -k try.keychain -P try -T /usr/bin/codesign > /dev/null
security set-key-partition-list -S apple-tool:,apple: -s -k try try.keychain > /dev/null
security list-keychains -d user -s try.keychain login.keychain
identity="$(security find-identity -p codesigning try.keychain | grep -m1 -oE '[0-9A-F]{40}')"
make() { # make <folder> <version> <service>
    ditto target/Erle.app "$T/$1/Erle.app"; cp "$3" "$T/$1/Erle.app/Contents/MacOS/erle-service"
    /usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $2" "$T/$1/Erle.app/Contents/Info.plist"
    codesign --force --deep -s "$identity" "$T/$1/Erle.app"
}
cp target/release/erle "$T/released"
service; mkdir "$T/old"; make old "$here" target/release/erle
cp crates/service/Cargo.toml "$T/Cargo.toml"
sed -i '' "s/^version.workspace = true/version = \"$next\"/" crates/service/Cargo.toml
service; make next "$next" target/release/erle
cp "$T/Cargo.toml" crates/service/Cargo.toml; cp "$T/released" target/release/erle
make bad "$bad" /usr/bin/false
security delete-keychain try.keychain
for one in next bad; do ditto -c -k --keepParent "$T/$one/Erle.app" "$T/$one/Erle-mac.zip"; rm -r "$T/$one/Erle.app"; done

wait_for() { local what="$1" limit="$2"; shift 2; for _ in $(seq "$limit"); do if "$@" > /dev/null 2>&1; then echo "$what"; return 0; fi; sleep 1; done; echo "never: $what"; return 1; }
not() { if "$@"; then return 1; fi; }
is() { [ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist")" = "$1" ] && codesign --verify --deep --strict "$app"; }
runs() { pgrep -f "$app/Contents/MacOS/$1" > /dev/null; }
begin() { open "$app"; wait_for "the service answers" 60 answers; }
quit() { osascript -e 'quit app "Erle"'; wait_for "Erle is closed" 30 not runs "Erle$"; wait_for "and its service" 30 not runs erle-service; }
key=a-key-for-the-update-test
ask() { curl -sS --max-time 20 -X POST -H "X-Erle-Key: $key" --data-binary "$2" "http://127.0.0.1:8439$1"; }
answers() { ask /check "I definately want to come" | grep definitely > /dev/null; }
offer() { python3 scripts/ci-offer.py "$T/$1" "$2" 8470 "$T/key.pem" > "$T/offer.log" 2>&1 & offers=$!; wait_for "$2 is offered" 30 curl -sSf http://127.0.0.1:8470/latest.json; }
held() { find "$kept/held" -name '00000001-*' | grep . > /dev/null; }
beside() { [ -d /Applications/.Erle-update/Erle.app ]; }
tidy() { [ ! -e /Applications/.Erle-update ]; }
remembers() { grep -q "$1" "$kept/update/state.json"; }

pkill -x Erle || true; pkill -x erle-service || true; sleep 2
rm -rf "$app" "$kept/held" "$kept/update"; mkdir -p "$(dirname "$settings")"
printf 'Written before the update.\n' > "$T/vault/Plan.md"; defaults write no.michelli.Erle folder "$T/vault"
offer next "$next"
printf '%s\n' "ERLE_KEY=$key" ERLE_UPDATES_FROM=http://127.0.0.1:8470/ "ERLE_UPDATES_KEY=$(cat "$T/key.pem.pub")" > "$settings"
ditto "$T/old/Erle.app" "$app"; is "$here"

echo "== It is made ready while Erle is open, and nothing is touched"
begin
python3 -c 'import sys, wave; w = wave.open(sys.argv[1], "wb"); w.setparams((1, 2, 16000, 0, "NONE", "")); w.writeframes(b"\7\7" * 16000)' "$T/said.wav"
curl -sS --max-time 60 -X POST -H "X-Erle-Key: $key" --data-binary "@$T/said.wav" "http://127.0.0.1:8439/doc/say?name=Plan&later=1&once=said-before-it"; echo
held; echo "a recording waits, for nothing here can hear it"
wait_for "the next one is beside it" 120 beside; sleep 10
is "$here"; answers
codesign -d -r- "$app" 2> /dev/null | sed -n 's/^.*designated => //p' > "$T/allowed"; cat "$T/allowed"

echo "== It is closed, and they change places"
quit; is "$next"; tidy; held; sleep 5; not runs Erle; grep -q "Written before the update" "$T/vault/Plan.md"
codesign --verify -R="=$(cat "$T/allowed")" "$app"; echo "what was allowed to the old one is allowed to it"
begin; ask /update '{}' | grep '"stuck":false'
wait_for "what brought it is thrown away" 60 test ! -e "$kept/update/$next-Erle-mac.zip"
held; echo "and the recording still waits"

echo "== One that does not work is not put in, and not tried again"
quit; kill "$offers"; rm "$kept/update/state.json"; offer bad "$bad"
begin; wait_for "it was refused" 120 remembers "\"$bad\":3"
wait_for "and thrown away" 30 tidy; quit; is "$next"

rm -rf "$app"
