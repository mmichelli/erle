#!/usr/bin/env bash
# The model that takes the "um"s out, run on this machine by Erle's own code.
set -euo pipefail
at=target/tidy-model
mkdir -p "$at"
url=$(sed -n 's/^const FROM: &str = "\(.*\)";/\1/p' crates/service/src/tidier.rs)
[ -f "$at/m.zip" ] || curl -sSfL --retry 3 -o "$at/m.zip" "$url"
python3 -I -c 'import sys, zipfile; zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])' "$at/m.zip" "$at"
ERLE_TIDY=$(dirname "$(find "$PWD/$at" -name runtime.json)") cargo test -p erle-tidy --test real -- --ignored
