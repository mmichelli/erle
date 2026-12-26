#!/bin/sh
# Builds Erle and puts it in your home folder: the service, the laptop app and its typeface.
# Run it again to update. It starts nothing, and leaves settings you already have alone.
set -eu
cd "$(dirname "$0")/../.."
cargo build --release -p erle-service -p erle-app

install -Dm755 -t ~/.local/bin target/release/erle target/release/erle-app
install -Dm644 -t ~/.local/share/fonts/erle packaging/fonts/*
mkdir -p ~/.local/share/applications
# With its whole path: the desktop may not look in ~/.local/bin.
sed "s|^Exec=.*|Exec=\"$HOME/.local/bin/erle-app\"|" packaging/linux/no.michelli.Erle.desktop > ~/.local/share/applications/no.michelli.Erle.desktop
install -Dm644 -t ~/.config/systemd/user packaging/linux/erle.service
fc-cache ~/.local/share/fonts/erle

env=~/.config/erle/env
if [ ! -e "$env" ]; then
    mkdir -p ~/.config/erle
    (umask 077 && echo "ERLE_KEY=$(target/release/erle key)" > "$env")
    echo "Made a key in $env"
fi
echo "Installed. To run the service: systemctl --user daemon-reload && systemctl --user restart erle"
