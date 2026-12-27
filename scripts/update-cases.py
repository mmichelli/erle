#!/usr/bin/env python3
"""Write crates/core/tests/cases/updates.json, which the checks in Rust and in Kotlin are both tried on.

Usage: scripts/update-cases.py test-key.pem other-key.pem

Both keys are thrown away afterwards. The public half of the first is TEST in the two files that
have the key.
"""
import base64, hashlib, importlib, json, os, sys

make = importlib.import_module("release-list")
NAME, WORDS = "erle.apk", "a new Erle"
SUM = hashlib.sha256(WORDS.encode()).hexdigest()

def main():
    key, other = sys.argv[1:3]
    cases = []

    def case(why, new=False, version="0.1.3", here="0.1.2", files=None, words=None, by=key, sig=None, got=None, fits=False, file=NAME):
        if files is None: files = {NAME: {"size": len(WORDS), "sha256": SUM}}
        if words is None: words = json.dumps({"version": version, "files": files})
        if sig is None: sig = make.sign(by, words.encode())
        one = {"why": why, "list": words, "sig": base64.b64encode(sig).decode(), "here": here, "file": file, "new": {"version": version, **files[file]} if new else None}
        if got is not None: one |= {"got": got, "fits": fits}
        cases.append(one)

    case("a higher version is taken", True, got=WORDS, fits=True)
    case("ten is more than nine", True, version="0.1.10", here="0.1.9")
    case("the middle number counts before the last", True, version="0.2.0", here="0.1.9")
    case("the same version is not taken", version="0.1.2")
    case("an old release is not offered as a new one", version="0.1.1")
    case("nine is less than ten", version="0.1.9", here="0.1.10")
    case("another key signed it", by=other)
    good = json.dumps({"version": "0.1.3", "files": {NAME: {"size": 1, "sha256": SUM}}})
    case("it was changed after it was signed", words=good.replace("0.1.3", "0.1.4"), sig=make.sign(key, good.encode()))
    case("a space more is a change", words=good + " ", sig=make.sign(key, good.encode()))
    case("there is no signature", sig=b"")
    case("the signature is cut off", words=good, sig=make.sign(key, good.encode())[:-4])
    case("the signature is no signature", sig=b"erle")
    case("signed, and not a list", words="<html>")
    case("signed, and empty", words="")
    case("a version with letters", version="0.1.3-rc1")
    case("a version of two numbers", version="0.2")
    case("a version below nothing", version="0.1.-3")
    case("a list without this file", files={"erle.deb": {"size": 1, "sha256": SUM}})
    case("a file with no size", files={NAME: {"size": 0, "sha256": SUM}})
    case("a sum that is too short", files={NAME: {"size": 1, "sha256": SUM[:-2]}})
    case("a sum that is no sum", files={NAME: {"size": 1, "sha256": "x" * 64}})
    case("a download with other words of the same length", True, got=WORDS[::-1])
    case("a download that is cut off", True, got=WORDS[:-1])
    case("a download that is longer", True, got=WORDS + "!")
    case("a download of nothing", True, got="")

    path = os.path.join(make.HERE, "crates/core/tests/cases/updates.json")
    with open(path, "w") as f: f.write("[\n" + ",\n".join(json.dumps(one) for one in cases) + "\n]\n")
    print(make.public(key))

main()
