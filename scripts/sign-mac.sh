#!/usr/bin/env bash
# Sign the Mac app of a release with our own certificate, on the computer that has the key. That can be
# Linux: it needs `cargo install apple-codesign`. The zip is changed in place.
#   scripts/sign-mac.sh Erle-mac.zip mac.key mac.pem
set -euo pipefail
zip="$(realpath "$1")"; key="$(realpath "$2")"; certificate="$(realpath "$3")"
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
unzip -q "$zip" -d "$T"
rcodesign sign --timestamp-url none --pem-file "$key" --pem-file "$certificate" "$T/Erle.app"
# Another certificate, and every person is asked again for the microphone and for typing.
mine="$(openssl x509 -in "$certificate" -noout -fingerprint -sha1 | sed 's/.*=//; s/://g' | tr A-F a-f)"
for program in Erle erle-service erle-mcp; do
    rcodesign print-signature-info "$T/Erle.app/Contents/MacOS/$program" | grep "designated.*$mine" > /dev/null || { echo "$program is not signed with it"; exit 1; }
done
rm "$zip"; (cd "$T"; zip -qry "$zip" Erle.app)
echo "signed $zip"
