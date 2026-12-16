#!/usr/bin/env python3
"""Independent cross-check for vx-wav using only Python's standard `wave` module.

Usage:
  wave_check.py read DIR    For every DIR/*.wav (sorted): print
                            "NAME ok NCHANNELS SAMPWIDTH FRAMERATE NFRAMES" and write the raw
                            frames to DIR/NAME.raw, or print "NAME err EXCEPTION_TYPE".
  wave_check.py write DIR   Write deterministic PCM files DIR/py_*.wav with `wave` plus the raw
                            frames they contain to DIR/py_*.raw; print one name per line.

The Rust test (tests/python_crosscheck.rs) drives both modes and compares results. Run with
`python3 -I` so nothing from the working directory is imported.
"""
import os
import random
import sys
import wave


def read_mode(d):
    for name in sorted(os.listdir(d)):
        if not name.endswith(".wav"):
            continue
        path = os.path.join(d, name)
        try:
            with wave.open(path, "rb") as w:
                n = w.getnframes()
                frames = w.readframes(n)
                info = (w.getnchannels(), w.getsampwidth(), w.getframerate(), n)
        except Exception as e:  # report any failure to the Rust side
            print(f"{name} err {type(e).__name__}")
            continue
        with open(path + ".raw", "wb") as f:
            f.write(frames)
        print(f"{name} ok {info[0]} {info[1]} {info[2]} {info[3]}")


def write_mode(d):
    rng = random.Random(20261215)
    for sw in (1, 2, 3, 4):
        for nch in (1, 2, 3, 5):
            for nframes in (0, 1, 2, 7, 1000):
                rate = rng.choice((8000, 22050, 44100, 96000))
                data = bytes(rng.getrandbits(8) for _ in range(sw * nch * nframes))
                name = f"py_{sw}_{nch}_{nframes}"
                with wave.open(os.path.join(d, name + ".wav"), "wb") as w:
                    w.setnchannels(nch)
                    w.setsampwidth(sw)
                    w.setframerate(rate)
                    w.writeframes(data)
                with open(os.path.join(d, name + ".raw"), "wb") as f:
                    f.write(data)
                print(name)


if __name__ == "__main__":
    mode, d = sys.argv[1], sys.argv[2]
    if mode == "read":
        read_mode(d)
    elif mode == "write":
        write_mode(d)
    else:
        sys.exit(f"unknown mode {mode}")
