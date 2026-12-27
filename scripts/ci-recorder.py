#!/usr/bin/env python3
# For CI, as `pw-record`: a second of a tone, written when it is asked to stop.
import math, signal, struct, sys, wave

def end(*_):
    with wave.open(sys.argv[-1], "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(16000)
        out.writeframes(b"".join(struct.pack("<h", int(9000 * math.sin(i / 9))) for i in range(16000)))
    sys.exit(0)

signal.signal(signal.SIGINT, end)
while True:
    signal.pause()
