"""Cut a piece of music into a loop. It needs numpy and ffmpeg.

    python loops.py SONG.mp3 OUT.wav BPM [SHORTEST LONGEST] [LEVEL]

It compares every pair of places that are whole bars of four beats apart and
takes the two that sound most alike. The lengths are seconds and the level is dB.
"""
import subprocess
import sys
import wave

import numpy as np

RATE, HOP = 32000, 640


def decoded(path):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-f", "s16le", "-ac", "2", "-ar", str(RATE), "-"], check=True, capture_output=True).stdout
    return np.frombuffer(raw, "<i2").reshape(-1, 2) / 32768


def heard(sound):
    """How loud each of 48 pitch bands is in every 20 ms."""
    mono, window = sound.mean(1), np.hanning(2048)
    frames = np.stack([mono[i:i + 2048] for i in range(0, len(mono) - 2048, HOP)]) * window
    power = np.abs(np.fft.rfft(frames)) ** 2
    edges = np.geomspace(4, 1024, 49).astype(int)
    bands = np.stack([power[:, a:max(b, a + 1)].sum(1) for a, b in zip(edges, edges[1:])], 1)
    bands = np.log(bands + 1e-4)
    bands -= bands.mean(0)
    return bands / np.linalg.norm(bands, axis=1, keepdims=True).clip(1e-6)


def loop(sound, bpm, shortest=30, longest=50):
    bands, bar, best = heard(sound), 240 / bpm, (-1,)
    span = int(4 * RATE / HOP)  # compare four seconds
    for bars in range(int(np.ceil(shortest / bar)), int(longest / bar) + 1):
        for nudge in range(-2, 3):
            gap = round(bars * bar * RATE / HOP) + nudge
            alike = (bands[:-gap] * bands[gap:]).sum(1)
            score = np.convolve(alike, np.ones(span) / span, "valid")
            first = 2 * RATE // HOP
            if len(score) <= first + 8 * RATE // HOP:
                continue
            at = first + int(score[first:-3 * RATE // HOP].argmax())
            best = max(best, (float(score[at]), (at + span // 2) * HOP, gap * HOP))
    score, start, gap = best
    # Shift the end by samples until the two waves lie on each other.
    here = sound[start:start + RATE // 2].mean(1)
    there = sound[start + gap - HOP * 2:start + gap + RATE // 2 + HOP * 2].mean(1)
    gap += int(np.correlate(there, here, "valid").argmax()) - HOP * 2
    return score, start, gap


def cut(sound, start, gap, fade=.06, level=-18.5):
    out, n = sound[start:start + gap].copy(), int(fade * RATE)
    share = np.linspace(0, 1, n)[:, None]
    out[-n:] = out[-n:] * (1 - share) + sound[start - n:start] * share
    # Begin the same loop, within 20 ms, where the wave is flattest.
    steps = np.abs(np.diff(out[:RATE // 50 + 1], axis=0)).max(1)
    out = np.roll(out, -1 - int(steps.argmin()), axis=0)
    out *= 10 ** (level / 20) / np.sqrt((out ** 2).mean())
    peak = np.abs(out).max()
    return out * min(1, .97 / peak)


def save(sound, path):
    with wave.open(path, "wb") as out:
        out.setnchannels(2)
        out.setsampwidth(2)
        out.setframerate(RATE)
        out.writeframes((sound * 32767).round().astype("<i2").tobytes())


if __name__ == "__main__":
    song, path, bpm, *rest = sys.argv[1:]
    rest = [float(v) for v in rest]
    piece = decoded(song)
    score, start, gap = loop(piece, float(bpm), *rest[:2])
    save(cut(piece, start, gap, level=rest[2] if len(rest) > 2 else -18.5), path)
    print(f"{score:.3f} alike, from {start / RATE:.2f} s, {gap / RATE:.2f} s long")
