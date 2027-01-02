#!/usr/bin/env bash
# Puts the editor together and builds it. Blood, its kit and wgpu-native have to be there already.
# The brain, the short list, the plug and the parts of the window that Erle does not change are Penpal's editor, at the
# version in get-editor.sh. Erle's own is erle/ and window/ here.
#   BLOOD  the compiler, 0.0.25
#   KIT    `pkg` of Blood's own repository at that version: the window kit is in there
#   WGPU   wgpu-native 29.0.1.1, unpacked
#   OUT    where it is built (default ~/.cache/erle-blood-target)
# `./build.sh test [mix|plug|erle|window]` runs the tests (all four without a name), and builds nothing.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
blood="${BLOOD:-blood}"
kit="${KIT:?KIT is missing: see the top of build.sh}"
wgpu="${WGPU:?WGPU is missing: see the top of build.sh}"
out="${OUT:-$HOME/.cache/erle-blood-target}"
work="$out/native"
export BLOOD_CC="${BLOOD_CC:-clang}" BLOOD_OFFLINE=1

# The kit has to be part of the same workspace, for only there it may use a wgpu that is not installed.
mkdir -p "$work/pkg" "$out/bin"
for part in abi color gpu motion verify ui svg xml; do
    rm -rf "$work/pkg/$part"
    cp -r "$kit/$part" "$work/pkg/$part"
done
"$here/get-editor.sh"
for part in mix checker plug; do
    rm -rf "$work/$part"
    cp -r "$here/penpal-editor/$part" "$work/$part"
done
# The window: the files that Erle has no version of its own of are the editor's.
for part in erle window; do
    rm -rf "$work/$part"
    cp -r "$here/$part" "$work/$part"
done
for file in ask box help rows side; do
    [ ! -e "$here/window/$file.blood" ] || { echo "window/$file.blood is the editor's: see get-editor.sh" >&2; exit 1; }
    cp "$here/penpal-editor/window/$file.blood" "$work/window/"
done
# The kit brings its own copy of `verify`.
sed -i 's/name: "verify", source: .Blood/name: "verify"/' "$work/mix/package.blood" "$work/plug/package.blood"
# The kit looks for wgpu in /usr/local. Here it gets the one in WGPU, built in, so that the program needs no file of it.
mkdir -p "$work/pkg/ui/wgpu/lib"
cp -r "$wgpu/include" "$work/pkg/ui/wgpu/include"
cp "$wgpu/lib/libwgpu_native.a" "$work/pkg/ui/wgpu/lib/"
sed -i -e 's|include_dirs: \["linux",|include_dirs: ["wgpu/include", "linux",|' \
       -e 's|"-I/usr/local/include"|"-DUI_LINUX_HAS_WGPU=1"|' \
       -e 's|"-L/usr/local/lib", "-Wl,-rpath,/usr/local/lib"|"-Lwgpu/lib"|' "$work/pkg/ui/package.blood"
grep -q 'wgpu/include' "$work/pkg/ui/package.blood" && grep -q 'wgpu/lib' "$work/pkg/ui/package.blood" \
    || { echo "this version of the kit names its libraries in another way" >&2; exit 1; }
members='"window", "erle", "plug", "mix", "checker"'
for part in abi color gpu motion verify ui svg xml ui/app ui/authority ui/doc ui/handoff ui/render_plan ui/tokens; do members="$members, \"pkg/$part\""; done
echo "Workspace { members: [$members] }" > "$work/workspace.blood"

cd "$work"
nice -n 10 "$blood" pkg lock --offline
nice -n 10 "$blood" pkg fetch --offline
if [ "${1:-}" = test ]; then
    shift
    case "${1:-}" in
        mix|plug|erle|window) which="$1"; shift ;;
        *) which="mix plug erle window" ;;
    esac
    bad=0
    for part in $which; do
        echo "== $part"
        nice -n 10 "$blood" test "$part" "$@" || bad=1
    done
    exit $bad
fi
nice -n 10 "$blood" build window.main -o "$out/bin/erle-note"
echo "$out/bin/erle-note"
