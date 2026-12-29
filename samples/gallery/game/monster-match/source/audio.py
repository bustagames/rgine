"""Synthesize the music loop and the effects of Monster Match. Needs NumPy.

Run from any folder: python3 samples/gallery/game/monster-match/source/audio.py
"""
import wave
from pathlib import Path

import numpy as np

RATE = 32000
OUT = Path(__file__).resolve().parents[1] / "assets/audio"
random = np.random.default_rng(10)


def hertz(note):
    return 440 * 2 ** ((note - 69) / 12)


def seconds(length):
    return np.arange(int(length * RATE)) / RATE


def soften(sound, attack=.003, release=.02):
    start, end = int(attack * RATE), int(release * RATE)
    sound = sound.copy()
    sound[:start] *= np.linspace(0, 1, start)
    sound[-end:] *= np.linspace(1, 0, end)
    return sound


def mallet(note, length=.7, bright=1.):
    t, f = seconds(length), hertz(note)
    return soften(np.sin(2 * np.pi * f * t) * np.exp(-6 * t)
                  + .28 * bright * np.sin(2 * np.pi * 3.93 * f * t) * np.exp(-22 * t)
                  + .1 * bright * np.sin(2 * np.pi * 9.2 * f * t) * np.exp(-60 * t))


def bass(note, length=.32):
    t, f = seconds(length), hertz(note)
    wave_ = sum(np.sin(2 * np.pi * f * n * t) / n ** 1.7 for n in (1, 2, 3, 4))
    return soften(wave_ * np.exp(-5 * t), .008, .05)


def whistle(note, length):
    t, f = seconds(length), hertz(note)
    phase = 2 * np.pi * np.cumsum(f * (1 + .006 * np.sin(2 * np.pi * 5.5 * t) * np.minimum(t * 4, 1))) / RATE
    return soften(np.sin(phase) + .12 * np.sin(2 * phase), .03, .06)


def shaker(length=.06):
    noise = np.diff(random.standard_normal(int(length * RATE) + 1))
    return soften(noise * np.exp(-60 * seconds(length)), .002, .01)


def drum(length=.22):
    t = seconds(length)
    return soften(np.sin(2 * np.pi * (52 * t + 3.2 * (1 - np.exp(-28 * t)))) * np.exp(-14 * t))


def snap(length=.12):
    t = seconds(length)
    noise = random.standard_normal(len(t))
    noise = np.convolve(noise, [.5, 0, -.5], "same")
    return soften(noise * np.exp(-38 * t) + .5 * np.sin(2 * np.pi * 330 * t) * np.exp(-50 * t))


def save(name, sound, peak):
    sound = sound / np.abs(sound).max() * peak
    if sound.ndim == 1:
        sound = sound[:, None]
    with wave.open(str(OUT / f"{name}.wav"), "wb") as out:
        out.setnchannels(sound.shape[1])
        out.setsampwidth(2)
        out.setframerate(RATE)
        out.writeframes((sound * 32767).astype("<i2").tobytes())


def music():
    beat, bars = .5, 16
    size = int(bars * 4 * beat * RATE)
    mix = np.zeros((size, 2))

    def play(at, sound, gain, pan=0.):
        # Tails run over the end into the start, so the loop has no seam.
        place = (int(at * beat * RATE) + np.arange(len(sound))) % size
        mix[place, 0] += sound * gain * np.cos((pan + 1) * np.pi / 4)
        mix[place, 1] += sound * gain * np.sin((pan + 1) * np.pi / 4)

    chords = [(48, 52, 55), (45, 48, 52), (41, 45, 48), (43, 47, 50)] * 2 \
        + [(41, 45, 48), (43, 47, 50), (40, 43, 47), (45, 48, 52),
           (41, 45, 48), (43, 47, 50), (48, 52, 55), (43, 47, 50)]
    # Each bar: beat, note and length in beats.
    first = [
        [(0, 76, .5), (.5, 79, .5), (1.5, 76, .5), (2, 72, 1), (3, 74, .5), (3.5, 76, .5)],
        [(0, 72, .5), (1, 69, .5), (1.5, 72, .5), (2.5, 76, 1)],
        [(0, 77, .5), (.5, 76, .5), (1.5, 72, .5), (2, 69, 1), (3, 72, .5), (3.5, 74, .5)],
        [(0, 74, 1), (1.5, 71, .5), (2, 67, 1.5)],
        [(0, 76, .5), (.5, 79, .5), (1.5, 84, .5), (2, 83, 1), (3, 79, .5), (3.5, 76, .5)],
        [(0, 81, .5), (1, 79, .5), (1.5, 76, .5), (2.5, 72, 1)],
        [(0, 77, .5), (.5, 81, .5), (1.5, 77, .5), (2, 76, .5), (2.5, 74, .5), (3, 72, .5), (3.5, 74, .5)],
        [(0, 71, .5), (.5, 74, .5), (1, 79, 1.5)],
    ]
    second = [
        [(0, 81, 1.5), (1.5, 77, .5), (2, 84, 1.5)],
        [(0, 83, 1.5), (1.5, 79, .5), (2, 74, 1.5)],
        [(0, 79, 1.5), (1.5, 76, .5), (2, 83, 1.5)],
        [(0, 81, 1), (1, 84, 1), (2, 81, 1.5)],
        [(0, 77, .5), (.5, 81, .5), (1, 84, 1), (2.5, 81, .5), (3, 77, 1)],
        [(0, 79, .5), (.5, 83, .5), (1, 86, 1), (2.5, 83, .5), (3, 79, 1)],
        [(0, 84, .5), (.5, 79, .5), (1, 76, .5), (1.5, 79, .5), (2, 84, 1.5)],
        [(0, 83, .5), (1, 79, .5), (2, 74, .5), (3, 79, .5)],
    ]
    for bar in range(bars):
        root, third, fifth = chords[bar]
        start = bar * 4
        for step, note in ((0, root), (1, fifth - 12), (2, root), (3, fifth - 12)):
            play(start + step, bass(note - 12), .62)
        play(start + 3.5, bass(root - 12, .16), .4)
        for step in (.5, 1.5, 2.5, 3.5):
            for note, pan in ((root + 12, -.5), (third + 12, 0), (fifth + 12, .5)):
                play(start + step, mallet(note, .22, .5), .17, pan)
        for step in range(8):
            play(start + step / 2, shaker(), .045 if step % 2 else .025, .4)
        for step in (0, 2, 2.5):
            play(start + step, drum(), .5 if step != 2.5 else .3)
        for step in (1, 3):
            play(start + step, snap(), .13, -.2)
        if bar < 8:
            for at, note, _ in first[bar]:
                play(start + at, mallet(note, .8), .36, .15)
        else:
            for at, note, length in second[bar - 8]:
                play(start + at, whistle(note, length * beat * .92), .15, -.15)
                play(start + at, mallet(note - 12, .6), .16, .3)
        if bar in (7, 15):
            for step, note in ((2.5, 79), (2.75, 81), (3, 83), (3.25, 86)):
                play(start + step, mallet(note, .4), .22, .4)
    save("music-monsters", np.tanh(mix * 1.1), .62)


def effects():
    # A bubble pop with a mallet on top. Cascades climb the scale.
    for index, note in enumerate((72, 76, 79, 84, 88)):
        t = seconds(.34)
        bubble = np.sin(2 * np.pi * np.cumsum(280 + 190 * index * .3 + 900 * np.minimum(t * 9, 1)) / RATE) * np.exp(-34 * t)
        sound = .55 * bubble
        for late, extra in ((0, 0), (.05, 7)):
            tone = mallet(note + extra, .34 - late)
            sound[len(sound) - len(tone):] += .6 * tone
        save(f"monster-match-{index + 1}", soften(sound), .5)
    t = seconds(.13)
    save("monster-swap", soften(np.sin(2 * np.pi * np.cumsum(420 + 2600 * t) / RATE) * np.sin(np.pi * t / .13) ** 2), .3)
    t = seconds(.3)
    nope = np.sin(2 * np.pi * np.cumsum(250 - 330 * t + 26 * np.sin(2 * np.pi * 15 * t)) / RATE)
    save("monster-nope", soften((nope + .3 * nope ** 3) * np.exp(-7 * t)), .42)
    win = np.zeros(int(1.7 * RATE))
    for at, note in ((0, 72), (.11, 76), (.22, 79), (.33, 84), (.52, 79), (.64, 84), (.64, 88), (.64, 91)):
        tone = mallet(note, 1.)
        win[int(at * RATE):int(at * RATE) + len(tone)] += tone
    save("monster-win", soften(win), .6)
    lose = np.zeros(int(1.4 * RATE))
    for at, note, length in ((0, 67, .24), (.26, 66, .24), (.52, 65, .24), (.78, 64, .55)):
        tone = whistle(note - 5, length) + .4 * mallet(note - 17, length)
        lose[int(at * RATE):int(at * RATE) + len(tone)] += tone
    save("monster-lose", soften(lose), .42)


music()
effects()
