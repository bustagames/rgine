//! The rules of a match-3 board: no drawing, no time and no input.
use rgine_module_api::RandomV1;

/// A cell that is not part of the board.
pub const HOLE: i64 = -2;
/// A cell whose piece was cleared and that waits for a new one.
pub const EMPTY: i64 = -1;
/// The letters of the level data, in the order of the monsters in the texture.
pub const LETTERS: &str = "rgobpy";

pub fn color(letter: char) -> Option<i64> {
    LETTERS.find(letter).map(|index| index as i64)
}

pub fn colors(letters: &str) -> Vec<i64> {
    letters.chars().filter_map(color).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    pub wide: usize,
    pub tall: usize,
    /// Colors, row by row from the top.
    pub cells: Vec<i64>,
    /// Colors that new pieces can have.
    pub palette: Vec<i64>,
}

impl Board {
    /// Read rows of `.` for a hole, `*` for any color and a letter for a fixed color.
    pub fn new(rows: &[&str], palette: &str, random: &mut RandomV1) -> Self {
        let layout: Vec<Vec<char>> = rows.iter().map(|row| row.chars().collect()).collect();
        let mut board = Self {
            wide: layout.iter().map(Vec::len).max().unwrap_or(0),
            tall: layout.len(),
            cells: Vec::new(),
            palette: colors(palette),
        };
        // A new board has no match yet and at least one move.
        for _ in 0..200 {
            board.cells = vec![HOLE; board.wide * board.tall];
            for (y, row) in layout.iter().enumerate() {
                for (x, letter) in row.iter().enumerate() {
                    let at = y * board.wide + x;
                    board.cells[at] = match letter {
                        '.' => HOLE,
                        '*' => EMPTY,
                        letter => color(*letter).unwrap_or(EMPTY),
                    };
                }
            }
            for at in 0..board.cells.len() {
                if board.cells[at] == EMPTY {
                    board.cells[at] = board.quiet_color(at, random);
                }
            }
            if board.matches().is_empty() && board.find_move(&[]).is_some() {
                break;
            }
        }
        board
    }

    /// A random color that does not complete a match at this cell, if there is one.
    fn quiet_color(&mut self, at: usize, random: &mut RandomV1) -> i64 {
        let first = random.below(self.palette.len() as u32) as usize;
        let before = self.cells[at];
        for step in 0..self.palette.len() {
            let color = self.palette[(first + step) % self.palette.len()];
            self.cells[at] = color;
            let quiet = !self.in_match(at);
            self.cells[at] = before;
            if quiet {
                return color;
            }
        }
        self.palette[first]
    }

    pub fn neighbours(&self, a: usize, b: usize) -> bool {
        let (ax, ay, bx, by) = (a % self.wide, a / self.wide, b % self.wide, b / self.wide);
        ax.abs_diff(bx) + ay.abs_diff(by) == 1
    }

    /// Cells in a line with this one that have the same color, itself included.
    fn run(&self, at: usize, vertical: bool) -> usize {
        let color = self.cells[at];
        if color < 0 {
            return 0;
        }
        let (step, place, length) = if vertical {
            (self.wide, at / self.wide, self.tall)
        } else {
            (1, at % self.wide, self.wide)
        };
        let before = (1..=place)
            .take_while(|n| self.cells[at - n * step] == color)
            .count();
        let after = (1..length - place)
            .take_while(|n| self.cells[at + n * step] == color)
            .count();
        before + after + 1
    }

    fn in_match(&self, at: usize) -> bool {
        self.run(at, false) >= 3 || self.run(at, true) >= 3
    }

    /// Every cell in a line of three or more.
    pub fn matches(&self) -> Vec<usize> {
        (0..self.cells.len())
            .filter(|&at| self.in_match(at))
            .collect()
    }

    pub fn swap(&mut self, a: usize, b: usize) {
        self.cells.swap(a, b);
    }

    pub fn valid(&self, a: usize, b: usize) -> bool {
        if self.cells[a] < 0 || self.cells[b] < 0 || !self.neighbours(a, b) {
            return false;
        }
        let mut next = self.clone();
        next.swap(a, b);
        next.in_match(a) || next.in_match(b)
    }

    pub fn moves(&self) -> Vec<(usize, usize)> {
        let mut moves = Vec::new();
        for at in 0..self.cells.len() {
            if at % self.wide + 1 < self.wide && self.valid(at, at + 1) {
                moves.push((at, at + 1));
            }
            if at + self.wide < self.cells.len() && self.valid(at, at + self.wide) {
                moves.push((at, at + self.wide));
            }
        }
        moves
    }

    /// The move to show as a hint: the one that clears most of the wanted colors.
    pub fn find_move(&self, wanted: &[i64]) -> Option<(usize, usize)> {
        self.moves()
            .into_iter()
            .rev()
            .max_by_key(|&(a, b)| self.gain(a, b, wanted))
    }

    /// Pieces of the wanted colors that this swap clears at once.
    pub fn gain(&self, a: usize, b: usize, wanted: &[i64]) -> usize {
        let mut next = self.clone();
        next.swap(a, b);
        next.matches()
            .iter()
            .filter(|&&at| wanted.contains(&next.cells[at]))
            .count()
    }

    pub fn clear(&mut self, cells: &[usize]) {
        for &at in cells {
            self.cells[at] = EMPTY;
        }
    }

    /// The top cell of a column.
    pub fn top(&self, x: usize) -> Option<usize> {
        (0..self.tall).find(|y| self.cells[y * self.wide + x] != HOLE)
    }

    /// Drop the pieces and fill the board from above. Returns how many rows each
    /// piece fell. New pieces take the colors of `feed`, column by column, and
    /// are random after that.
    pub fn fall(&mut self, feed: &[i64], random: &mut RandomV1) -> Vec<i64> {
        let mut fell = vec![0; self.cells.len()];
        let mut fresh = Vec::new();
        for x in 0..self.wide {
            let rows: Vec<usize> = (0..self.tall)
                .filter(|y| self.cells[y * self.wide + x] != HOLE)
                .collect();
            let pieces: Vec<(usize, i64)> = rows
                .iter()
                .map(|&y| (y, self.cells[y * self.wide + x]))
                .filter(|(_, color)| *color != EMPTY)
                .collect();
            let missing = rows.len() - pieces.len();
            for (index, &y) in rows.iter().enumerate() {
                let at = y * self.wide + x;
                if index < missing {
                    self.cells[at] = EMPTY;
                    fell[at] = (y - rows[0] + missing - index) as i64;
                    fresh.push(at);
                } else {
                    let (from, color) = pieces[index - missing];
                    self.cells[at] = color;
                    fell[at] = (y - from) as i64;
                }
            }
        }
        for (index, at) in fresh.into_iter().enumerate() {
            self.cells[at] = feed
                .get(index)
                .copied()
                .unwrap_or_else(|| self.palette[random.below(self.palette.len() as u32) as usize]);
        }
        fell
    }

    /// Mix the pieces until there is a move and no match.
    pub fn shuffle(&mut self, random: &mut RandomV1) {
        let places: Vec<usize> = (0..self.cells.len())
            .filter(|&at| self.cells[at] >= 0)
            .collect();
        for _ in 0..400 {
            for index in (1..places.len()).rev() {
                self.cells.swap(
                    places[index],
                    places[random.below(index as u32 + 1) as usize],
                );
            }
            if self.matches().is_empty() && !self.moves().is_empty() {
                return;
            }
        }
        // These pieces cannot give a playable board, so deal new ones.
        for _ in 0..400 {
            for &at in &places {
                self.cells[at] = EMPTY;
            }
            for &at in &places {
                self.cells[at] = self.quiet_color(at, random);
            }
            if self.matches().is_empty() && !self.moves().is_empty() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::deal;
    use rgine_module_api::Value;

    fn levels() -> Vec<Value> {
        let scene: Value = include_str!("../../scenes/monsters.json")
            .parse()
            .expect("scene");
        scene["data"]["levels"].as_array().expect("levels").clone()
    }

    /// Play one swap to the end and return what was cleared.
    fn play(
        board: &mut Board,
        a: usize,
        b: usize,
        feed: &[i64],
        random: &mut RandomV1,
    ) -> Vec<i64> {
        board.swap(a, b);
        let mut cleared = Vec::new();
        loop {
            let gone = board.matches();
            if gone.is_empty() {
                return cleared;
            }
            cleared.extend(gone.iter().map(|&at| board.cells[at]));
            board.clear(&gone);
            board.fall(feed, random);
        }
    }

    /// A player who looks for wanted monsters on `care` of 100 moves and takes
    /// any move otherwise. Returns the moves left, or none after a loss.
    fn round(level: &Value, care: u32, random: &mut RandomV1) -> Option<i64> {
        let (mut board, mut moves, mut goals) = deal(level, random);
        while moves > 0 {
            if board.moves().is_empty() {
                board.shuffle(random);
            }
            let wanted: Vec<i64> = goals
                .iter()
                .filter(|goal| goal[1] > 0)
                .map(|goal| goal[0])
                .collect();
            let choices = board.moves();
            let careful = random.below(100) < care;
            let most = choices
                .iter()
                .map(|&(a, b)| board.gain(a, b, &wanted))
                .max()?;
            let picks: Vec<_> = choices
                .into_iter()
                .filter(|&(a, b)| !careful || board.gain(a, b, &wanted) == most)
                .collect();
            let (a, b) = picks[random.below(picks.len() as u32) as usize];
            moves -= 1;
            for color in play(&mut board, a, b, &[], random) {
                for goal in &mut goals {
                    goal[1] -= i64::from(goal[0] == color);
                }
            }
            if goals.iter().all(|goal| goal[1] <= 0) {
                return Some(moves);
            }
        }
        None
    }

    #[test]
    fn the_lesson_works_with_any_new_pieces() {
        let level = &levels()[0];
        for seed in 0..500 {
            let mut random = RandomV1::new(seed);
            let (mut board, _, _) = deal(level, &mut random);
            assert!(board.matches().is_empty(), "seed {seed}");
            for (index, step) in level["lesson"]
                .as_array()
                .expect("lesson")
                .iter()
                .enumerate()
            {
                let cell = |key: &str| {
                    let [x, y] = [0, 1].map(|axis| step[key][axis].as_u64().map(|v| v as usize));
                    Some(y? * board.wide + x?)
                };
                let (Some(from), Some(to)) = (cell("from"), cell("to")) else {
                    continue;
                };
                let feed = colors(step["refill"].as_str().expect("refill"));
                let color = board.cells[from];
                assert!(board.valid(from, to), "step {index}, seed {seed}");
                let cleared = play(&mut board, from, to, &feed, &mut random);
                assert_eq!(cleared, vec![color; 3], "step {index}, seed {seed}");
            }
            assert!(!board.moves().is_empty());
        }
    }

    #[test]
    fn only_swaps_that_match_are_valid() {
        let mut random = RandomV1::new(1);
        let board = Board::new(&["rgr", "org", "gbo"], "rgob", &mut random);
        assert!(board.valid(1, 4), "the middle red moves up");
        assert!(!board.valid(0, 1));
        assert!(!board.valid(0, 4), "a diagonal is not a move");
        assert_eq!(board.moves(), [(1, 4)]);
    }

    #[test]
    fn pieces_fall_through_holes_and_fill_every_cell() {
        let mut random = RandomV1::new(2);
        let mut board = Board::new(&["r", "g", ".", "o"], "rgob", &mut random);
        board.cells = vec![0, 1, HOLE, EMPTY];
        let fell = board.fall(&[], &mut random);
        assert_eq!(board.cells[1..], [0, HOLE, 1]);
        assert!(board.cells[0] >= 0);
        assert_eq!(fell, [1, 1, 0, 2]);
    }

    #[test]
    fn boards_start_and_shuffle_without_matches() {
        for (index, level) in levels().iter().enumerate() {
            for seed in 0..60 {
                let mut random = RandomV1::new(seed);
                let (mut board, _, _) = deal(level, &mut random);
                for _ in 0..2 {
                    assert!(board.matches().is_empty(), "level {}", index + 1);
                    assert!(!board.moves().is_empty(), "level {}", index + 1);
                    board.shuffle(&mut random);
                }
            }
        }
    }

    /// Run with `--nocapture` to see the numbers when you tune a level.
    #[test]
    fn the_first_levels_are_easy_and_the_others_are_not() {
        let rounds = 400;
        for (index, level) in levels().iter().enumerate() {
            let [casual, careful] = [40, 100].map(|care| {
                let mut left = 0;
                let won = (0..rounds)
                    .filter_map(|seed| round(level, care, &mut RandomV1::new(seed * 7919 + 13)))
                    .inspect(|moves| left += moves)
                    .count();
                println!(
                    "level {:2}, care {care:3}: {:3} % won, {:.1} moves left",
                    index + 1,
                    won * 100 / rounds as usize,
                    left as f64 / won.max(1) as f64
                );
                won * 100 / rounds as usize
            });
            if index < 3 {
                assert!(casual >= 95, "level {} must be easy", index + 1);
            } else {
                assert!((30..=88).contains(&careful), "level {}", index + 1);
            }
        }
    }
}
