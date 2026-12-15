pub mod game2048;
pub mod mastermind;
pub mod minesweeper;
pub mod othello;
pub mod sokoban;
pub mod sudoku;

use rand::seq::SliceRandom;

use crate::cli::Difficulty;

pub const CANVAS_WIDTH: usize = 76;
pub const CANVAS_HEIGHT: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Default,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
    DarkGrey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub fg: Color,
    pub bold: bool,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            fg: Color::Default,
            bold: false,
        }
    }
}

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    cells: Vec<Cell>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            cells: vec![Cell::default(); width * height],
        }
    }

    pub fn clear(&mut self) {
        self.cells.fill(Cell::default());
    }

    pub fn copy_from(&mut self, other: &Canvas) {
        debug_assert_eq!(self.width, other.width);
        debug_assert_eq!(self.height, other.height);
        self.cells.copy_from_slice(&other.cells);
    }

    pub fn set(&mut self, x: usize, y: usize, ch: char, fg: Color, bold: bool) {
        if x < self.width && y < self.height {
            self.cells[y * self.width + x] = Cell { ch, fg, bold };
        }
    }

    pub fn get(&self, x: usize, y: usize) -> Option<Cell> {
        if x < self.width && y < self.height {
            Some(self.cells[y * self.width + x])
        } else {
            None
        }
    }

    pub fn put_str(&mut self, x: usize, y: usize, s: &str, fg: Color, bold: bool) {
        if y >= self.height {
            return;
        }
        for (i, ch) in s.chars().enumerate() {
            let cx = x + i;
            if cx >= self.width {
                break;
            }
            self.set(cx, y, ch, fg, bold);
        }
    }

    pub fn put_str_clipped(
        &mut self,
        x: usize,
        y: usize,
        max_w: usize,
        s: &str,
        fg: Color,
        bold: bool,
    ) {
        if y >= self.height || max_w == 0 {
            return;
        }
        for (i, ch) in s.chars().take(max_w).enumerate() {
            let cx = x + i;
            if cx >= self.width {
                break;
            }
            self.set(cx, y, ch, fg, bold);
        }
    }

    pub fn fill_rect(&mut self, x: usize, y: usize, w: usize, h: usize, cell: Cell) {
        for dy in 0..h {
            for dx in 0..w {
                self.set(x + dx, y + dy, cell.ch, cell.fg, cell.bold);
            }
        }
    }

    pub fn draw_box(&mut self, x: usize, y: usize, w: usize, h: usize, fg: Color) {
        if w < 2 || h < 2 {
            return;
        }
        let x2 = x + w - 1;
        let y2 = y + h - 1;

        self.set(x, y, '+', fg, false);
        self.set(x2, y, '+', fg, false);
        self.set(x, y2, '+', fg, false);
        self.set(x2, y2, '+', fg, false);

        for cx in (x + 1)..x2 {
            self.set(cx, y, '-', fg, false);
            self.set(cx, y2, '-', fg, false);
        }
        for cy in (y + 1)..y2 {
            self.set(x, cy, '|', fg, false);
            self.set(x2, cy, '|', fg, false);
        }
    }

    pub fn blit(&mut self, dst_x: usize, dst_y: usize, src: &Canvas) {
        for sy in 0..src.height {
            for sx in 0..src.width {
                if let Some(cell) = src.get(sx, sy) {
                    self.set(dst_x + sx, dst_y + sy, cell.ch, cell.fg, cell.bold);
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameInput {
    Up,
    Down,
    Left,
    Right,
    Action,
    Secondary,
    Undo,
    Backspace,
    Digit(u8),
    Restart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameStatus {
    Playing,
    Won,
    GameOver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameKind {
    Game2048,
    Minesweeper,
    Sokoban,
    Sudoku,
    Mastermind,
    Othello,
}

impl GameKind {
    pub const ALL: &'static [GameKind] = &[
        GameKind::Game2048,
        GameKind::Minesweeper,
        GameKind::Sokoban,
        GameKind::Sudoku,
        GameKind::Mastermind,
        GameKind::Othello,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::Game2048 => "2048",
            Self::Minesweeper => "minesweeper",
            Self::Sokoban => "sokoban",
            Self::Sudoku => "sudoku",
            Self::Mastermind => "mastermind",
            Self::Othello => "othello",
        }
    }

    pub fn from_slug(s: &str) -> Option<Self> {
        match s {
            "2048" | "game2048" => Some(Self::Game2048),
            "minesweeper" | "mine" => Some(Self::Minesweeper),
            "sokoban" | "box" => Some(Self::Sokoban),
            "sudoku" => Some(Self::Sudoku),
            "mastermind" | "codebreaker" | "bulls" => Some(Self::Mastermind),
            "othello" | "reversi" => Some(Self::Othello),
            _ => None,
        }
    }

    pub fn codename(self) -> &'static str {
        match self {
            Self::Game2048 => "MATRIX_MERGE",
            Self::Minesweeper => "SECTOR_SWEEP",
            Self::Sokoban => "CARGO_ALIGN",
            Self::Sudoku => "LOGIC_MATRIX",
            Self::Mastermind => "CIPHER_BREAK",
            Self::Othello => "BOARD_CONTROL",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Game2048 => "ASCII 2048 - turn-based tile sliding and merging puzzle",
            Self::Minesweeper => "ASCII Minesweeper - logical minefield deduction with coordinates",
            Self::Sokoban => "ASCII Sokoban - multi-level box-pushing spatial planner with undo",
            Self::Sudoku => "ASCII Sudoku - randomized unique-solution 9x9 constraint puzzle",
            Self::Mastermind => "ASCII Mastermind - multi-round Bulls & Cows digit codebreaker",
            Self::Othello => "ASCII Othello - 8x8 adversarial board strategy vs Gateway AI",
        }
    }
}

pub trait Game {
    fn kind(&self) -> GameKind;
    fn controls_hint(&self) -> &'static str;
    fn objective(&self) -> String;
    fn score(&self) -> u32;
    fn target_score(&self) -> u32;
    fn status(&self) -> GameStatus;
    fn handle_input(&mut self, input: GameInput);
    fn reset(&mut self);
    fn render(&self, canvas: &mut Canvas);

    fn extra_status(&self) -> String {
        String::new()
    }
}

pub fn pick_from_pool(pool: &[GameKind], exclude: Option<GameKind>) -> GameKind {
    let mut rng = rand::thread_rng();
    let effective = if pool.is_empty() { GameKind::ALL } else { pool };
    let candidates: Vec<GameKind> = effective
        .iter()
        .copied()
        .filter(|k| Some(*k) != exclude)
        .collect();
    if let Some(&picked) = candidates.choose(&mut rng) {
        picked
    } else {
        *effective.choose(&mut rng).unwrap_or(&GameKind::Game2048)
    }
}

pub fn create_game(kind: GameKind, difficulty: Difficulty) -> Box<dyn Game> {
    match kind {
        GameKind::Game2048 => Box::new(game2048::Game2048::new(difficulty)),
        GameKind::Minesweeper => Box::new(minesweeper::MinesweeperGame::new(difficulty)),
        GameKind::Sokoban => Box::new(sokoban::SokobanGame::new(difficulty)),
        GameKind::Sudoku => Box::new(sudoku::SudokuGame::new(difficulty)),
        GameKind::Mastermind => Box::new(mastermind::MastermindGame::new(difficulty)),
        GameKind::Othello => Box::new(othello::OthelloGame::new(difficulty)),
    }
}
