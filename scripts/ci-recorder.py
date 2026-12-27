#!/usr/bin/env python3
# For CI, as `pw-record`: a second of a tone, written when it is asked to stop. The file RECORDER
# names may say `ends`, by itself after a second as when a microphone is unplugged, or `fails`.
import math, os, signal, struct, sys, time, wave

def end(*_):
    with wave.open(sys.argv[-1], "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(16000)
        out.writeframes(b"".join(struct.pack("<h", int(9000 * math.sin(i / 9))) for i in range(16000)))
    sys.exit(0)

how = open(os.environ["RECORDER"]).read().strip()
if how == "fails":
    sys.exit(1)
if how == "ends":
    time.sleep(1)
    end()
signal.signal(signal.SIGINT, end)
while True:
    signal.pause()
