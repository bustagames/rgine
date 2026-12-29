"""Make the positioned sounds of the valley: water, bees, bird songs and wings.

The bees, birds, wings and shore are synthesized here. The waterfall is a looping
edit of the recording in source/falls.wav. Needs numpy and scipy. The game
starts each looping take again before the last one ends, so both ends fade with
equal power over FADE seconds.
"""
from math import pi, tau
from pathlib import Path
import wave

import numpy as np
from scipy.signal import butter, fftconvolve, sosfilt

AUDIO = Path(__file__).resolve().parents[1] / "assets/audio"
RATE = 32000
FADE = .5
rng = np.random.default_rng(73)


def seconds(length):
    return np.arange(round(length * RATE)) / RATE


def band(signal, low, high, order=2):
    return sosfilt(butter(order, (low, high), "bandpass", fs=RATE, output="sos"), signal)


def looped(signal):
    n = round(FADE * RATE)
    ramp = np.sin(np.linspace(0, pi / 2, n))
    signal = signal.copy()
    signal[:n] *= ramp
    signal[-n:] *= ramp[::-1]
    return signal


def outdoors(signal, amount=.22):
    """A short, dull tail, as from trees around the singer."""
    t = seconds(.45)
    tail = band(rng.normal(size=t.size), 700, 4200) * np.exp(-t * 11)
    tail /= np.sqrt(np.sum(tail**2))
    wet = fftconvolve(signal, tail)[:signal.size + t.size // 2]
    return np.pad(signal, (0, wet.size - signal.size)) + amount * wet


def save(name, signal, peak):
    signal = signal * (peak / np.max(np.abs(signal)))
    n = min(160, signal.size // 8)
    signal[:n] *= np.linspace(0, 1, n)
    signal[-n:] *= np.linspace(1, 0, n)
    with wave.open(str(AUDIO / f"{name}.wav"), "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(RATE)
        out.writeframes((signal * 32767).round().astype("<i2").tobytes())


def falls():
    with wave.open(str(Path(__file__).with_name("falls.wav"))) as source:
        assert (source.getframerate(), source.getnchannels()) == (RATE, 1)
        take = np.frombuffer(source.readframes(source.getnframes()), "<i2") / 32768
    take = take[RATE // 2:RATE // 2 + 4 * RATE]
    # The recording sits close to the splash. Weight below it gives the drop.
    low = band(rng.normal(size=take.size), 70, 420, 1)
    save("falls-loop", looped(take / np.std(take) + .55 * low / np.std(low)), .82)


def bees():
    t = seconds(2)
    total = np.zeros(t.size)
    for _ in range(14):
        pitch = rng.uniform(196, 262)
        drift = 9 * np.sin(tau * rng.uniform(.4, 1.6) * t + rng.uniform(0, tau))
        jitter = np.cumsum(rng.normal(size=t.size)) * .02
        phase = tau * np.cumsum(pitch + drift + jitter) / RATE + rng.uniform(0, tau)
        wing = sum(np.sin(k * phase + rng.uniform(0, tau)) / k**1.15 for k in range(1, 13))
        near = .5 + .5 * np.sin(tau * rng.uniform(.25, .9) * t + rng.uniform(0, tau))
        total += wing * (.25 + near**2)
    total = band(total, 170, 3600, 1) + .02 * band(rng.normal(size=t.size), 300, 2500)
    save("bees-loop", looped(total), .5)


def shore():
    """Small waves turning over between stones."""
    t = seconds(2.4)
    swell = np.sin(pi * t / 2.4)**2
    total = .5 * band(rng.normal(size=t.size), 260, 1500, 1) * swell**2
    for _ in range(46):
        start = rng.triangular(.1, 1.1, 2.2)
        length = rng.uniform(.02, .07)
        drop = seconds(length)
        pitch = rng.uniform(420, 1300) * (1 + drop * rng.uniform(2, 9))
        pop = np.sin(tau * np.cumsum(pitch) / RATE) * np.exp(-drop * 5 / length)
        at = round(start * RATE)
        end = min(total.size, at + pop.size)
        total[at:end] += pop[:end - at] * rng.uniform(.1, .5) * swell[at]
    save("shore-lap", total, .5)


def note(length, low, high, bend=1., trill=0., depth=0.):
    t = seconds(length)
    x = t / length
    pitch = low + (high - low) * x**bend + depth * np.sin(tau * trill * t)
    phase = tau * np.cumsum(pitch) / RATE
    body = np.sin(phase) + .12 * np.sin(2 * phase) + .03 * np.sin(3 * phase)
    return body * np.sin(pi * np.clip(x, 0, 1)**.6)**1.4


def song(name, notes, peak):
    """Join (gap before the note, loudness, note) triples."""
    parts = []
    for gap, loud, sound in notes:
        parts += [np.zeros(round(gap * RATE)), loud * sound]
    save(name, outdoors(np.concatenate(parts)), peak)


def birds():
    song("bird-warbler", [
        (0, .5, note(.07, 4300, 5300)), (.035, .7, note(.06, 5600, 4500)),
        (.03, .8, note(.09, 3900, 5200, .6)), (.04, 1, note(.16, 4700, 4300, 1, 38, 420)),
        (.04, .8, note(.06, 5400, 4100)), (.03, .7, note(.08, 4100, 5000, 2)),
        (.03, .5, note(.12, 5100, 3700, .7))], .6)
    song("bird-tit", [part for i in range(3) for part in (
        (.05 if i else 0, .9, note(.11, 4450, 4250)), (.03, .8, note(.13, 3350, 3250)))], .55)
    song("bird-thrush", [
        (0, .8, note(.17, 2100, 2700, .7)), (.05, 1, note(.2, 2850, 2300, 1.4)),
        (.04, .8, note(.12, 1950, 2500, 1, 24, 90)), (.06, .5, note(.14, 3300, 4300, 1, 46, 380))], .6)
    song("bird-alarm", [(.05 if i else 0, 1 - i * .1, note(.045, 5000, 3300, .5))
                        for i in range(5)], .55)


def wings():
    t = seconds(1)
    rate = 15 - 4 * t
    beat = np.clip(np.sin(tau * np.cumsum(rate) / RATE), 0, 1)**1.7
    air = band(rng.normal(size=t.size), 350, 2600, 1) + .4 * band(rng.normal(size=t.size), 2600, 7000, 1)
    save("bird-wings", air * beat * np.exp(-t * 2.4), .6)


if __name__ == "__main__":
    falls()
    bees()
    shore()
    birds()
    wings()
