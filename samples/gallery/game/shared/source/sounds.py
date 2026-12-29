"""Cut the shared recordings of the gallery to the sounds that the games play.

    python sounds.py DOWNLOADS [NAME ...]

DOWNLOADS holds one folder per pack, named like the end of its page address on
opengameart.org, with the unpacked files. Every pack is CC0. sounds.md says what
each sound is for and credits.toml names the authors. It needs numpy, scipy and ffmpeg.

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


def piece(file, start=0, end=None, *, gain=0, at=0, speed=1, low=45, high=None, rise=.002, fall=.03, glide=None):
    """gain in dB, at in seconds. low and high are the band to keep in Hz. glide is the speed at the end."""
    return dict(glide=glide, file=file, start=start, end=end, gain=gain, at=at, speed=speed, low=low, high=high, rise=rise, fall=fall)


FANTASY, LIBRARY = "fantasy-sound-effects-tinysized-sfx", "fantasy-accessory-sfx-library"
WOOD, HUNDRED = "100-cc0-metal-and-wood-sfx", "100-cc0-sfx"
BREAK, BANG, WATER, RPG = "75-cc0-breaking-falling-hit-sfx", "25-cc0-bang-firework-sfx", "40-cc0-water-splash-slime-sfx", "80-cc0-rpg-sfx"
KENNEY, CLICKS, JINGLES, SPACE = "50-rpg-sound-effects", "51-ui-sound-effects-buttons-switches-and-clicks", "85-short-music-jingles", "sci-fi-sounds"
VARIOUS, STEPS = "various-sound-effects-0", "fantozzis-footsteps-grasssand-stone"


def cork(take):
    return [piece(f"{LIBRARY}/bottle-clay-uncork-03.wav", .1, .26, low=70, fall=.06),
            piece(f"{LIBRARY}/bottle-clay-uncork-01.wav", .035, .2, low=70, fall=.06)][take]


# Folder and name, then the loudness in dB and the pieces.
SOUNDS = {
    "menu/menu-back": (-29, [piece(f"{LIBRARY}/wood-bowl-drop-wood-spoon-03.wav")]),
    "menu/menu-tick": (-30, [piece(f"{CLICKS}/switch28.wav", .03, .15)]),
    "shared/count-in": (-25, [piece(f"{CLICKS}/switch27.wav", .07, .2)]),
    "shared/turn": (-24, [piece(f"{LIBRARY}/keyhole-lockbox-unlock-02.wav", .22, .66)]),
    "shared/pop": (-30, [piece(f"{LIBRARY}/wood-bowl-drop-wood-spoon-06.wav", .05)]),
    "shared/oops": (-22, [piece(f"{WOOD}/wood_slam_04.ogg"), piece(f"{WOOD}/wood_slam_04.ogg", at=.24, gain=-4, speed=.85)]),
    "shared/wood": (-20, [piece(f"{WOOD}/wood_misc_04.ogg")]),
    "shared/coin": (-22, [piece("rpg-sound-pack/coin3.wav", low=200)]),
    "shared/light": (-21, [piece("4-metal-dingsrings/ding.3.ogg", .13, 1.45, low=200, fall=.4)]),
    "shared/lap": (-30, [piece(f"{HUNDRED}/bell_01.ogg", low=300, fall=.25)]),
    "shared/key-ring": (-28, [piece(f"{LIBRARY}/keys-rattle-03.wav", low=200, fall=.1)]),
    "shared/clear": (-22, [piece(f"{JINGLES}/jingles_STEEL05.ogg", low=60, fall=.15)]),
    "sunwake/awaken": (-22, [piece(f"{JINGLES}/jingles_STEEL02.ogg", low=60, fall=.2)]),
    "sunwake/chime": (-21, [piece(f"{JINGLES}/jingles_STEEL07.ogg", low=60, speed=1.5, fall=.2)]),
    "shared/hop": (-35, [piece(f"{KENNEY}/cloth1.ogg", low=60)]),
    "shared/boing": (-24, [piece(f"{HUNDRED}/spring_09.ogg", low=80)]),
    "shared/grass-a": (-29, [piece(f"{STEPS}/Fantozzi-SandL1.flac", low=70, high=5000, fall=.06)]),
    "shared/grass-b": (-28, [piece(f"{STEPS}/Fantozzi-SandR1.flac", low=70, high=5000, fall=.06)]),
    "shared/grass-c": (-30, [piece(f"{STEPS}/Fantozzi-SandL2.flac", low=70, high=5000, fall=.06)]),
    "shared/march": (-26, [piece(f"{STEPS}/Fantozzi-StoneL1.flac", low=70), piece(f"{STEPS}/Fantozzi-StoneR1.flac", at=.27, low=70)]),
    "shared/splat": (-23, [piece(f"{WATER}/slime_07.ogg", low=80)]),
    "shared/splash": (-25, [piece(f"{WATER}/splash_02.ogg", low=80, fall=.12)]),
    "shared/water": (-30, [piece("30-cc0-sfx-loops/water_flowing.ogg", .1, 1.3, low=200, rise=.09, fall=.4)]),
    "pocket-orchard/water-short": (-35, [piece("30-cc0-sfx-loops/water_flowing.ogg", .8, 1.75, low=250, rise=.07, fall=.35, speed=1.12)]),
    "shared/caw": (-20, [piece("crow-caw/crow_caw.wav", low=250, fall=.04)]),
    "shared/door": (-16, [piece("old-elevator-door/old_elevator_door.mp3", 1.9, 3.75, low=60, rise=.12, fall=.35, speed=1.35)]),
    "shared/crate-slide": (-23, [piece(f"{FANTASY}/drawer-close-01.wav", low=70, fall=.08)]),
    "shared/shatter": (-19, [piece(f"{BREAK}/bfh1_glass_breaking_01.ogg", low=150, fall=.1)]),
    "shared/crumble": (-20, [piece(f"{BREAK}/bfh1_rock_falling_03.ogg", low=80, fall=.12)]),
    "shared/boom": (-26, [piece(f"{SPACE}/explosionCrunch_002.ogg", low=40, fall=.35)]),
    "shared/blast": (-18, [piece(f"{BANG}/cannon_03.ogg", low=50, fall=.1)]),
    "shared/shot": (-19, [piece(f"{BANG}/shot_01.ogg", low=90, fall=.08)]),
    "shared/zap": (-19, [piece(f"{SPACE}/laserLarge_001.ogg", low=50, fall=.12)]),
    "shared/swing": (-22, [piece("air-whoosh/whoosh2_0.wav", .8, 1.87, low=150, speed=2.6, rise=.05, fall=.12)]),
    "shared/spin": (-22, [piece("air-whoosh/whoosh2_0.wav", .8, 1.87, low=150, speed=1.6, rise=.08, fall=.16)]),
    "shared/race-start": (-19, [piece("car-engine-start-up-02/engine_start_up_01.wav", .55, 1.79, low=60, rise=.03, fall=.3)]),
    "shared/rev": (-21, [piece("some-sounds-0/motorseamless05.wav", 0, 2.4, low=60, glide=1.9, rise=.05, fall=.3)]),
    "shared/skid": (-18, [piece("supertuxkart-sound-effects/sfx kart game_0.mp3", 38.35, 38.78, low=300, speed=.85, rise=.02, fall=.12),
                         piece("supertuxkart-sound-effects/sfx kart game_0.mp3", 43.72, 44.26, at=.38, gain=-3, low=300, rise=.1, fall=.2)]),
    "shared/suspension": (-26, [piece(f"{WOOD}/wood_slam_03.ogg", low=50, fall=.1), piece(f"{BREAK}/bfh1_rock_falling_01.ogg", at=.06, gain=-5, low=150, fall=.15)]),
    "pocket-orchard/orchard-pick-a": (-27, [piece("20-rustles-dry-leaves/rustle05.flac", low=120, fall=.12)]),
    "pocket-orchard/orchard-pick-b": (-31, [piece("20-rustles-dry-leaves/rustle15.flac", low=120, fall=.12)]),
    "pocket-orchard/orchard-pick-c": (-28, [piece("20-rustles-dry-leaves/rustle16.flac", low=120, fall=.12)]),
    "pocket-orchard/plant-seed": (-32, [piece(f"{FANTASY}/soil-steps-01.wav", .15, 1.1, low=70, fall=.06)]),
    "pocket-orchard/sale": (-25, [piece(f"{KENNEY}/handleCoins.ogg", low=150, fall=.05)]),
    "lantern-isles/wick-one": (-24, [piece(f"{RPG}/spell_fire_06.ogg", gain=-6, low=120, fall=.2), piece("4-metal-dingsrings/ding.4.ogg", at=.12, low=250, speed=.84, fall=.2)]),
    "lantern-isles/wick-two": (-24, [piece(f"{RPG}/spell_fire_06.ogg", gain=-6, low=120, fall=.2), piece("4-metal-dingsrings/ding.4.ogg", at=.12, low=250, fall=.2)]),
    "lantern-isles/wick-three": (-24, [piece(f"{RPG}/spell_fire_06.ogg", gain=-6, low=120, fall=.2), piece("4-metal-dingsrings/ding.4.ogg", at=.12, low=250, speed=1.19, fall=.2)]),
    "ember-depths/bolt-a": (-15, [piece(f"{SPACE}/laserSmall_002.ogg", low=60, fall=.06)]),
    "ember-depths/bolt-b": (-14, [piece(f"{SPACE}/laserSmall_003.ogg", low=60, fall=.06)]),
    "ember-depths/bolt-hit": (-17, [piece(f"{BREAK}/bfh1_metal_hit_03.ogg", low=70)]),
    "ember-depths/lift": (-17, [piece(f"{VARIOUS}/powered_door.wav", low=60, rise=.03, fall=.3)]),
    "target-run/range-miss-a": (-27, [cork(0)]),
    "target-run/range-miss-b": (-32, [cork(1)]),
    "target-run/range-hit-a": (-27, [cork(0), piece(f"{KENNEY}/bookPlace1.ogg", at=.06, gain=2, low=70)]),
    "target-run/range-hit-b": (-27, [cork(1), piece(f"{KENNEY}/bookPlace2.ogg", at=.06, gain=2, low=70)]),
    "target-run/range-board-a": (-20, [cork(0), piece(f"{WOOD}/wood_misc_04.ogg", at=.06, gain=2, low=70)]),
    "target-run/range-board-b": (-22, [cork(1), piece(f"{WOOD}/wood_misc_03.ogg", at=.06, gain=2, low=70)]),
    "target-run/range-bell": (-27, [cork(0), piece(f"{HUNDRED}/bell_02.ogg", at=.06, low=300, fall=.15)]),
    "target-run/range-owl": (-29, [cork(1), piece(f"{VARIOUS}/snd_batwings.wav", at=.12, low=120, fall=.1)]),
}


def found(downloads, file):
    pack, name = file.split("/", 1)
    paths = [path for path in sorted((downloads / pack).rglob(name)) if "__MACOSX" not in path.parts]
    if not paths:
        raise SystemExit(f"{file} is missing. Unpack https://opengameart.org/content/{pack} into {downloads / pack}")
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
    if spec["glide"]:
        pace = np.linspace(1, spec["glide"], len(sound))
        sound = np.interp(np.cumsum(pace)[np.cumsum(pace) < len(sound)], np.arange(len(sound)), sound)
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


def falls(downloads):
    """Five plain seconds of a waterfall. verdant-walk/source/audio.py makes the loop."""
    sound = cut(downloads, piece("nhfea-sound/as_r_waterfall.wav", 3, 8, low=40, rise=.01, fall=.01))
    save(GAME / "verdant-walk/source/falls.wav", sound * .7)


if __name__ == "__main__":
    main(Path(sys.argv[1]), *sys.argv[2:])
    if len(sys.argv) == 2 or "falls" in sys.argv:
        falls(Path(sys.argv[1]))
