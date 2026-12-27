#!/usr/bin/env python3
"""Offer the files in a folder as a release, signed with a key made here, to an Erle built for tests.

Usage: scripts/ci-offer.py folder version port key.pem

The key is made if it is not there. The half that Erle is told to trust is written to key.pem.pub.
"""
import functools, http.server, importlib, os, sys

make = importlib.import_module("release-list")

def main():
    folder, version, port, key = sys.argv[1:]
    if not os.path.exists(key): make.openssl("ecparam", "-name", "prime256v1", "-genkey", "-noout", "-out", key)
    words = make.listed(folder, version)
    for name, what in zip(make.OURS, (words, make.sign(key, words))):
        with open(os.path.join(folder, name), "wb") as f: f.write(what)
    with open(key + ".pub", "w") as f: f.write(make.public(key))
    http.server.ThreadingHTTPServer(("127.0.0.1", int(port)), functools.partial(http.server.SimpleHTTPRequestHandler, directory=folder)).serve_forever()

if __name__ == "__main__": main()
