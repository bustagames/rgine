"""The gray and white cat of Cloudstep, 32 x 32 pixels, looking to the right.

Each pose follows the same pose of the fox of the Sunny Land pack, with the head and the
colors of the cat, so that she fits the rest of its pictures.
"""
INK = {"k": "322c43", "g": "7c7989", "h": "9d9aab", "d": "5a5669", "w": "fbf8f4", "s": "cbc6d6", "e": "a39db5",
       "p": "f29aa6", "y": "ffbc4a", "b": "3f8fe0", "n": "2b66b8", "l": "ffd84a", "x": "ffffff"}

HEAD = """
.kk........kk.
.kgk......kgk.
.kpgk....kgpk.
.kpggkkkkggpk.
.kghhhhhwwggk.
kgghhhhhwwhggk
kgggggggwwgggk
kgggykggwwykgk
kdggykgwwwykgk
kdwwykwwwwykwk
kdwwwwwwwppwwk
.kswwwwwwkkwk.
..kksswwwwkk..
"""
SCARED = """
.kk........kk.
.kgk......kgk.
.kpgk....kgpk.
.kpggkkkkggpk.
.kghhhwwhhhgk.
kghhhhwwhhhhgk
kgyyyywwyyyygk
kgyxkywwyxkygk
kgykkywwykkygk
kwyyyywwyyyywk
kwwwwwppwwwwwk
.kswwkkkkwwsk.
..kksskksskk..
"""
# One body with its tail for each frame, as it stands in the cell: where the head goes, the
# first row, and the rows. Paws touch their leg without a line between them. Only an arm
# in front of the body has a soft one.
TAIL = """
........k
.......kg
.......kg
......kdg
......kdg
......kdg
"""
RUN_TAIL = "\n".join("." + row for row in TAIL.split("\n") if row) + "\n"
POSES = (
    # Rest: she breathes in and out.
    (9, 10, 17, TAIL + """
.......kdgkbbbbbblbk
.......kdkkgssssllkkk
........kwwdgsssssdwwk
........kwwdgsssssdwwk
.........kkggssssggkk
..........kggkkkggk
..........kggk.kggk
.........kwwwk.kwwwk
.........kkkkk.kkkkk
"""),
    (9, 11, 17, """
.......kk
......kgg
.....kdgg
.....kdgg
.....kdgg
.....kdgg
......kdg
......kdgkbbbbbblbk
.......kkkgssssllkkk
........kwwdgsssssdwwk
........kwwdgsssssdwwk
.........kkggssssggkk
..........kggkkkggk
.........kwwwk.kwwwk
.........kkkkk.kkkkk
"""),
    (9, 11, 17, """
.....kk
....kggk
...kgggk
...kdgggk
...kdgggk
....kdggg
....kdggg
.....kdggkbbbbbblbk
......kkkkgssssllkkk
........kwwdgsssssdwwk
........kwwdgsssssdwwk
.........kkggssssggkk
..........kggkkkggk
.........kwwwk.kwwwk
.........kkkkk.kkkkk
"""),
    # Run: over one leg, a long stride, both feet down, and the same with the other leg.
    (9, 10, 17, TAIL + """
.......kdgkbbbbbblbk
.......kdggggdddsllk
........kgggdwwwdssk
........kkggdwwwdsgk
..........kggdddgkkk
...........kgggkwwwk
............kwwkkkkk
............kwwwk
............kkkkk
"""),
    (9, 9, 16, TAIL + """
.......kdgkbbbbbblbk
.......kdddggsssllssk
........dwwdgssssssggkkk
........dwwdgggggggggwwwk
.......kkddggggggggggwwwk
.......kwwggggggggggggwwk
.......kwwwkkkkkkkkkkkkk
........kwwk
.........kk
"""),
    (9, 10, 17, TAIL + """
.......kdgkbbbbbblbk
.......kdggggdddsllk
........kgggdwwwdssk
........kkggdwwwdssk
.........kgggdddgggkk
.........kwwgggggwwwk
.........kwwwkkkkwwwk
..........kkk....kkk
"""),
    (10, 10, 17, RUN_TAIL + """
........kdgkbbbbbblbk
........kdggggsssddddk
.........kggggssdwwwk
.........kkgggssdwwwk
...........kgggggdkkk
............kgggkwwwk
.............kwwkkkkk
.............kwwwk
.............kkkkk
"""),
    (10, 9, 16, RUN_TAIL + """
........kdgkbbbbbblbkkk
........kdggggssssldwwwk
.........kgggssssssdwwwk
.........kgggggsssssddkk
........kkgggggggggggwwwk
........kwwggggggggggwwwk
........kwwwkkkkkkkkkkkk
.........kwwk
..........kk
"""),
    (10, 10, 17, RUN_TAIL + """
........kdgkbbbbbblbk
........kdggggsssddddk
.........kggggssdwwwk
.........kkgggssdwwwk
..........kgggggsdddkk
..........kwwgggggwwwk
..........kwwwkkkkwwwk
...........kkk....kkk
"""),
    # Jump: stretched, with the tail and a foot behind her.
    (10, 8, 21, """
..........kkbbbbbblbk
.........kgggssssllsgkkk
........kgggssssssssgwwwk
.......kggggsssssssggwwwk
....kkkkggggggssssggkkkk
...kggggkgggggggggkk
..kggdkkgggkkkkkkk
..kkkkkwwwk
......kwwk
.......kk
"""),
    # Fall: the arms out, the feet down to land, the tail up.
    (10, 8, 13, """
.....kk
....kggk
...kgggk
...kgggk
...kdggk
...kdgggk
....kdggk
....kdgggk
.....kdgkkkbbbbbblbkkkk
......kkkggssssllsggwwwk
........kgggsssssssgwwwk
........kgggssssssskkkk
........kgggsssssggk
.........kgggggggggk
.........kwwwkkkkwwwk
.........kwwwk..kwwwk
..........kkk....kkk
"""),
)
# Hurt: she faces the player with her arms up. These are the left halves.
HURT = (
    (6, 15, """
....kkk.........
...kwwwk........
...kwwwk........
....kwggk.......
.....kgggkkbbbbl
......kggggsssll
.......kgggsssss
........kggsssss
.......kggggssss
.......kggggggkk
.......kwwwwwk..
.......kwwwwwk..
........kkkkk...
"""), (7, 17, """
...kkk..........
..kwwwkk........
..kwwwggkk......
...kkkgggkkbbbbl
......kkgggsssll
........kggsssss
........kggsssss
.......kggggssss
.......kggggggkk
........kwwwwwk.
........kwwwwwk.
.........kkkkk..
"""),
)


def draw(sheet, frame):
    """Three frames at rest, six of a run, jump, fall and two when hurt."""
    put = lambda art, x, y: sheet.sprite(x, y, "/".join(art.split()), INK)
    if frame < len(POSES):
        x, y, top, body = POSES[frame]
        put(body, 0, top)
        put(HEAD, x, y)
        return
    y, top, half = HURT[frame - len(POSES)]
    put("\n".join(row + row[::-1] for row in half.split()), 0, top)
    put(SCARED, 9, y)
    for x, y in ((5, 9), (25, 6)) if y == 6 else ((4, 11), (26, 12)):
        put("xx\nxx", x, y)


FRAMES = len(POSES) + len(HURT)
