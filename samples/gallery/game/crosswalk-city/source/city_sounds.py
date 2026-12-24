#!/usr/bin/env python3
"""Write the horn, siren, whistle and signal relay of the crossing with Python alone."""
import math
from pathlib import Path
import random
import struct
import wave

RATE = 32000
GAME = Path(__file__).resolve().parents[2]


def save(path, length, sample, level):
    count = int(RATE * length)
    values = [sample(i / RATE) * min(1, i / 160, (count - i) / 800) for i in range(count)]
    peak = max(map(abs, values))
    with wave.open(str(GAME / path), "wb") as out:
        out.setparams((1, 2, RATE, count, "NONE", ""))
        out.writeframes(b"".join(struct.pack("<h", round(v / peak * level * 32767)) for v in values))


def tone(pitch, at, parts):
    return sum(gain * math.sin(math.tau * pitch * n * at) for n, gain in enumerate(parts, 1))


def main():
    noise = random.Random(7)
    brass = (1, .7, .5, .35, .2, .12)
    save("shared/assets/audio/horn.wav", .45, lambda t: tone(415, t, brass) + tone(523, t, brass), .45)
    # The pitch glides up and down once. Its phase is the integral of the pitch.
    save("shared/assets/audio/siren.wav", 1.44,
         lambda t: tone(1, 900 * t - 300 * 1.44 / math.tau * math.sin(math.tau * t / 1.44), (1, .3, .15)), .4)
    save("shared/assets/audio/whistle.wav", 1.2,
         lambda t: math.sin(math.tau * 2900 * t + 2.2 * math.sin(math.tau * 38 * t)) + .12 * noise.uniform(-1, 1), .35)
    save("crosswalk-city/assets/audio/relay.wav", .3,
         lambda t: sum(math.exp(-(t - at) * 260) * (noise.uniform(-1, 1) + math.sin(math.tau * 1800 * (t - at)))
                       for at in (0, .07) if t >= at), .5)


if __name__ == "__main__":
    main()
