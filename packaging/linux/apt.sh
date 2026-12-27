#!/usr/bin/env bash
# What apt reads to find a new Erle, to be put beside erle.deb in the release. The key is only on
# the computer that releases, so this is not done on GitHub.
#   packaging/linux/apt.sh <folder with erle.deb> <the secret key>      makes Packages and InRelease
set -euo pipefail
cd "$1"
KEY="$2"
OWN="$(mktemp -d)"
trap 'GNUPGHOME="$OWN" gpgconf --kill gpg-agent; rm -rf "$OWN"' EXIT
export GNUPGHOME="$OWN"
part="$(ar t erle.deb | grep '^control\.tar')"
ar p erle.deb "$part" > "$OWN/$part"
{
    tar -xOf "$OWN/$part" ./control
    echo "Filename: erle.deb"
    echo "Size: $(stat -c %s erle.deb)"
    echo "SHA256: $(sha256sum erle.deb | cut -c1-64)"
} > Packages
cat > "$OWN/Release" <<RELEASE
Origin: Erle
Label: Erle
Suite: stable
Architectures: amd64
Date: $(LC_ALL=C date -Ru)
SHA256:
 $(sha256sum Packages | cut -c1-64) $(stat -c %s Packages) Packages
RELEASE
gpg --batch -q --import "$KEY"
gpg --batch -q --yes --clearsign -o InRelease "$OWN/Release"
