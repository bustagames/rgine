"""Cut the shared recordings of the gallery to the sounds that the games play.

    python sounds.py DOWNLOADS [NAME ...]

DOWNLOADS holds one folder per pack, named like the end of its page address on
opengameart.org, with the unpacked files. The notes of the bells, harp, marimba and flute come from
https://github.com/sgossner/VSCO-2-CE, and their folder is vsco-2-ce. sounds.md says what
each sound is for, credits.toml names the authors. It needs numpy, scipy and ffmpeg.

A sound is one or more pieces of a recording. Each piece starts and ends in
silence or is faded there, and everything below the hum of the sound is removed,
so that no piece adds a thump, a click or a noise of its own.
"""
from pathlib import Path
import subprocess
import sys
import wave

import numpy as np
from scipy.signal import butter, sosfiltfilt

RATE = 32000
GAME = Path(__file__).resolve().parents[2]


def piece(file, start=0, end=None, *, gain=0, at=0, speed=1, low=45, high=None, rise=.002, fall=.03, bend=None, drive=0):
    """gain in dB, at in seconds. low and high are the band to keep in Hz.

    bend repeats the piece without a gap and plays it at a changing speed: it lists (second, speed, gain in dB).
    drive adds overtones, for a motor that is only a hum.
    """
    return dict(bend=bend, drive=drive, file=file, start=start, end=end, gain=gain, at=at, speed=speed, low=low, high=high, rise=rise, fall=fall)


FANTASY, LIBRARY = "fantasy-sound-effects-tinysized-sfx", "fantasy-accessory-sfx-library"
WOOD, HUNDRED = "100-cc0-metal-and-wood-sfx", "100-cc0-sfx"
BREAK, BANG, WATER, RPG = "75-cc0-breaking-falling-hit-sfx", "25-cc0-bang-firework-sfx", "40-cc0-water-splash-slime-sfx", "80-cc0-rpg-sfx"
KENNEY, CLICKS, JINGLES, SPACE = "50-rpg-sound-effects", "51-ui-sound-effects-buttons-switches-and-clicks", "85-short-music-jingles", "sci-fi-sounds"
VARIOUS, STEPS = "various-sound-effects-0", "fantozzis-footsteps-grasssand-stone"
WESTERN, GRASS = "superpowers-assets-sound-effects/western-fps-2d", "footsteps-on-different-surfaces/grass"
BIRDS = "ambient-bird-sounds/birds-isaiah658_0.ogg"
SWISHES, MOTOR = "battle-sound-effects", "racing-car-engine-sound-loops/loop_3_0.wav"


def cork(take):
    return [piece(f"{LIBRARY}/bottle-clay-uncork-03.wav", .1, .26, low=70, fall=.06),
            piece(f"{LIBRARY}/bottle-clay-uncork-01.wav", .035, .2, low=70, fall=.06)][take]


def bell(note, at, gain=0, speed=1, fall=.5, end=1.2):
    return piece(f"vsco-2-ce/glock_medium_{note}.wav", 0, end, at=at, gain=gain, speed=speed, low=200, fall=fall)


def harp(note, at, gain=0, speed=1):
    return piece(f"vsco-2-ce/KSHarp_{note}_mf.wav", 0, .8, at=at, gain=gain, speed=speed, low=90, fall=.35)


def ratchet(at, gain):
    return piece(f"{CLICKS}/switch34.wav", .08, .14, at=at, gain=gain, low=300, speed=1.3, fall=.02)


def recorded(notes, file, note, at, gain, end, **more):
    """A note of an instrument, from the recording that is closest. 60 is the middle C."""
    near = min(notes, key=lambda have: abs(have - note))
    speed = 2 ** ((note - near) / 12)
    return piece(f"vsco-2-ce/{file.format(notes[near])}", 0, end * speed, at=at, gain=gain, speed=speed, **more)


def marimba(note, at, gain=0, end=.8, fall=.3):
    notes = {48: "C2", 55: "G2", 59: "B2", 65: "F3", 72: "C4", 79: "G4", 83: "B4", 89: "F5", 96: "C6"}
    return recorded(notes, "Marimba_hit_Outrigger_{}_loud_01.wav", note, at, gain, end, low=100 if note < 70 else 250, fall=fall)


def flute(note, at, end):
    return recorded({60: "C3", 64: "E3"}, "LDFlute_susvib_{}_v1_1.wav", note, at, 0, end, low=180, high=700, rise=.03, fall=.07)


def match(note):
    """A bubble pops over two marimba notes."""
    return [piece("pop-sounds/pop5.ogg", low=250, gain=-5, speed=2 ** ((note - 76) / 24), fall=.03), marimba(note, 0, end=.34, fall=.2),
            marimba(note + 7, .05, end=.3, fall=.2)]


def flaps(count):
    """One wing beat, repeated slower and softer."""
    at, out = 0, []
    for i in range(count):
        out.append(piece("large-wings-flap/wings_flap_large.flac", .02, .17, at=at, gain=(-12, -5)[i] if i < 2 else 2.2 - 2.2 * i, speed=2.6, low=350, high=2600, rise=.012, fall=.035))
        at += 1 / (15 - 4 * at)
    return out


# Two half steps up, to play a G major chord with the notes of the harp that were recorded.
WHOLE = 2 ** (2 / 12)


# Folder and name, then the loudness in dB and the pieces.
SOUNDS = {
    "menu/menu-back": (-29, [piece(f"{LIBRARY}/wood-bowl-drop-wood-spoon-03.wav")]),
    "menu/menu-tick": (-30, [piece(f"{CLICKS}/switch28.wav", .03, .15)]),
    "shared/count-in": (-25, [piece(f"{CLICKS}/switch27.wav", .07, .2)]),
    "shared/turn": (-24, [ratchet(i * .03, i * .8 - 6) for i in range(5)] + [piece("mechanical-sounds/mechanical1.wav", .22, .5, at=.12, low=90, fall=.1)]),
    "shared/pop": (-30, [piece(f"{LIBRARY}/wood-bowl-drop-wood-spoon-06.wav", .05, .13, low=150, speed=1.1, fall=.04),
                         piece(f"{LIBRARY}/wood-bowl-drop-wood-spoon-06.wav", .05, .16, at=.08, gain=-3, low=150, speed=1.25, fall=.06)]),
    "shared/oops": (-22, [piece(f"{WOOD}/wood_slam_04.ogg"), piece(f"{WOOD}/wood_slam_04.ogg", at=.24, gain=-4, speed=.85)]),
    "shared/wood": (-20, [piece(f"{WOOD}/wood_misc_04.ogg")]),
    "shared/coin": (-22, [piece("12-coin-sound-effects/coin.5.ogg", .1, .32, low=700, gain=-7, fall=.1), bell("C7", .012, fall=.3, end=.5)]),
    "shared/light": (-21, [bell("G5", 0, gain=-3), bell("C6", .17, fall=.7)]),
    "shared/lap": (-30, [piece(f"{HUNDRED}/bell_01.ogg", low=300, fall=.25)]),
    "shared/key-ring": (-28, [piece(f"{LIBRARY}/keys-rattle-03.wav", low=200, fall=.1)]),
    "shared/clear": (-22, [harp("G3", 0), harp("B3", .075), harp("D4", .15), harp("F4", .225, speed=WHOLE), harp("A4", .3, speed=WHOLE),
                          harp("C5", .375, speed=WHOLE), harp("E5", .45, speed=2 ** (3 / 12)), bell("G5", .45, gain=-9)]),
    "sunwake/awaken": (-22, [piece(f"{JINGLES}/jingles_STEEL02.ogg", low=60, fall=.2)]),
    "sunwake/chime": (-21, [bell("C5", 0, gain=-3), bell("C5", .16, gain=-3, speed=2 ** (4 / 12)), bell("G5", .32, gain=-2), bell("C6", .48, fall=.8)]),
    "shared/hop": (-33, [piece(f"{GRASS}/7.ogg", low=110, high=6000, fall=.12)]),
    "shared/boing": (-24, [piece("cute-cartoon-jump-sound-effect/qubodup-cfork-ccby3-jump.flac", low=80, fall=.05)]),
    "shared/grass-a": (-29, [piece(f"{GRASS}/0.ogg", low=130, fall=.12), piece("20-rustles-dry-leaves/rustle05.flac", .05, .5, at=.05, gain=-13, low=1000, fall=.3)]),
    "shared/grass-b": (-28, [piece(f"{GRASS}/2.ogg", low=130, fall=.12), piece("20-rustles-dry-leaves/rustle15.flac", .05, .5, at=.05, gain=-13, low=1000, fall=.3)]),
    "shared/grass-c": (-30, [piece(f"{GRASS}/4.ogg", low=130, fall=.12), piece("20-rustles-dry-leaves/rustle16.flac", .05, .5, at=.05, gain=-13, low=1000, fall=.3)]),
    "shared/march": (-26, [piece(f"{STEPS}/Fantozzi-StoneL1.flac", low=70), piece(f"{STEPS}/Fantozzi-StoneR1.flac", at=.27, low=70)]),
    "shared/splat": (-23, [piece(f"{WATER}/slime_07.ogg", low=80)]),
    "shared/splash": (-25, [piece(f"{WATER}/splash_02.ogg", low=80, fall=.12)]),
    "shared/water": (-30, [piece("water-flowing-sound/water_0.ogg", 6, 7.25, low=250, rise=.12, fall=.45)]),
    "pocket-orchard/water-short": (-35, [piece("water-flowing-sound/water_0.ogg", 9, 9.95, low=250, rise=.08, fall=.4)]),
    "shared/caw": (-20, [piece("crow-caw/crow_caw.wav", low=250, fall=.04)]),
    "shared/door": (-16, [piece("old-elevator-door/old_elevator_door.mp3", 1.9, 3.75, low=60, rise=.12, fall=.35, speed=1.35)]),
    "shared/crate-slide": (-23, [piece(f"{FANTASY}/drawer-close-01.wav", low=70, fall=.08)]),
    "shared/shatter": (-19, [piece(f"{BREAK}/bfh1_glass_breaking_01.ogg", low=150, fall=.1)]),
    "shared/crumble": (-20, [piece(f"{BREAK}/bfh1_rock_falling_03.ogg", low=80, fall=.12)]),
    "shared/boom": (-24, [piece("chunky-explosion/Chunky Explosion.mp3", 0, 1.9, low=40, fall=1), piece("battle-at-sea/cannon_fire_1.ogg", 0, 1.2, gain=-2, low=40, fall=.5)]),
    "shared/blast": (-18, [piece(f"{WESTERN}/gun-3.ogg", 0, .7, low=50, gain=-3, fall=.3), piece("battle-at-sea/cannon_fire_1.ogg", 0, .8, low=45, fall=.4)]),
    "shared/crossbow": (-20, [piece("crossbow-sounds/crossbow_dryshot.flac", low=90, speed=.85, fall=.08)]),
    "shared/throw": (-22, [piece(f"{WESTERN}/woosh-3.ogg", low=120, fall=.08)]),
    "shared/zap": (-19, [piece(f"{SPACE}/laserLarge_001.ogg", low=50, fall=.12)]),
    "shared/swing": (-22, [piece(f"{SWISHES}/swish_4.wav", low=120, fall=.08)]),
    "shared/spin": (-22, [piece(f"{SWISHES}/swish_4.wav", low=100, speed=.6, fall=.15), piece(f"{SWISHES}/swish_4.wav", at=.13, gain=-2, low=100, speed=.8, fall=.12)]),
    "shared/race-start": (-19, [piece("car-engine-start-01/generic_car_startengine.wav", .52, 1.02, low=90, gain=-4, fall=.06),
                               piece(MOTOR, low=60, at=.4, drive=9, high=6000, rise=.05, fall=.25,
                                     bend=[(0, 1.3, -14), (.12, 2.2, -4), (.35, 3.6, 0), (.6, 3, -3), (1, 2.2, -9), (1.3, 1.9, -16)])]),
    "shared/rev": (-21, [piece(MOTOR, low=60, drive=9, high=6000, rise=.05, fall=.3,
                        bend=[(0, 1.5, -10), (.2, 2.4, -4), (.45, 3.8, 0), (.75, 3, -3), (1.2, 2.2, -8), (1.75, 1.6, -16)])]),
    "shared/skid": (-18, [piece("car-tire-squeal-skid-loop/tires_squal_loop.wav", .3, 2.2, low=250, rise=.04, fall=.6,
                          bend=[(0, .95, -2), (.2, 1.05, 0), (.8, 1, 0), (1.45, .88, -6)])]),
    "shared/suspension": (-26, [piece(f"{WOOD}/wood_slam_03.ogg", low=50, fall=.1), piece(f"{BREAK}/bfh1_rock_falling_01.ogg", at=.06, gain=-5, low=150, fall=.15)]),
    "pocket-orchard/orchard-pick-a": (-27, [piece("20-rustles-dry-leaves/rustle05.flac", low=120, fall=.12)]),
    "pocket-orchard/orchard-pick-b": (-31, [piece("20-rustles-dry-leaves/rustle15.flac", low=120, fall=.12)]),
    "pocket-orchard/orchard-pick-c": (-28, [piece("20-rustles-dry-leaves/rustle16.flac", low=120, fall=.12)]),
    "pocket-orchard/plant-seed": (-32, [piece(f"{FANTASY}/soil-steps-01.wav", .15, 1.1, low=70, fall=.06)]),
    "pocket-orchard/sale": (-25, [piece(f"{KENNEY}/handleCoins.ogg", low=150, fall=.05)]),
    "lantern-isles/wick-one": (-24, [piece(f"{RPG}/spell_fire_06.ogg", gain=-6, low=120, fall=.2), piece("4-metal-dingsrings/ding.4.ogg", at=.12, low=250, speed=.84, fall=.2)]),
    "lantern-isles/wick-two": (-24, [piece(f"{RPG}/spell_fire_06.ogg", gain=-6, low=120, fall=.2), piece("4-metal-dingsrings/ding.4.ogg", at=.12, low=250, fall=.2)]),
    "lantern-isles/wick-three": (-24, [piece(f"{RPG}/spell_fire_06.ogg", gain=-6, low=120, fall=.2), piece("4-metal-dingsrings/ding.4.ogg", at=.12, low=250, speed=1.19, fall=.2)]),
    "ember-depths/revolver-a": (-16, [piece(f"{WESTERN}/gun-1.ogg", 0, .62, low=60, fall=.3)]),
    "ember-depths/revolver-b": (-16, [piece(f"{WESTERN}/gun-2.ogg", 0, .62, low=60, fall=.3)]),
    "ember-depths/bullet-hit": (-19, [piece(f"{WESTERN}/impact-2.ogg", low=80, fall=.08)]),
    "ember-depths/hand-cannon": (-17, [piece("battle-at-sea/cannon_fire_1.ogg", 0, 1.1, low=45, fall=.6), piece(f"{RPG}/spell_fire_06.ogg", at=.06, gain=-7, low=120, fall=.3)]),
    "ember-depths/lift": (-17, [piece(f"{VARIOUS}/powered_door.wav", low=60, rise=.03, fall=.3)]),
    "target-run/range-miss-a": (-27, [cork(0)]),
    "target-run/range-miss-b": (-32, [cork(1)]),
    "target-run/range-hit-a": (-27, [cork(0), piece(f"{KENNEY}/bookPlace1.ogg", at=.06, gain=2, low=70)]),
    "target-run/range-hit-b": (-27, [cork(1), piece(f"{KENNEY}/bookPlace2.ogg", at=.06, gain=2, low=70)]),
    "target-run/range-board-a": (-20, [cork(0), piece(f"{WOOD}/wood_misc_04.ogg", at=.06, gain=2, low=70)]),
    "target-run/range-board-b": (-22, [cork(1), piece(f"{WOOD}/wood_misc_03.ogg", at=.06, gain=2, low=70)]),
    "target-run/range-bell": (-27, [cork(0), piece(f"{HUNDRED}/bell_02.ogg", at=.06, low=300, fall=.15)]),
    "target-run/range-owl": (-29, [cork(1), piece(f"{VARIOUS}/snd_batwings.wav", at=.12, low=120, fall=.1)]),
    "verdant-walk/bird-warbler": (-12, [piece(f"{BIRDS}", 6.72, 8.2, low=2000, speed=1.3, rise=.01, fall=.12)]),
    "verdant-walk/bird-tit": (-11, [piece("bird-chirping-sounds/birdchirping071414.wav", .68, 1.4, low=1800, speed=.82, rise=.01, fall=.15),
                                    piece("bird-chirping-sounds/birdchirping071414.wav", 1.95, 2.8, at=.85, low=1800, speed=.82, rise=.01, fall=.15)]),
    "verdant-walk/bird-thrush": (-11, [piece(f"{BIRDS}", 9.92, 11.3, low=1300, speed=1.1, rise=.01, fall=.1)]),
    "verdant-walk/bird-alarm": (-24, [piece(f"{BIRDS}", 15.92, 16.1, at=.13 * i, gain=-i, low=1300, speed=1.6 - .02 * i, rise=.005, fall=.03) for i in range(5)]),
    "verdant-walk/bird-wings": (-31, flaps(11)),
    "verdant-walk/shore-lap": (-18, [piece("sea-and-river-wave-sounds/VistulaShort_0.mp3", 93.7, 96.1, low=200, high=2500, rise=1, fall=1.1)]),
    "monster-match/monster-match-1": (-16, match(72)),
    "monster-match/monster-match-2": (-15, match(76)),
    "monster-match/monster-match-3": (-15, match(79)),
    "monster-match/monster-match-4": (-14, match(84)),
    "monster-match/monster-match-5": (-13, match(88)),
    "monster-match/monster-swap": (-17, [piece("pop-sounds/pop5.ogg", 0, .1, low=200, speed=.62, rise=.03, fall=.05)]),
    "monster-match/monster-nope": (-21, [piece("vsco-2-ce/LDFlute_susvib_C3_v1_1.wav", 1, 2, low=120, high=900, rise=.005, fall=.12,
                                                bend=[(i * .0167, (.96 - .02 * i) * (1 + .1 * (0, 1, 0, -1)[i % 4]), -.8 * i) for i in range(19)])]),
    "monster-match/monster-win": (-15, [marimba(note, at, end=1) for at, note in
                                         ((0, 72), (.11, 76), (.22, 79), (.33, 84), (.52, 79), (.64, 84), (.64, 88), (.64, 91))]),
    "monster-match/monster-lose": (-20, [part for at, note, end in ((0, 62, .25), (.26, 61, .25), (.52, 60, .25), (.78, 59, .6))
                                          for part in (flute(note, at, end), marimba(note - 12, at, -6, end))]),
    "parallel-parking/parking-crash": (-20, [piece("crash-collision/qubodup-crash.ogg", low=60, fall=.1), piece(f"{WOOD}/metal_slam_01.ogg", at=.01, low=50, speed=.75, fall=.15),
                                              piece(f"{WOOD}/metal_slam_01.ogg", gain=1, low=40, high=160, speed=.5, fall=.4),
                                              piece(f"{BREAK}/bfh1_metal_falling_02.ogg", at=.06, gain=-7, low=150, fall=.2),
                                              piece(f"{BREAK}/bfh1_glass_falling_02.ogg", at=.14, gain=-4, low=800, fall=.2),
                                              piece(f"{BREAK}/bfh1_glass_falling_03.ogg", at=.55, gain=-8, low=800, fall=.2)]),
}


def found(downloads, file):
    # The folder before the name tells apart files with the same name.
    pack, *folder, name = file.split("/")
    paths = [path for path in sorted((downloads / pack).rglob(name)) if folder == [path.parent.name][:len(folder)] and "__MACOSX" not in path.parts]
    if not paths:
        raise SystemExit(f"{file} is missing. Unpack the files of {pack} into {downloads / pack}")
    return paths[0]


def decoded(path, rate):
    """The mean of the channels, resampled by ffmpeg."""
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-af", f"aresample={rate}:filter_size=64", "-f", "f32le", "-ac", "2", "-"],
                         check=True, capture_output=True).stdout
    return np.frombuffer(raw, "<f4").reshape(-1, 2).mean(1).astype(float)


def cut(downloads, spec):
    rate = round(RATE / spec["speed"])  # A slower rate, played at RATE, is higher and shorter.
    sound = decoded(found(downloads, spec["file"]), rate)
    # Filter the whole recording first, so that the filter has settled where the piece starts.
    band = butter(4, spec["low"], "highpass", fs=RATE, output="sos")
    sound = sosfiltfilt(band, np.pad(sound, RATE // 4))[RATE // 4:-(RATE // 4)]
    if spec["high"]:
        sound = sosfiltfilt(butter(2, spec["high"], fs=RATE, output="sos"), sound)
    sound = sound[round(spec["start"] * rate):None if spec["end"] is None else round(spec["end"] * rate)]
    if spec["drive"]:
        sound = np.tanh(sound / np.abs(sound).max() * spec["drive"] + .6)
        sound = sosfiltfilt(butter(2, spec["low"], "highpass", fs=RATE, output="sos"), sound - sound.mean())
    if spec["bend"]:
        # Blend the end into the start, so that the repeats leave no click.
        n = min(RATE // 12, len(sound) // 4)
        ramp = np.sin(np.pi / 2 * np.arange(n) / n)
        sound[:n] = sound[:n] * ramp + sound[-n:] * ramp[::-1]
        sound = sound[:-n]
        when, speed, gain = np.array(spec["bend"], float).T
        clock = np.arange(round(when[-1] * RATE)) / RATE
        sound = np.interp(np.cumsum(np.interp(clock, when, speed)) % len(sound), np.arange(len(sound)), sound)
        sound = sound * 10 ** (np.interp(clock, when, gain) / 20)
    # Leave out what is more than 50 dB below the peak on both ends.
    loud = np.flatnonzero(np.abs(sound) > np.abs(sound).max() * 10 ** (-50 / 20))
    sound = sound[max(0, loud[0] - round(spec["rise"] * RATE)):loud[-1] + 1].copy()
    for size, part in ((round(spec["rise"] * RATE), slice(None)), (min(round(spec["fall"] * RATE), len(sound) // 2), slice(None, None, -1))):
        ramp = (1 - np.cos(np.pi * np.arange(size) / size)) / 2
        sound[part][:size] *= ramp
    return sound / np.abs(sound).max() * 10 ** (spec["gain"] / 20)


def mixed(downloads, pieces):
    parts = [(round(spec["at"] * RATE), cut(downloads, spec)) for spec in pieces]
    out = np.zeros(max(at + len(part) for at, part in parts))
    for at, part in parts:
        out[at:at + len(part)] += part
    return out


def loudness(sound):
    """The loudest 60 ms in dB, weighted like the ear (curve A)."""
    size = max(len(sound), RATE // 4)
    f2 = np.fft.rfftfreq(size, 1 / RATE) ** 2
    weight = 1.2589 * 12194 ** 2 * f2 ** 2 / ((f2 + 20.6 ** 2) * np.sqrt((f2 + 107.7 ** 2) * (f2 + 737.9 ** 2)) * (f2 + 12194 ** 2))
    heard = np.fft.irfft(np.fft.rfft(sound, size) * weight, size)
    power = np.convolve(heard ** 2, np.ones(1920) / 1920, "same")
    return 10 * np.log10(power.max() + 1e-12)


def save(path, sound):
    with wave.open(str(path), "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(RATE)
        out.writeframes((sound * 32767).round().astype("<i2").tobytes())


def main(downloads, *names):
    for name, (level, pieces) in SOUNDS.items():
        if names and name.split("/")[1] not in names:
            continue
        sound = mixed(downloads, pieces)
        sound *= min(10 ** ((level - loudness(sound)) / 20), .89 / np.abs(sound).max())
        folder, file = name.split("/")
        save(GAME / folder / "assets/audio" / f"{file}.wav", sound)
        print(f"{name:28} {len(sound) / RATE:5.2f} s {loudness(sound):6.1f} dB")


def engine(downloads, step, level):
    """0.8 seconds of a car motor. Parallel Parking starts one every 0.4 seconds, from slow (0) to fast (8).

    The turns of the motor fill 0.4 seconds exactly, so a cue fades into the next one without a beat.
    """
    motor, period = decoded(found(downloads, "racing-car-engine-sound-loops/loop_0.wav"), RATE), RATE * 2 // 5
    turns, turn = 9 + 2 * step, RATE / 21.4
    count = turns if turns < 14 else (turns + 1) // 2  # The recording has 18 turns, so the faster cues play some of them twice.
    # The place and the length where the end fits the start best.
    n = round(turn)
    first, size = max(((a, size) for a in range(n, len(motor) - round(count * turn * 1.02) - n, 97) for size in range(round(count * turn * .98), round(count * turn * 1.02), 9)),
                      key=lambda at: np.corrcoef(motor[at[0] - n:at[0] + n], motor[at[0] + at[1] - n:at[0] + at[1] + n])[0, 1])
    loop, share = motor[first:first + size].copy(), np.linspace(0, 1, n)
    loop[-n:] = loop[-n:] * (1 - share) + motor[first - n:first] * share
    loop = np.tile(loop, 1 if count == turns else 2)
    loop = np.interp(np.arange(period) * len(loop) / period, np.arange(len(loop) + 1), np.append(loop, loop[0]))
    # The recording is mostly a hum. Drive brings out the overtones of the motor.
    loop = np.tanh(loop / np.abs(loop).max() * 6 + .5)
    pitch = np.fft.rfftfreq(period, 1 / RATE)
    loop = np.fft.irfft(np.fft.rfft(loop) * pitch ** 2 / (pitch ** 2 + 80 ** 2) / np.sqrt(1 + (pitch / 1100) ** 4), period)
    sound = np.tile(loop, 2) * np.sin(np.linspace(0, np.pi, 2 * period, endpoint=False)) ** 2
    save(GAME / f"parallel-parking/assets/audio/parking-engine-{step}.wav", sound * 10 ** ((level - loudness(sound)) / 20))


def repeated(sound, name, level):
    """Verdant Reach starts these again half a second before they end, so both ends fade with equal power."""
    ramp = np.sin(np.linspace(0, np.pi / 2, RATE // 2))
    sound[:len(ramp)] *= ramp
    sound[-len(ramp):] *= ramp[::-1]
    save(GAME / f"verdant-walk/assets/audio/{name}.wav", sound * 10 ** ((level - loudness(sound)) / 20))


def falls(downloads):
    """Four plain seconds of a waterfall, with more of its own low roar for the height of the drop."""
    file = "nhfea-sound/as_r_waterfall.wav"
    near, roar = cut(downloads, piece(file, 3.5, 7.6, low=40, rise=.01, fall=.01)), cut(downloads, piece(file, 6.9, 11, low=70, high=300, rise=.01, fall=.01))
    near, roar = near[1000:1000 + 4 * RATE], roar[1000:1000 + 4 * RATE]
    repeated(near / near.std() + .55 * roar / roar.std(), "falls-loop", -18)


def bees(downloads):
    """A hive from one bee, heard ten times at other pitches, coming and going."""
    clock, total = np.arange(2 * RATE) / RATE, 0
    for i in range(10):
        bee = cut(downloads, piece("single-bee-sound/bee.wav", .11 * i, .11 * i + 1.4, low=150, high=3000, rise=.01, fall=.01,
                                   bend=[(0, .76 + .027 * i, 0), (2.1, .76 + .027 * i, 0)]))
        total = total + bee[1000:1000 + len(clock)] * (.6 + .4 * np.sin(2 * np.pi * (.3 + .06 * i) * clock + 2.4 * i))
    repeated(total, "bees-loop", -21)


if __name__ == "__main__":
    main(Path(sys.argv[1]), *sys.argv[2:])
    wanted = sys.argv[2:]
    for step, level in enumerate((-41, -39, -36, -34, -32, -31, -29, -29, -27)):
        if not wanted or "parking-engine" in wanted:
            engine(Path(sys.argv[1]), step, level)
    for name, make in (("falls-loop", falls), ("bees-loop", bees)):
        if not wanted or name in wanted:
            make(Path(sys.argv[1]))
