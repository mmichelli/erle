#!/usr/bin/env python3
"""Write latest.json and latest.sig into a folder of release files: docs/updates.md.

Usage: scripts/release-list.py folder key.pem [version]

The key is a P-256 private key, made once with
    openssl ecparam -name prime256v1 -genkey -noout -out key.pem
The version is the one in Cargo.toml, unless it is given. Every file in the folder is in the list.
"""
import base64, hashlib, json, os, re, subprocess, sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
KEYS = ["crates/service/src/update.rs", "apps/android/app/src/main/java/no/michelli/erle/Release.kt"]
OURS = ("latest.json", "latest.sig")

def openssl(*args, words=None):
    return subprocess.run(["openssl", *args], input=words, check=True, stdout=subprocess.PIPE).stdout

def sign(key, words):
    """ECDSA P-256 with SHA-256, as DER."""
    return openssl("dgst", "-sha256", "-sign", key, words=words)

def public(key):
    return base64.b64encode(openssl("pkey", "-in", key, "-pubout", "-outform", "DER")).decode()

def built_in(path):
    """The key that this program was built with, and whether it is the one for tests."""
    code = open(os.path.join(HERE, path)).read()
    def const(name): return re.search(rf'const (?:val )?{name}(?:: &str)? = (.+?);?\n', code).group(1).strip('"')
    test, key = const("TEST"), const("KEY")
    return (test, True) if key == "TEST" else (key, key == test)

def listed(folder, version):
    files = {}
    for name in sorted(os.listdir(folder)):
        path = os.path.join(folder, name)
        if name in OURS or not os.path.isfile(path): continue
        with open(path, "rb") as f: files[name] = {"size": os.path.getsize(path), "sha256": hashlib.file_digest(f, "sha256").hexdigest()}
    if not files: sys.exit(f"There are no files in {folder}")
    return (json.dumps({"version": version, "files": files}, indent=1) + "\n").encode()

def main():
    if len(sys.argv) not in (3, 4): sys.exit(__doc__)
    folder, key = sys.argv[1:3]
    version = sys.argv[3] if len(sys.argv) == 4 else re.search(r'(?m)^version = "(.+)"', open(os.path.join(HERE, "Cargo.toml")).read()).group(1)
    if not re.fullmatch(r"\d{1,4}\.\d{1,4}\.\d{1,4}", version): sys.exit(f"{version} is not a version")
    # Signed with another key it would look right here, and no Erle would take it.
    for path in KEYS:
        there, test = built_in(path)
        if there != public(key): sys.exit(f"{path} has another key: nothing is written")
        if test: print(f"{path} has the test key: a release built from it does not update", file=sys.stderr)
    words = listed(folder, version)
    for name, what in zip(OURS, (words, sign(key, words))):
        with open(os.path.join(folder, name), "wb") as f: f.write(what)
    print(words.decode(), end="")

if __name__ == "__main__": main()
