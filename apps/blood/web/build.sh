#!/usr/bin/env bash
# Makes the page for the phone: Penpal's editor as one web page, with Erle's seam in it, in `out/index.html`.
# Nothing is fetched: Blood and the packages it needs have to be on the machine already, as Penpal's own build leaves them.
#   BLOOD  the compiler, 0.0.25 (default: the one Penpal's build uses)
#   OUT    where it is built (default ~/.cache/erle-blood-target)
# `./build.sh test [mix|plug|erle|page|site]` runs the tests (all five without a name), and builds nothing.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
blood="${BLOOD:-$HOME/.cache/easy-to-mix-up-blood/v/blood}"
out="${OUT:-$HOME/.cache/erle-blood-target}"
work="$out/web"
export BLOOD_OFFLINE=1
[ -x "$blood" ] || { echo "no Blood at $blood: set BLOOD (see the top of build.sh)" >&2; exit 1; }

# The colours are Erle's, and every one of them is one of design/tokens.css.
for colour in $(grep -o '#[0-9A-Fa-f]\{6\}' "$here/site/erle.css" | sort -u); do
    grep -qi "$colour" "$root/design/tokens.css" || { echo "site/erle.css: $colour is not in design/tokens.css" >&2; exit 1; }
done

mkdir -p "$work/out" "$work/fonts"
"$here/../get-editor.sh"
editor="$here/../penpal-editor"
rm -rf "${work:?}/erle"
cp -r "$here/../erle" "$work/erle"
for part in mix checker plug; do
    rm -rf "${work:?}/$part"
    cp -r "$editor/$part" "$work/$part"
done
for part in page site; do
    rm -rf "${work:?}/$part"
    cp -r "$here/$part" "$work/$part"
done
rm -rf "$work/vendor"
cp -r "$editor/vendor" "$work/vendor"
# The editor's own page. Its script is used without what only Penpal's site does (site/write.patch): when a newer editor no
# longer fits the patch, the build stops here.
cp "$editor/page/editor.css" "$editor/page/voice.js" "$editor/page/write.js" "$work/site/"
patch -s -F0 --no-backup-if-mismatch "$work/site/write.js" "$here/site/write.patch" \
    || { echo "site/write.patch does not fit this version of the editor: see README.md, \"The editor's script\"" >&2; exit 1; }
# What the words mean, with their drawings, and the letters: Erle's own.
cp "$root/crates/writing/src/meanings.txt" "$work/meanings.txt"
cp "$root/design/fonts/inter-400.woff2" "$root/design/fonts/inter-600.woff2" "$root/design/fonts/space-grotesk-700.woff2" "$work/fonts/"
echo 'Workspace { members: ["checker", "mix", "plug", "erle", "page", "site"] }' > "$work/workspace.blood"

cd "$work"
nice -n 10 "$blood" pkg lock --offline
nice -n 10 "$blood" pkg fetch --offline
if [ "${1:-}" = test ]; then
    shift
    case "${1:-}" in
        mix|plug|erle|page|site) which="$1"; shift ;;
        *) which="mix plug erle page site" ;;
    esac
    bad=0
    for part in $which; do
        echo "== $part"
        nice -n 10 "$blood" test "$part" "$@" || bad=1
    done
    # The foot row's two places, as the style sheet has them: sums, and no browser.
    echo "== places"
    python3 -I "$here/test/places.py" || bad=1
    exit $bad
fi
nice -n 10 "$blood" build page.root -o out/page.wasm --emit cdylib --target wasm32-unknown-unknown --opt z
nice -n 10 "$blood" build site.main -o out/build
./out/build
mkdir -p "$here/out"
cp out/index.html "$here/out/index.html"
ls -l "$here/out/index.html"
