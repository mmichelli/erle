#!/usr/bin/env bash
# Erle for Debian and Ubuntu, as one package: the app, its service and its face. Built on the oldest
# system it is for, after `cargo build --release -p erle-app -p erle-service`.
#   packaging/linux/deb.sh          makes target/erle.deb
set -euo pipefail
cd "$(dirname "$0")/../.."
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
OUT=target/deb
rm -rf "$OUT"
install -Dm755 -s target/release/erle target/release/erle-app -t "$OUT/usr/bin"
# Here it is installed for everybody, and is not in somebody's own folder.
sed -e 's|%h/.local/bin/erle|/usr/bin/erle|' -e '/^#   /d' -e '/^#$/d' packaging/linux/erle.service | install -Dm644 /dev/stdin "$OUT/usr/lib/systemd/user/erle.service"
sed '/^#/d' packaging/linux/no.michelli.Erle.desktop | install -Dm644 /dev/stdin "$OUT/usr/share/applications/no.michelli.Erle.desktop"
install -Dm644 packaging/icon/erle.svg "$OUT/usr/share/icons/hicolor/scalable/apps/no.michelli.Erle.svg"
install -Dm644 packaging/fonts/*.ttf -t "$OUT/usr/share/fonts/truetype/erle"
install -Dm644 LICENSE "$OUT/usr/share/doc/erle/copyright"
install -Dm644 packaging/fonts/OFL.txt crates/tidy/NOTICE.md -t "$OUT/usr/share/doc/erle"
install -Dm644 crates/writing/NOTICE.md "$OUT/usr/share/doc/erle/NOTICE-words.md"
# A new Erle comes with the system's own updates, from the releases, and only if our key signed it.
install -Dm644 packaging/linux/erle.sources -t "$OUT/etc/apt/sources.list.d"
install -Dm644 packaging/linux/52erle -t "$OUT/etc/apt/apt.conf.d"
mkdir -p "$OUT/DEBIAN"
printf '/etc/apt/%s\n' sources.list.d/erle.sources apt.conf.d/52erle > "$OUT/DEBIAN/conffiles"
cat > "$OUT/DEBIAN/control" <<CONTROL
Package: erle
Version: $VERSION
Architecture: $(dpkg --print-architecture)
Maintainer: Mario Michelli <mmichelli@users.noreply.github.com>
Homepage: https://erle.michelli.no
Section: editors
Priority: optional
Depends: libgtk-4-1 (>= 4.14), libadwaita-1-0 (>= 1.5), libc6 (>= 2.39), ffmpeg, fonts-inter
Recommends: wtype | xdotool
Description: Say it, and it is written in your words
 Speak into your phone or your computer, and write in a folder of Markdown notes.
CONTROL
# Always packed this way: an Erle in ~/.local/bin takes the programs out of it by itself.
dpkg-deb --root-owner-group -Zzstd --build "$OUT" target/erle.deb
