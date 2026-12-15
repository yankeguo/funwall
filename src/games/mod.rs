pub mod breakout;
pub mod game2048;
pub mod invaders;
pub mod minesweeper;
pub mod snake;
pub mod tetris;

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

    pub fn put_centered(&mut self, y: usize, s: &str, fg: Color, bold: bool) {
        let len = s.chars().count();
        let x = self.width.saturating_sub(len) / 2;
        self.put_str(x, y, s, fg, bold);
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
    Snake,
    Game2048,
    Tetris,
    Minesweeper,
    Invaders,
    Breakout,
}

impl GameKind {
    pub const ALL: &'static [GameKind] = &[
        GameKind::Snake,
        GameKind::Game2048,
        GameKind::Tetris,
        GameKind::Minesweeper,
        GameKind::Invaders,
        GameKind::Breakout,
    ];

    pub fn slug(&self) -> &'static str {
        match self {
            Self::Snake => "snake",
            Self::Game2048 => "2048",
            Self::Tetris => "tetris",
            Self::Minesweeper => "minesweeper",
            Self::Invaders => "invaders",
            Self::Breakout => "breakout",
        }
    }

    pub fn from_slug(s: &str) -> Option<Self> {
        match s {
            "snake" => Some(Self::Snake),
            "2048" | "game2048" => Some(Self::Game2048),
            "tetris" => Some(Self::Tetris),
            "minesweeper" | "mine" => Some(Self::Minesweeper),
            "invaders" | "space-invaders" => Some(Self::Invaders),
            "breakout" | "arkanoid" => Some(Self::Breakout),
            _ => None,
        }
    }

    pub fn codename(&self) -> &'static str {
        match self {
            Self::Snake => "SERPENT_VERIFY",
            Self::Game2048 => "MATRIX_MERGE",
            Self::Tetris => "BLOCK_ALIGN",
            Self::Minesweeper => "SECTOR_SWEEP",
            Self::Invaders => "ORBITAL_DEFENSE",
            Self::Breakout => "FIREWALL_BREACH",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            Self::Snake => "ASCII Snake - collect food pellets without hitting walls or tail",
            Self::Game2048 => "ASCII 2048 - slide and merge tiles to hit the score threshold",
            Self::Tetris => "ASCII Tetris - stack and clear falling tetromino lines",
            Self::Minesweeper => "ASCII Minesweeper - deduce and clear all safe sectors",
            Self::Invaders => "ASCII Space Invaders - defend Earth from descending alien waves",
            Self::Breakout => "ASCII Breakout - smash through multi-layer firewall bricks",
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
    fn tick_interval_ms(&self) -> u64;
    fn handle_input(&mut self, input: GameInput);
    fn tick(&mut self);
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
        *effective.choose(&mut rng).unwrap_or(&GameKind::Snake)
    }
}

pub fn create_game(kind: GameKind, difficulty: Difficulty) -> Box<dyn Game> {
    match kind {
        GameKind::Snake => Box::new(snake::SnakeGame::new(difficulty)),
        GameKind::Game2048 => Box::new(game2048::Game2048::new(difficulty)),
        GameKind::Tetris => Box::new(tetris::TetrisGame::new(difficulty)),
        GameKind::Minesweeper => Box::new(minesweeper::MinesweeperGame::new(difficulty)),
        GameKind::Invaders => Box::new(invaders::InvadersGame::new(difficulty)),
        GameKind::Breakout => Box::new(breakout::BreakoutGame::new(difficulty)),
    }
}
