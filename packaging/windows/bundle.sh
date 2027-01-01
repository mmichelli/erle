#!/usr/bin/env bash
# Erle for Windows, in one folder that needs nothing else: the app, its service, the parts of
# GTK it uses, and its faces. Run in MSYS2 (UCRT64) after `cargo build --release -p erle-app -p erle-service`.
#   packaging/windows/bundle.sh          makes target/Erle-windows
set -euo pipefail
OUT=target/Erle-windows
# bin beside share and lib: where the parts of GTK look for each other.
rm -rf "$OUT"; mkdir -p "$OUT/bin" "$OUT/fonts" "$OUT/share/glib-2.0/schemas" "$OUT/share/icons" "$OUT/lib"
cp target/release/erle-app.exe "$OUT/bin/Erle.exe"
cp target/release/erle.exe "$OUT/bin/erle-service.exe"
cp packaging/icon/erle.ico "$OUT/"
# What draws pictures, icons among them, is loaded while it runs: bring it and what it needs.
cp -r "$MINGW_PREFIX/lib/gdk-pixbuf-2.0" "$OUT/lib/"
for part in "$OUT/bin/Erle.exe" "$OUT/bin/erle-service.exe" $(find "$OUT/lib" -name '*.dll'); do
    ldd "$part" | awk -v at="$(cygpath -u "$MINGW_PREFIX")/" 'index($3, at) == 1 { print $3 }'
done | sort -u | xargs -I{} cp {} "$OUT/bin/"
cp "$MINGW_PREFIX/share/glib-2.0/schemas/gschemas.compiled" "$OUT/share/glib-2.0/schemas/"
cp -r "$MINGW_PREFIX/share/icons/hicolor" "$OUT/share/icons/"
mkdir -p "$OUT/share/icons/Adwaita" && cp -r "$MINGW_PREFIX/share/icons/Adwaita/symbolic" "$MINGW_PREFIX/share/icons/Adwaita/index.theme" "$OUT/share/icons/Adwaita/"
# What each part is given out under goes with it: GTK and most of what it stands on is LGPL.
mkdir -p "$OUT/licences"
cp LICENSE "$OUT/licences/Erle.txt"; cp crates/tidy/NOTICE.md "$OUT/licences/Erle cleaner.md"; cp crates/writing/NOTICE.md "$OUT/licences/Erle words.md"
packages="$(find "$OUT/bin" -name '*.dll' -printf "$MINGW_PREFIX/bin/%f\n" | xargs pacman -Qqo | sort -u)"
for package in $packages; do
    from="$MINGW_PREFIX/share/licenses/${package#"$MINGW_PACKAGE_PREFIX-"}"
    if [ -d "$from" ]; then
        cp -r "$from" "$OUT/licences/"
    else
        pacman -Qi "$package" | grep -E '^(Name|Version|URL|Licenses) ' >> "$OUT/licences/Others.txt"
    fi
done
test -d "$OUT/licences/gtk4"
# The faces: Space Grotesk is in the repository, Inter is fetched (both under the Open Font License).
cp packaging/fonts/*.ttf "$OUT/fonts/"; cp packaging/fonts/OFL.txt "$OUT/fonts/Space Grotesk OFL.txt"
curl -sSfL -o "$OUT/inter.zip" https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip
unzip -q -j "$OUT/inter.zip" extras/ttf/Inter-Regular.ttf extras/ttf/Inter-Italic.ttf extras/ttf/Inter-Medium.ttf extras/ttf/Inter-SemiBold.ttf extras/ttf/Inter-Bold.ttf LICENSE.txt -d "$OUT/fonts"; mv "$OUT/fonts/LICENSE.txt" "$OUT/fonts/Inter OFL.txt"; rm "$OUT/inter.zip"
du -sh "$OUT" | cut -f1; ls "$OUT" "$OUT/fonts"
