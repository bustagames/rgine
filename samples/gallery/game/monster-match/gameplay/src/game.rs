//! One level after another: phases, controls, the lesson of level 1 and progress.
use crate::{
    board::{Board, color, colors},
    draw::Layout,
};
use rgine_module_api::{PointerPhaseV1, RandomV1, TickInputV1, Value, json};

pub const SWAP: i64 = 10;
pub const CLEAR: i64 = 15;
pub const SHUFFLE: i64 = 44;
pub const FLIGHT: i64 = 34;
/// Rows per tick², so one row takes 10 ticks and eight take 27.
pub const GRAVITY: f64 = 0.022;
const PRAISE: i64 = 50;
/// How long a swipe or tap during an animation waits for its turn.
const PATIENCE: i64 = 30;
const HINT_AFTER: i64 = 420;

trait Field: Default {
    fn read(value: &Value) -> Self;
    fn write(&self) -> Value;
}
impl Field for i64 {
    fn read(value: &Value) -> Self {
        value.as_i64().unwrap_or(0)
    }
    fn write(&self) -> Value {
        json!(self)
    }
}
impl Field for f64 {
    fn read(value: &Value) -> Self {
        value.as_f64().unwrap_or(0.)
    }
    fn write(&self) -> Value {
        json!(self)
    }
}
impl Field for String {
    fn read(value: &Value) -> Self {
        value.as_str().unwrap_or("").to_owned()
    }
    fn write(&self) -> Value {
        json!(self)
    }
}
impl Field for Value {
    fn read(value: &Value) -> Self {
        value.clone()
    }
    fn write(&self) -> Value {
        self.clone()
    }
}
impl<T: Field> Field for Vec<T> {
    fn read(value: &Value) -> Self {
        value
            .as_array()
            .map(|items| items.iter().map(T::read).collect())
            .unwrap_or_default()
    }
    fn write(&self) -> Value {
        Value::Array(self.iter().map(T::write).collect())
    }
}

/// The module state is JSON. This keeps names and types in one place.
macro_rules! state {
    ($($(#[$note:meta])* $name:ident: $kind:ty,)+) => {
        #[derive(Default)]
        pub struct Game {
            $($(#[$note])* pub $name: $kind,)+
            /// Sound to play this tick.
            pub sound: Option<String>,
            /// Whether to save the progress this tick.
            pub record: bool,
        }
        impl Game {
            pub fn load(state: &Value) -> Self {
                Self {
                    $($name: Field::read(&state[stringify!($name)]),)+
                    ..Self::default()
                }
            }
            pub fn save(&self) -> Value {
                let fields = [$((stringify!($name).to_owned(), self.$name.write()),)+];
                Value::Object(fields.into_iter().collect())
            }
        }
    };
}

state! {
    saves: Value,
    levels: Value,
    level: i64,
    reached: i64,
    clock: i64,
    /// `idle`, `swap`, `back`, `clear`, `fall`, `shuffle`, `won` or `lost`.
    phase: String,
    /// Ticks in this phase.
    time: i64,
    /// When the level began.
    began: i64,
    wide: i64,
    cells: Vec<i64>,
    palette: Vec<i64>,
    moves: i64,
    /// Color and number still wanted.
    goals: Vec<Vec<i64>>,
    swap: Vec<i64>,
    gone: Vec<i64>,
    /// Rows that each piece fell and when it started.
    fell: Vec<i64>,
    dropped: i64,
    combo: i64,
    praise: i64,
    cheer: i64,
    selected: Vec<i64>,
    /// Pointer, cell and place where it went down.
    press: Vec<f64>,
    /// A swap, or one tapped cell, and when it was asked for.
    wish: Vec<i64>,
    /// Next step of the lesson.
    lesson: i64,
    /// Cell, color, start and, for a flight, the goal it goes to.
    bursts: Vec<Vec<i64>>,
    flights: Vec<Vec<i64>>,
    hint: Vec<i64>,
}

/// Ticks until a piece that fell this many rows lands.
pub fn fall_time(rows: i64) -> i64 {
    (2. * rows as f64 / GRAVITY).sqrt().ceil() as i64
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// The board, moves and goals of a level.
pub fn deal(level: &Value, random: &mut RandomV1) -> (Board, i64, Vec<Vec<i64>>) {
    let rows: Vec<&str> = list(&level["board"])
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let board = Board::new(&rows, level["monsters"].as_str().unwrap_or("rgob"), random);
    let goals = list(&level["goals"])
        .iter()
        .filter_map(|goal| {
            let color = color(goal[0].as_str()?.chars().next()?)?;
            Some(vec![color, goal[1].as_i64()?])
        })
        .collect();
    (board, level["moves"].as_i64().unwrap_or(20), goals)
}

impl Game {
    pub fn open(saves: Value, levels: Value, random: &mut RandomV1) -> Self {
        let last = list(&levels).len() as i64 - 1;
        let record = &saves["monster_match"];
        let reached = i64::read(&record["reached"]).clamp(0, last.max(0));
        let level = i64::read(&record["level"]).clamp(0, reached);
        let mut game = Self {
            saves,
            levels,
            reached,
            ..Self::default()
        };
        game.start(level, random);
        game
    }

    fn count(&self) -> i64 {
        list(&self.levels).len() as i64
    }

    pub fn steps(&self) -> &[Value] {
        list(&self.levels[self.level as usize]["lesson"])
    }

    /// The step of the lesson that waits for the player.
    pub fn step_now(&self) -> Option<&Value> {
        (self.phase == "idle")
            .then(|| self.steps().get(self.lesson as usize))
            .flatten()
    }

    /// The two cells of a step that asks for a move.
    pub fn step_move(&self) -> Option<(usize, usize)> {
        let step = self.step_now()?;
        let cell =
            |value: &Value| Some((value[1].as_i64()? * self.wide + value[0].as_i64()?) as usize);
        Some((cell(&step["from"])?, cell(&step["to"])?))
    }

    pub fn board(&self) -> Board {
        let wide = self.wide.max(1) as usize;
        Board {
            wide,
            tall: self.cells.len() / wide,
            cells: self.cells.clone(),
            palette: self.palette.clone(),
        }
    }

    fn enter(&mut self, phase: &str) {
        self.phase = phase.into();
        self.time = 0;
    }

    fn start(&mut self, level: i64, random: &mut RandomV1) {
        let (board, moves, goals) = deal(&self.levels[level as usize], random);
        self.level = level;
        self.began = self.clock;
        self.wide = board.wide as i64;
        self.palette = board.palette.clone();
        self.moves = moves;
        self.goals = goals;
        self.lesson = 0;
        self.combo = 0;
        self.selected.clear();
        self.wish.clear();
        self.press.clear();
        self.hint.clear();
        self.bursts.clear();
        self.flights.clear();
        self.gone.clear();
        // The first pieces come in from above, one column after another.
        self.fell = (0..board.cells.len())
            .map(|at| (board.tall + at % board.wide) as i64)
            .collect();
        self.dropped = self.clock;
        self.cells = board.cells;
        self.enter("fall");
    }

    pub fn step(&mut self, input: &TickInputV1, layout: &Layout, random: &mut RandomV1) {
        self.clock += 1;
        self.time += 1;
        let now = self.clock;
        self.bursts.retain(|burst| now - burst[2] < 44);
        self.flights.retain(|flight| now - flight[2] < FLIGHT);

        if input.action("restart") || (self.phase == "lost" && input.action("start")) {
            return self.start(self.level, random);
        }
        if input.action("level_prev") && self.level > 0 {
            return self.start(self.level - 1, random);
        }
        if input.action("level_next") && self.level < self.reached {
            return self.start(self.level + 1, random);
        }
        let tapped = self.pointers(input, layout);
        match self.phase.as_str() {
            "idle" => self.idle(tapped),
            "swap" if self.time >= SWAP => {
                let mut board = self.board();
                let (a, b) = (self.swap[0] as usize, self.swap[1] as usize);
                if board.valid(a, b) {
                    board.swap(a, b);
                    self.cells = board.cells.clone();
                    self.moves -= 1;
                    self.clear(&board);
                } else {
                    self.sound = Some("monster-nope".into());
                    self.enter("back");
                }
            }
            "back" if self.time >= SWAP => self.enter("idle"),
            "clear" if self.time >= CLEAR => {
                let mut board = self.board();
                board.clear(&self.gone.iter().map(|&at| at as usize).collect::<Vec<_>>());
                // The lesson decides what comes in, so its next step is still there.
                let step = (self.combo == 1 && self.lesson < self.steps().len() as i64)
                    .then(|| self.steps().get((self.lesson - 1).max(0) as usize))
                    .flatten();
                let feed = step.and_then(|step| step["refill"].as_str()).unwrap_or("");
                self.fell = board.fall(&colors(feed), random);
                self.dropped = self.clock;
                self.cells = board.cells;
                self.gone.clear();
                self.enter("fall");
            }
            "fall" => {
                if self.time >= fall_time(self.fell.iter().copied().max().unwrap_or(0)) {
                    let board = self.board();
                    if board.matches().is_empty() {
                        self.settle(&board);
                    } else {
                        self.clear(&board);
                    }
                }
            }
            "shuffle" => {
                if self.time == SHUFFLE / 2 {
                    let mut board = self.board();
                    board.shuffle(random);
                    self.cells = board.cells;
                } else if self.time >= SHUFFLE {
                    self.enter("idle");
                }
            }
            "won" if self.time >= 190 || (tapped && self.time > 50) => {
                self.start((self.level + 1) % self.count(), random);
            }
            _ => {}
        }
    }

    /// Turn swipes and taps into a wish. Returns whether something was tapped.
    fn pointers(&mut self, input: &TickInputV1, layout: &Layout) -> bool {
        let mut tapped = false;
        for pointer in &input.pointers {
            let [x, y] = layout.units(pointer.x, pointer.y).map(f64::from);
            let id = f64::from(pointer.id);
            match pointer.phase {
                PointerPhaseV1::Down if self.press.is_empty() => {
                    let cell = layout
                        .cell(x as f32, y as f32, self.wide, self.cells.len() as i64)
                        .filter(|&at| self.cells[at as usize] >= 0)
                        .unwrap_or(-1);
                    self.press = vec![id, cell as f64, x, y];
                }
                PointerPhaseV1::Move | PointerPhaseV1::Up if self.press.first() == Some(&id) => {
                    let (cell, dx, dy) =
                        (self.press[1] as i64, x - self.press[2], y - self.press[3]);
                    if cell >= 0 && dx.abs().max(dy.abs()) > 0.42 * f64::from(crate::draw::CELL) {
                        let (column, row) = (cell % self.wide, cell / self.wide);
                        let (column, row) = if dx.abs() > dy.abs() {
                            (column + dx.signum() as i64, row)
                        } else {
                            (column, row + dy.signum() as i64)
                        };
                        let other = row * self.wide + column;
                        if (0..self.wide).contains(&column)
                            && (0..self.cells.len() as i64).contains(&other)
                        {
                            self.wish = vec![cell, other, self.clock];
                        }
                        // The rest of this gesture does nothing.
                        self.press[1] = -1.;
                        self.selected.clear();
                    } else if pointer.phase == PointerPhaseV1::Up {
                        tapped = true;
                        if cell >= 0 {
                            self.wish = vec![cell, self.clock];
                        }
                    }
                    if pointer.phase == PointerPhaseV1::Up {
                        self.press.clear();
                    }
                }
                PointerPhaseV1::Cancel if self.press.first() == Some(&id) => self.press.clear(),
                _ => {}
            }
        }
        tapped
    }

    fn idle(&mut self, tapped: bool) {
        if self.step_now().is_some() && self.step_move().is_none() {
            // This step only explains something.
            self.wish.clear();
            if tapped {
                self.lesson += 1;
                self.time = 0;
            }
            return;
        }
        if self.hint.is_empty() && self.time > HINT_AFTER && self.step_now().is_none() {
            let wanted: Vec<i64> = self
                .goals
                .iter()
                .filter(|goal| goal[1] > 0)
                .map(|goal| goal[0])
                .collect();
            if let Some((a, b)) = self.board().find_move(&wanted) {
                self.hint = vec![a as i64, b as i64];
            }
        }
        let wish = std::mem::take(&mut self.wish);
        let Some(&asked) = wish.last() else { return };
        if self.clock - asked > PATIENCE {
            return;
        }
        let board = self.board();
        let (a, b) = if wish.len() == 3 {
            (wish[0] as usize, wish[1] as usize)
        } else {
            let cell = wish[0];
            match self.selected.first() {
                Some(&other) if other == cell => return self.selected.clear(),
                Some(&other) if board.neighbours(other as usize, cell as usize) => {
                    (other as usize, cell as usize)
                }
                _ => {
                    if self
                        .step_move()
                        .is_some_and(|(a, b)| ![a, b].contains(&(cell as usize)))
                    {
                        return;
                    }
                    self.sound = Some("monster-swap".into());
                    self.selected = vec![cell];
                    return;
                }
            }
        };
        self.selected.clear();
        if board.cells[a] < 0 || board.cells[b] < 0 {
            return;
        }
        if let Some((from, to)) = self.step_move() {
            if (a.min(b), a.max(b)) != (from.min(to), from.max(to)) {
                return;
            }
            self.lesson += 1;
        }
        self.hint.clear();
        self.swap = vec![a as i64, b as i64];
        self.sound = Some("monster-swap".into());
        self.enter("swap");
    }

    fn clear(&mut self, board: &Board) {
        self.combo += 1;
        if self.combo > 1 {
            self.praise = self.clock + PRAISE;
            self.cheer = self.combo;
        }
        self.sound = Some(format!("monster-match-{}", self.combo.min(5)));
        let gone = board.matches();
        for &at in &gone {
            let color = board.cells[at];
            let goal = self
                .goals
                .iter()
                .position(|goal| goal[0] == color && goal[1] > 0);
            self.bursts.push(vec![at as i64, color, self.clock]);
            if let Some(goal) = goal {
                self.goals[goal][1] -= 1;
                self.flights
                    .push(vec![at as i64, color, self.clock, goal as i64]);
            }
        }
        self.gone = gone.iter().map(|&at| at as i64).collect();
        self.enter("clear");
    }

    /// The board is at rest: decide what comes next.
    fn settle(&mut self, board: &Board) {
        self.combo = 0;
        if self.goals.iter().all(|goal| goal[1] <= 0) {
            let next = (self.level + 1) % self.count();
            self.reached = self.reached.max(next);
            self.saves["monster_match"] =
                json!({"version": 1, "level": next, "reached": self.reached});
            self.record = true;
            self.sound = Some("monster-win".into());
            self.enter("won");
        } else if self.moves <= 0 {
            self.sound = Some("monster-lose".into());
            self.enter("lost");
        } else if board.moves().is_empty() {
            self.sound = Some("monster-swap".into());
            self.enter("shuffle");
        } else {
            self.enter("idle");
        }
    }

    /// Everything the texts of the HUD show.
    pub fn hud(&self) -> Value {
        let level = &self.levels[self.level as usize];
        let last = self.level + 1 == self.count();
        let step = self.step_now();
        let name = self.steps().is_empty()
            && self.phase != "won"
            && self.phase != "lost"
            && self.clock - self.began < 200;
        let mut hud = json!({
            "levelText": format!("Level {}", self.level + 1),
            "canPrev": self.level > 0,
            "canNext": self.level < self.reached,
            "moves": self.moves.to_string(),
            "few": self.moves <= 3,
            "enough": self.moves > 3,
            "tip": step.is_some() || name,
            "tipText": step.map_or(&level["name"], |step| &step["text"]),
            "tipMore": step.is_some_and(|step| step["from"].is_null()),
            "praise": self.clock < self.praise,
            "praiseText": match self.cheer {
                0..=2 => "Nice!",
                3 => "Great!",
                4 => "Amazing!",
                _ => "Monstrous!",
            },
            "shuffling": self.phase == "shuffle",
            "won": self.phase == "won",
            "wonText": if last { "All levels complete!".into() } else { format!("Level {} complete!", self.level + 1) },
            "nextText": if last { "Back to level 1".into() } else { format!("Get ready for level {}", self.level + 2) },
            "lost": self.phase == "lost",
        });
        for index in 0..3 {
            let goal = self.goals.get(index);
            let coming = self
                .flights
                .iter()
                .filter(|flight| flight[3] == index as i64)
                .count() as i64;
            let left = goal.map_or(0, |goal| goal[1] + coming);
            hud[format!("goal{}", index + 1)] = json!(goal.is_some());
            hud[format!("left{}", index + 1)] = json!(if left > 0 {
                left.to_string()
            } else {
                String::new()
            });
        }
        hud
    }
}
