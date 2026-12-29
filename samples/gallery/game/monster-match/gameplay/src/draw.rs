//! The picture of one tick. Sizes are in units of a 360 by 640 design that is
//! scaled and centred in the safe area. The HUD uses the same units.
use crate::game::{CLEAR, FLIGHT, GRAVITY, Game, SHUFFLE, SWAP};
use rgine_module_api::{SpriteV1, StyledSpriteV1, math};

pub const CELL: f32 = 48.;
const BOARD: [f32; 2] = [12., 162.];
const PANEL: f32 = 52.;

// Rectangles of `source/art.mjs`.
const TILE: [i32; 4] = [768, 0, 128, 128];
const RING: [i32; 4] = [896, 0, 128, 128];
const GLOW: [i32; 4] = [768, 128, 128, 128];
const HAND: [i32; 4] = [896, 128, 128, 128];
const CIRCLE: [i32; 4] = [768, 256, 64, 64];
const STAR: [i32; 4] = [832, 256, 64, 64];
const CHECK: [i32; 4] = [896, 256, 64, 64];
const WHITE: [i32; 4] = [964, 260, 56, 56];
const SIGN: [i32; 4] = [0, 384, 688, 184];

#[derive(Clone, Copy, PartialEq)]
enum Pose {
    Idle,
    Blink,
    Happy,
}

const COLORS: [[f32; 3]; 6] = [
    [1., 0.18, 0.2],
    [0.35, 0.85, 0.2],
    [1., 0.45, 0.08],
    [0.2, 0.6, 1.],
    [0.6, 0.25, 0.95],
    [1., 0.8, 0.1],
];
const NIGHT: [f32; 3] = [0.012, 0.004, 0.035];

pub struct Layout {
    scale: f32,
    left: f32,
    top: f32,
    view: [f32; 2],
}

impl Layout {
    pub fn new(view: [u32; 2], insets: [u32; 4]) -> Self {
        let [top, right, bottom, left] = insets.map(|inset| inset as f32);
        let view = view.map(|side| side.max(1) as f32);
        let (wide, tall) = (view[0] - left - right, view[1] - top - bottom);
        let scale = (wide / 360.).min(tall / 640.).max(0.01);
        Self {
            scale,
            left: left + (wide - 360. * scale) / 2.,
            top: top + (tall - 640. * scale) / 2.,
            view,
        }
    }

    pub fn units(&self, x: f32, y: f32) -> [f32; 2] {
        [(x - self.left) / self.scale, (y - self.top) / self.scale]
    }

    pub fn cell(&self, x: f32, y: f32, wide: i64, count: i64) -> Option<i64> {
        let column = ((x - BOARD[0]) / CELL).floor() as i64;
        let row = ((y - BOARD[1]) / CELL).floor() as i64;
        (wide > 0 && (0..wide).contains(&column) && (0..count / wide).contains(&row))
            .then(|| row * wide + column)
    }
}

/// How to draw one sprite around its centre.
#[derive(Clone, Copy)]
struct Look {
    turn: f32,
    tint: [f32; 3],
    opacity: f32,
}

const PLAIN: Look = Look {
    turn: 0.,
    tint: [1.; 3],
    opacity: 1.,
};

fn dye(tint: [f32; 3], opacity: f32) -> Look {
    Look {
        tint,
        opacity,
        ..PLAIN
    }
}

struct Canvas<'a> {
    layout: &'a Layout,
    list: Vec<SpriteV1>,
}

impl Canvas<'_> {
    /// Draw a source rectangle centred on a place, both in units.
    fn put(&mut self, source: [i32; 4], at: [f32; 2], size: [f32; 2], look: Look) {
        let Layout {
            scale, left, top, ..
        } = *self.layout;
        // Leave out the outer pixels, so smooth sampling never shows a neighbour.
        let [sx, sy, w, h] = source;
        let size = [
            size[0] * (w - 2) as f32 / w as f32,
            size[1] * (h - 2) as f32 / h as f32,
        ];
        let source = [sx + 1, sy + 1, w - 2, h - 2];
        self.exact(
            None,
            source,
            [left + at[0] * scale, top + at[1] * scale],
            size.map(|side| side * scale),
            look,
        );
    }

    /// The same in pixels of the view.
    fn exact(
        &mut self,
        atlas: Option<&str>,
        source: [i32; 4],
        centre: [f32; 2],
        size: [f32; 2],
        look: Look,
    ) {
        let [sx, sy, w, h] = source;
        let half = [w as f32 / 2., h as f32 / 2.];
        let zoom = [size[0] / w as f32, size[1] / h as f32];
        if zoom[0] < 0.002 || zoom[1] < 0.002 || look.opacity <= 0.004 {
            return;
        }
        let place = [(centre[0] - half[0]).round(), (centre[1] - half[1]).round()];
        let mut sprite = StyledSpriteV1::new([sx, sy, w, h, place[0] as i32, place[1] as i32]);
        sprite.atlas = atlas.map(str::to_owned);
        sprite.scale = zoom;
        sprite.rotation = look.turn;
        sprite.tint = look.tint;
        sprite.opacity = look.opacity.min(1.);
        // Sprites sit on whole pixels. Move the pivot so that turning and scaling
        // around it puts the centre exactly where it belongs.
        let error = [
            centre[0] - half[0] - place[0],
            centre[1] - half[1] - place[1],
        ];
        let radians = look.turn.to_radians();
        let (sin, cos) = (math::sinf(radians), math::cosf(radians));
        let (a, b) = (1. - cos * zoom[0], sin * zoom[1]);
        let (c, d) = (-sin * zoom[0], 1. - cos * zoom[1]);
        let determinant = a * d - b * c;
        let shift = [
            (d * error[0] - b * error[1]) / determinant,
            (a * error[1] - c * error[0]) / determinant,
        ];
        sprite.pivot = Some(
            if determinant.abs() > 1e-5 && shift.iter().all(|side| side.abs() < 4000.) {
                [half[0] + shift[0], half[1] + shift[1]]
            } else {
                half
            },
        );
        self.list.push(SpriteV1::Styled(sprite));
    }

    fn monster(&mut self, color: i64, pose: Pose, at: [f32; 2], size: [f32; 2], look: Look) {
        self.put(monster(color, pose), at, size, look);
    }

    fn dim(&mut self, opacity: f32) {
        let view = self.layout.view;
        self.exact(
            None,
            WHITE,
            [view[0] / 2., view[1] / 2.],
            [view[0] + 2., view[1] + 2.],
            dye(NIGHT, opacity),
        );
    }
}

fn monster(color: i64, pose: Pose) -> [i32; 4] {
    [color as i32 * 128, pose as i32 * 128, 128, 128]
}

fn centre(game: &Game, at: i64) -> [f32; 2] {
    [
        BOARD[0] + ((at % game.wide) as f32 + 0.5) * CELL,
        BOARD[1] + ((at / game.wide) as f32 + 0.5) * CELL,
    ]
}

/// Where the monster of a goal stands on the sign.
fn goal_place(game: &Game, goal: i64) -> [f32; 2] {
    let wide = 236. / game.goals.len().max(1) as f32;
    [104. + (goal as f32 + 0.5) * wide, PANEL + 31.]
}

fn ease(p: f32) -> f32 {
    let p = p.clamp(0., 1.);
    p * p * (3. - 2. * p)
}

fn wave(time: i64, speed: f32) -> f32 {
    math::sinf(time as f32 * speed)
}

fn chance(seed: i64, salt: i64) -> f32 {
    let mut value = (seed as u64)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .wrapping_add(salt as u64)
        .wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value ^= value >> 29;
    (value.wrapping_mul(0x94d0_49bb_1331_11eb) >> 40) as f32 / (1_u32 << 24) as f32
}

/// The cells of the running step that stay bright, in order: moving piece first.
fn bright(game: &Game) -> Vec<i64> {
    let Some((from, to)) = game.step_move() else {
        return Vec::new();
    };
    let mut board = game.board();
    board.swap(from, to);
    let mut cells: Vec<i64> = vec![from as i64, to as i64];
    for at in board.matches() {
        if !cells.contains(&(at as i64)) {
            cells.push(at as i64);
        }
    }
    cells
}

pub fn sprites(game: &Game, layout: &Layout) -> Vec<SpriteV1> {
    let mut canvas = Canvas {
        layout,
        list: Vec::with_capacity(400),
    };
    if game.wide == 0 {
        return canvas.list;
    }
    let [wide, tall] = layout.view;
    let cover = (wide / 540.).max(tall / 1200.);
    canvas.exact(
        Some("monster-backdrop"),
        [0, 0, 540, 1200],
        [wide / 2., tall - 600. * cover],
        [540. * cover, 1200. * cover],
        PLAIN,
    );
    sign(game, &mut canvas);
    frame(game, &mut canvas);
    pieces(game, &mut canvas);
    bursts(game, &mut canvas);
    flights(game, &mut canvas);
    lesson(game, &mut canvas);
    if game.phase == "won" {
        confetti(game, &mut canvas);
    } else if game.phase == "lost" {
        canvas.dim(0.6 * (game.time as f32 / 20.).min(1.));
    }
    canvas.list
}

fn sign(game: &Game, canvas: &mut Canvas) {
    canvas.put(SIGN, [180., PANEL + 46.], [344., 92.], PLAIN);
    for (index, goal) in game.goals.iter().enumerate() {
        let place = goal_place(game, index as i64);
        let arriving = game
            .flights
            .iter()
            .any(|flight| flight[3] == index as i64 && game.clock - flight[2] > FLIGHT - 7);
        let done = goal[1] <= 0 && !game.flights.iter().any(|flight| flight[3] == index as i64);
        let size = if arriving { 54. } else { 46. };
        let pose = if done || arriving {
            Pose::Happy
        } else {
            Pose::Idle
        };
        canvas.monster(goal[0], pose, place, [size, size], PLAIN);
        if done {
            canvas.put(CHECK, [place[0], PANEL + 66.], [22., 22.], PLAIN);
        }
    }
}

fn frame(game: &Game, canvas: &mut Canvas) {
    let cells: Vec<i64> = (0..game.cells.len() as i64)
        .filter(|&at| game.cells[at as usize] != crate::board::HOLE)
        .collect();
    let next = |at: i64, dx: i64, dy: i64| {
        (0..game.wide).contains(&(at % game.wide + dx))
            && cells.contains(&(at + dx + dy * game.wide))
    };
    for (size, tint) in [(60., [0.16, 0.055, 0.42]), (52., [0.03, 0.012, 0.1])] {
        for &at in &cells {
            let [x, y] = centre(game, at);
            // One bar joins the centres of each unbroken row and column, and a
            // rounded tile finishes every outer corner.
            for (dx, dy) in [(1, 0), (0, 1)] {
                if next(at, -dx, -dy) {
                    continue;
                }
                let length = (1..)
                    .take_while(|&n| next(at + (n - 1) * (dx + dy * game.wide), dx, dy))
                    .count() as f32
                    * CELL;
                // The picture of the tile has a margin that the bar has not.
                let size = size * 0.97;
                let (dx, dy) = (dx as f32, dy as f32);
                canvas.put(
                    WHITE,
                    [x + dx * length / 2., y + dy * length / 2.],
                    [
                        (dx * length + dy * size) * 1.037,
                        (dy * length + dx * size) * 1.037,
                    ],
                    dye(tint, 1.),
                );
            }
            let corner = [(-1, -1), (1, -1), (-1, 1), (1, 1)]
                .iter()
                .any(|&(dx, dy)| !next(at, dx, 0) && !next(at, 0, dy));
            if corner {
                canvas.put(TILE, [x, y], [size, size], dye(tint, 1.));
            }
        }
    }
    for &at in &cells {
        let light = if (at % game.wide + at / game.wide) % 2 == 0 {
            0.13
        } else {
            0.08
        };
        canvas.put(
            TILE,
            centre(game, at),
            [45., 45.],
            dye([0.6, 0.45, 1.], light),
        );
    }
}

/// Place, size, pose and look of a resting or falling piece.
fn pieces(game: &Game, canvas: &mut Canvas) {
    let board = game.board();
    let selected = game.selected.first().copied().unwrap_or(-1);
    let held = game.press.get(1).map_or(-1, |&cell| cell as i64);
    let mut order: Vec<i64> = (0..game.cells.len() as i64).collect();
    // The moving and the selected piece are in front.
    order.sort_by_key(|at| {
        *at == selected || (game.phase == "swap" && game.swap.first() == Some(at))
    });
    for at in order {
        let color = game.cells[at as usize];
        if color < 0 {
            continue;
        }
        let mut place = centre(game, at);
        let mut size = [46.; 2];
        let mut look = PLAIN;
        let mut pose = if (game.clock + at * 53) % 260 < 8 {
            Pose::Blink
        } else {
            Pose::Idle
        };
        let mut source = monster(color, pose);

        // Falling, then a small squash.
        let rows = game.fell.get(at as usize).copied().unwrap_or(0) as f32;
        let since = (game.clock - game.dropped) as f32;
        if rows > 0. {
            let lands = (2. * rows / GRAVITY as f32).sqrt();
            let away = rows - 0.5 * GRAVITY as f32 * since * since;
            if since < lands && away > 0. {
                place[1] -= away * CELL;
            } else if since - lands < 12. {
                let squash = math::sinf((since - lands) / 12. * std::f32::consts::PI);
                size = [46. * (1. + 0.12 * squash), 46. * (1. - 0.16 * squash)];
                place[1] += 23. * 0.16 * squash;
            }
        }

        match game.phase.as_str() {
            phase @ ("swap" | "back") if game.swap.contains(&at) => {
                let other = centre(game, game.swap[usize::from(game.swap[0] == at)]);
                let part = ease(game.time as f32 / SWAP as f32);
                let part = if phase == "swap" { part } else { 1. - part };
                for axis in 0..2 {
                    place[axis] += (other[axis] - place[axis]) * part;
                }
                let grow = 0.12 * math::sinf(part * std::f32::consts::PI);
                let front = if game.swap[0] == at { 1. } else { -1. };
                size = [46. * (1. + front * grow); 2];
            }
            "clear" if game.gone.contains(&at) => {
                pose = Pose::Happy;
                source = monster(color, pose);
                let part = game.time as f32 / CLEAR as f32;
                let grow = if part < 0.4 {
                    1. + 0.6 * part
                } else {
                    1.24 * (1. - ease((part - 0.4) / 0.6))
                };
                size = [46. * grow; 2];
                canvas.put(
                    GLOW,
                    place,
                    [70. * (1. - part * 0.5); 2],
                    dye([1., 0.95, 0.7], 0.9 * (1. - part)),
                );
            }
            "shuffle" => {
                let part = (game.time as f32 / SHUFFLE as f32 * 2. - 1.).abs();
                size = [46. * ease(part); 2];
                look.turn = (1. - part) * 200.;
            }
            "won" => {
                pose = Pose::Happy;
                source = monster(color, pose);
                place[1] -= 7. * wave(game.clock * 2 + at % game.wide * 9, 0.09).abs();
            }
            "idle" => {
                if at == selected || at == held {
                    let beat = if at == selected {
                        wave(game.clock, 0.18)
                    } else {
                        0.
                    };
                    size = [46. * (1.08 + 0.04 * beat); 2];
                    pose = Pose::Happy;
                    source = monster(color, pose);
                    if at == selected {
                        canvas.put(GLOW, place, [76.; 2], dye([1., 0.9, 0.5], 0.7));
                        canvas.put(RING, place, [52.; 2], dye([1., 0.85, 0.3], 1.));
                    }
                } else if game.hint.contains(&at) {
                    let beat = game.time % 110;
                    if beat < 44 {
                        look.turn = 11. * wave(beat, 0.57);
                        size = [49.; 2];
                    }
                }
            }
            _ => {}
        }

        // New pieces appear from behind the top edge of their column.
        let top = board
            .top((at % game.wide) as usize)
            .map_or(BOARD[1], |row| BOARD[1] + row as f32 * CELL);
        let hidden = top - (place[1] - size[1] / 2.);
        if hidden >= size[1] {
            continue;
        }
        if hidden > 1.5 && rows > 0. {
            let cut = (hidden / size[1] * 128.) as i32;
            let cut = cut.clamp(0, 124);
            source[1] += cut;
            source[3] -= cut;
            let lost = size[1] * cut as f32 / 128.;
            size[1] -= lost;
            place[1] += lost / 2.;
        }
        canvas.put(source, place, size, look);
    }
}

fn bursts(game: &Game, canvas: &mut Canvas) {
    for burst in &game.bursts {
        let [at, color, start] = [burst[0], burst[1], burst[2]];
        let age = game.clock - start - 5;
        if !(0..=30).contains(&age) {
            continue;
        }
        let place = centre(game, at);
        let part = age as f32 / 30.;
        let out = 1. - (1. - part) * (1. - part);
        for piece in 0..7 {
            let angle = (piece as f32 + chance(at + start, piece)) * 0.9;
            let reach = (20. + 26. * chance(start + at, piece + 20)) * out;
            let size = (6. + 9. * chance(at, piece + 40)) * (1. - part);
            let source = if piece % 3 == 0 { STAR } else { CIRCLE };
            let tint = if piece % 3 == 0 {
                [1., 0.95, 0.6]
            } else {
                COLORS[color as usize]
            };
            canvas.put(
                source,
                [
                    place[0] + reach * math::cosf(angle),
                    place[1] + reach * math::sinf(angle) + 14. * part * part,
                ],
                [size, size],
                Look {
                    turn: 90. * part,
                    tint,
                    opacity: 1.,
                },
            );
        }
    }
}

fn flights(game: &Game, canvas: &mut Canvas) {
    for flight in &game.flights {
        let delay = 6 + flight[0] % 5;
        let age = game.clock - flight[2] - delay;
        if age < 0 {
            continue;
        }
        let part = (age as f32 / (FLIGHT - delay) as f32).min(1.);
        let part = part * part * (2. - part);
        let from = centre(game, flight[0]);
        let to = goal_place(game, flight[3]);
        let side = if flight[0] % 2 == 0 { 1. } else { -1. };
        let bend = 36. * side * math::sinf(part * std::f32::consts::PI);
        canvas.monster(
            flight[1],
            Pose::Happy,
            [
                from[0] + (to[0] - from[0]) * part + bend,
                from[1] + (to[1] - from[1]) * part,
            ],
            [40. - 10. * part; 2],
            Look {
                turn: side * 25. * part,
                ..PLAIN
            },
        );
    }
}

fn hand(canvas: &mut Canvas, tip: [f32; 2], press: f32, opacity: f32) {
    let size = 66. * (1. - 0.12 * press);
    // The finger tip is up and left of the middle of the picture.
    canvas.put(
        HAND,
        [tip[0] + size * 0.12, tip[1] + size * 0.36],
        [size, size],
        dye([1.; 3], opacity),
    );
}

fn lesson(game: &Game, canvas: &mut Canvas) {
    let Some(step) = game.step_now() else {
        return;
    };
    let shown = (game.time as f32 / 16.).min(1.);
    canvas.dim(0.62 * shown);
    let Some((from, to)) = game.step_move() else {
        sign(game, canvas);
        let bob = 5. * wave(game.time, 0.11);
        hand(canvas, [222., PANEL + 74. + bob], 0., shown);
        return;
    };
    let (from, to) = (from as i64, to as i64);
    let selected = game.selected.first().copied();
    for (index, at) in bright(game).into_iter().enumerate() {
        let place = centre(game, at);
        canvas.put(TILE, place, [48., 48.], dye([0.2, 0.09, 0.45], shown));
        if index != 1 {
            let beat = 0.65 + 0.35 * wave(game.time, 0.12);
            canvas.put(RING, place, [51., 51.], dye([1., 0.82, 0.25], shown * beat));
        }
        let size = if selected == Some(at) { 50. } else { 45. };
        canvas.monster(
            game.cells[at as usize],
            if index == 1 { Pose::Idle } else { Pose::Happy },
            place,
            [size, size],
            PLAIN,
        );
    }
    let (from, to) = match selected {
        Some(cell) if cell == to => (to, from),
        _ => (from, to),
    };
    let (start, end) = (centre(game, from), centre(game, to));
    let between = |part: f32| {
        [
            start[0] + (end[0] - start[0]) * part,
            start[1] + (end[1] - start[1]) * part,
        ]
    };
    let time = (game.time % 110) as f32;
    let ramp = |from: f32, length: f32| ((time - from) / length).clamp(0., 1.);
    if step["how"] == "tap" {
        // Tap one, then the other. Once a piece is selected only the second is left.
        let second = selected.is_some();
        let dip = |at: f32| (1. - ((time - at) / 9.).abs()).max(0.);
        let ripple = |canvas: &mut Canvas, place: [f32; 2], at: f32| {
            let age = (time - at) / 22.;
            if (0. ..1.).contains(&age) {
                canvas.put(RING, place, [20. + 44. * age; 2], dye([1.; 3], 1. - age));
            }
        };
        let part = if second { 1. } else { ease(ramp(38., 20.)) };
        if !second {
            ripple(canvas, start, 25.);
        }
        ripple(canvas, end, 72.);
        let press = dip(72.).max(if second { 0. } else { dip(25.) });
        let fade = ramp(0., 10.) * (1. - ramp(98., 10.));
        hand(canvas, between(part), press, shown * fade);
    } else {
        let part = ease(ramp(30., 32.));
        let press = ramp(14., 10.) * (1. - ramp(68., 10.));
        let fade = ramp(0., 12.) * (1. - ramp(82., 14.));
        hand(canvas, between(part), press, shown * fade);
    }
}

fn confetti(game: &Game, canvas: &mut Canvas) {
    canvas.dim(0.35 * (game.time as f32 / 16.).min(1.));
    let started = game.clock - game.time;
    for piece in 0..70 {
        let time = game.time as f32 - 40. * chance(started + piece, 1);
        if time < 0. {
            continue;
        }
        let x = 360. * chance(started + piece, 2) + 14. * math::sinf(time * 0.07 + piece as f32);
        let y = -20. + time * (3.2 + 2.6 * chance(started + piece, 3));
        let size = 9. + 8. * chance(started + piece, 4);
        let spin = math::sinf(time * 0.16 + piece as f32).abs().max(0.15);
        let source = if piece % 3 == 0 { STAR } else { WHITE };
        canvas.put(
            source,
            [x, y],
            [size, size * spin],
            Look {
                turn: time * 4.,
                tint: COLORS[piece as usize % 6],
                opacity: 1.,
            },
        );
    }
}
