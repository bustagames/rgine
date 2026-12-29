"""Synthesize the engine and the crash. Needs NumPy.

Run from any folder: python3 samples/gallery/game/parallel-parking/source/audio.py

The engine is nine cues of 0.8 seconds, from slow to fast. The game starts one every
0.4 seconds. All tones repeat every 0.4 seconds, so a cue fades into the next one
without a beat.
"""
import wave
from pathlib import Path

import numpy as np

RATE = 32000
OUT = Path(__file__).resolve().parents[1] / "assets/audio"
random = np.random.default_rng(4)


def write(name, sound):
    with wave.open(str(OUT / f"{name}.wav"), "wb") as file:
        file.setparams((1, 2, RATE, 0, "NONE", ""))
        file.writeframes((np.clip(sound, -1, 1) * 32767).astype("<i2").tobytes())


def band(noise, low, high):
    """Keep the part of a repeating noise between two frequencies."""
    spectrum = np.fft.rfft(noise)
    pitch = np.fft.rfftfreq(len(noise), 1 / RATE)
    spectrum[(pitch < low) | (pitch > high)] = 0
    noise = np.fft.irfft(spectrum, len(noise))
    return noise / np.abs(noise).max()


def engine(step):
    period = RATE * 2 // 5
    # Whole turns in 0.4 seconds.
    turns = 9 + 2 * step
    phase = 2 * np.pi * turns * np.arange(period) / period
    # Four cylinders fire at slightly different strengths.
    tone = sum(level * np.sin(order * phase + shift) for order, level, shift in (
        (1, .16, .3), (2, 1, 0), (3, .13, 1.1), (4, .62, .7), (6, .34, 2.1), (8, .2, .4), (10, .1, 1.9), (12, .06, .2)))
    puff = np.maximum(0, np.sin(2 * phase)) ** 3
    air = band(random.standard_normal(period), 90, 1400)
    loop = np.tanh(.9 * tone) + .22 * air * (.35 + puff)
    loop /= np.abs(loop).max()
    fade = np.sin(np.linspace(0, np.pi, 2 * period, endpoint=False)) ** 2
    return np.tile(loop, 2) * fade * (.13 + .012 * step)


def crash():
    length = int(1.3 * RATE)
    t = np.arange(length) / RATE
    thud = np.sin(2 * np.pi * (46 * t + 2.6 * (1 - np.exp(-22 * t)))) * np.exp(-9 * t)
    crunch = band(random.standard_normal(length), 250, 3800) * np.exp(-13 * t)
    sound = .9 * thud + 1.1 * crunch
    # Bent metal rings at uneven pitches.
    for pitch, level, decay in ((311, .2, 7), (497, .16, 9), (823, .13, 11), (1290, .09, 14), (2147, .06, 18)):
        sound += level * np.sin(2 * np.pi * pitch * t + pitch) * np.exp(-decay * t)
    # Splinters of glass follow.
    for start in np.sort(random.uniform(.05, .6, 26)):
        at = int(start * RATE)
        s = t[:length - at]
        sound[at:] += .11 * (1 - start) * np.sin(2 * np.pi * random.uniform(2600, 7200) * s) * np.exp(-55 * s)
    sound[-RATE // 10:] *= np.linspace(1, 0, RATE // 10)
    return .7 * sound / np.abs(sound).max()


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    for step in range(9):
        write(f"parking-engine-{step}", engine(step))
    write("parking-crash", crash())
