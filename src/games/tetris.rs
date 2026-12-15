use rand::seq::SliceRandom;

use crate::cli::Difficulty;
use crate::games::{Canvas, Color, Game, GameInput, GameKind, GameStatus};

const BOARD_W: usize = 10;
const BOARD_H: usize = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PieceKind {
    I,
    O,
    T,
    S,
    Z,
    J,
    L,
}

impl PieceKind {
    const ALL: [PieceKind; 7] = [
        Self::I,
        Self::O,
        Self::T,
        Self::S,
        Self::Z,
        Self::J,
        Self::L,
    ];

    fn color(self) -> Color {
        match self {
            Self::I => Color::Cyan,
            Self::O => Color::Yellow,
            Self::T => Color::Magenta,
            Self::S => Color::Green,
            Self::Z => Color::Red,
            Self::J => Color::Blue,
            Self::L => Color::White,
        }
    }

    fn blocks(self, rot: u8) -> [(i32, i32); 4] {
        let base = match self {
            Self::I => [(0, 1), (1, 1), (2, 1), (3, 1)],
            Self::O => [(1, 0), (2, 0), (1, 1), (2, 1)],
            Self::T => [(1, 0), (0, 1), (1, 1), (2, 1)],
            Self::S => [(1, 0), (2, 0), (0, 1), (1, 1)],
            Self::Z => [(0, 0), (1, 0), (1, 1), (2, 1)],
            Self::J => [(0, 0), (0, 1), (1, 1), (2, 1)],
            Self::L => [(2, 0), (0, 1), (1, 1), (2, 1)],
        };
        if self == Self::O {
            return base;
        }
        let dim = if self == Self::I { 4 } else { 3 };
        let mut pts = base;
        for _ in 0..(rot % 4) {
            for p in &mut pts {
                let (x, y) = *p;
                *p = (dim - 1 - y, x);
            }
        }
        pts
    }
}

#[derive(Debug, Clone, Copy)]
struct ActivePiece {
    kind: PieceKind,
    rot: u8,
    x: i32,
    y: i32,
}

impl ActivePiece {
    fn cells(self) -> [(i32, i32); 4] {
        let mut pts = self.kind.blocks(self.rot);
        for p in &mut pts {
            p.0 += self.x;
            p.1 += self.y;
        }
        pts
    }
}

pub struct TetrisGame {
    difficulty: Difficulty,
    board: [[Option<Color>; BOARD_W]; BOARD_H],
    bag: Vec<PieceKind>,
    active: ActivePiece,
    next: PieceKind,
    score: u32,
    target_score: u32,
    lines: u32,
    level: u32,
    tick_counter: u32,
    status: GameStatus,
}

impl TetrisGame {
    pub fn new(difficulty: Difficulty) -> Self {
        let target_score = match difficulty {
            Difficulty::Easy => 400,
            Difficulty::Normal => 1500,
            Difficulty::Hard => 4000,
        };
        let mut game = Self {
            difficulty,
            board: [[None; BOARD_W]; BOARD_H],
            bag: Vec::new(),
            active: ActivePiece {
                kind: PieceKind::T,
                rot: 0,
                x: 3,
                y: 0,
            },
            next: PieceKind::I,
            score: 0,
            target_score,
            lines: 0,
            level: 1,
            tick_counter: 0,
            status: GameStatus::Playing,
        };
        game.reset();
        game
    }

    fn draw_from_bag(&mut self) -> PieceKind {
        if self.bag.is_empty() {
            self.bag.extend_from_slice(&PieceKind::ALL);
            let mut rng = rand::thread_rng();
            self.bag.shuffle(&mut rng);
        }
        self.bag.pop().unwrap_or(PieceKind::T)
    }

    fn fits(&self, piece: ActivePiece) -> bool {
        for (x, y) in piece.cells() {
            if x < 0 || x >= BOARD_W as i32 || y >= BOARD_H as i32 {
                return false;
            }
            if y >= 0 && self.board[y as usize][x as usize].is_some() {
                return false;
            }
        }
        true
    }

    fn spawn_next(&mut self) {
        let kind = self.next;
        self.next = self.draw_from_bag();
        let candidate = ActivePiece {
            kind,
            rot: 0,
            x: 3,
            y: 0,
        };
        if self.fits(candidate) {
            self.active = candidate;
        } else {
            self.active = candidate;
            self.status = GameStatus::GameOver;
        }
    }

    fn try_move(&mut self, dx: i32, dy: i32) -> bool {
        let mut moved = self.active;
        moved.x += dx;
        moved.y += dy;
        if self.fits(moved) {
            self.active = moved;
            true
        } else {
            false
        }
    }

    fn try_rotate(&mut self, delta: u8) {
        let mut rotated = self.active;
        rotated.rot = (rotated.rot + delta) % 4;
        for kick_x in [0, -1, 1, -2, 2] {
            let mut test = rotated;
            test.x += kick_x;
            if self.fits(test) {
                self.active = test;
                return;
            }
        }
    }

    fn ghost_y(&self) -> i32 {
        let mut ghost = self.active;
        while {
            let mut next = ghost;
            next.y += 1;
            self.fits(next)
        } {
            ghost.y += 1;
        }
        ghost.y
    }

    fn lock_piece(&mut self) {
        let color = self.active.kind.color();
        for (x, y) in self.active.cells() {
            if y >= 0 && (y as usize) < BOARD_H && x >= 0 && (x as usize) < BOARD_W {
                self.board[y as usize][x as usize] = Some(color);
            }
        }

        let mut cleared = 0u32;
        let mut write_row = BOARD_H;
        for read_row in (0..BOARD_H).rev() {
            if self.board[read_row].iter().all(Option::is_some) {
                cleared += 1;
            } else {
                write_row -= 1;
                self.board[write_row] = self.board[read_row];
            }
        }
        for row in self.board.iter_mut().take(write_row) {
            *row = [None; BOARD_W];
        }

        if cleared > 0 {
            let base_pts = match cleared {
                1 => 100,
                2 => 300,
                3 => 500,
                _ => 800,
            };
            self.score += base_pts * self.level;
            self.lines += cleared;
            self.level = 1 + (self.lines / 6);
        }

        if self.score >= self.target_score {
            self.status = GameStatus::Won;
        } else {
            self.spawn_next();
        }
    }

    fn gravity_ticks(&self) -> u32 {
        let base: u32 = match self.difficulty {
            Difficulty::Easy => 8,
            Difficulty::Normal => 6,
            Difficulty::Hard => 4,
        };
        base.saturating_sub(self.level.saturating_sub(1)).max(2)
    }
}

impl Game for TetrisGame {
    fn kind(&self) -> GameKind {
        GameKind::Tetris
    }

    fn controls_hint(&self) -> &'static str {
        "A/D:Move | W:Rotate | F:CCW | Space:Drop"
    }

    fn objective(&self) -> String {
        format!(
            "Reach {} pts by clearing tetromino lines to unlock shell.",
            self.target_score
        )
    }

    fn score(&self) -> u32 {
        self.score
    }

    fn target_score(&self) -> u32 {
        self.target_score
    }

    fn status(&self) -> GameStatus {
        self.status
    }

    fn tick_interval_ms(&self) -> u64 {
        80
    }

    fn handle_input(&mut self, input: GameInput) {
        if self.status != GameStatus::Playing {
            return;
        }
        match input {
            GameInput::Left => {
                self.try_move(-1, 0);
            }
            GameInput::Right => {
                self.try_move(1, 0);
            }
            GameInput::Down => {
                if self.try_move(0, 1) {
                    self.score += 1;
                    if self.score >= self.target_score {
                        self.status = GameStatus::Won;
                    }
                } else {
                    self.lock_piece();
                }
                self.tick_counter = 0;
            }
            GameInput::Up => self.try_rotate(1),
            GameInput::Secondary => self.try_rotate(3),
            GameInput::Action => {
                let mut dropped = 0u32;
                while self.try_move(0, 1) {
                    dropped += 1;
                }
                self.score += dropped * 2;
                self.lock_piece();
                self.tick_counter = 0;
            }
            GameInput::Restart => self.reset(),
        }
    }

    fn tick(&mut self) {
        if self.status != GameStatus::Playing {
            return;
        }
        self.tick_counter += 1;
        if self.tick_counter >= self.gravity_ticks() {
            self.tick_counter = 0;
            if !self.try_move(0, 1) {
                self.lock_piece();
            }
        }
    }

    fn reset(&mut self) {
        self.board = [[None; BOARD_W]; BOARD_H];
        self.bag.clear();
        self.score = 0;
        self.lines = 0;
        self.level = 1;
        self.tick_counter = 0;
        self.status = GameStatus::Playing;
        self.next = self.draw_from_bag();
        self.spawn_next();
    }

    fn render(&self, canvas: &mut Canvas) {
        canvas.clear();

        // Center playfield: x=27, y=0, w=22 (10*2+2), h=16 (14+2)
        let bx = 27usize;
        let by = 0usize;
        canvas.draw_box(bx, by, BOARD_W * 2 + 2, BOARD_H + 2, Color::Cyan);

        // Draw locked blocks
        for (r, row) in self.board.iter().enumerate() {
            for (c, &cell) in row.iter().enumerate() {
                let cx = bx + 1 + c * 2;
                let cy = by + 1 + r;
                if let Some(fg) = cell {
                    canvas.put_str(cx, cy, "[]", fg, false);
                } else {
                    canvas.put_str(cx, cy, " .", Color::DarkGrey, false);
                }
            }
        }

        // Draw ghost piece
        let gy = self.ghost_y();
        let ghost = ActivePiece {
            y: gy,
            ..self.active
        };
        for (x, y) in ghost.cells() {
            if y >= 0 && (y as usize) < BOARD_H && x >= 0 && (x as usize) < BOARD_W {
                let cx = bx + 1 + (x as usize) * 2;
                let cy = by + 1 + (y as usize);
                canvas.put_str(cx, cy, "..", Color::DarkGrey, false);
            }
        }

        // Draw active piece
        let active_fg = self.active.kind.color();
        for (x, y) in self.active.cells() {
            if y >= 0 && (y as usize) < BOARD_H && x >= 0 && (x as usize) < BOARD_W {
                let cx = bx + 1 + (x as usize) * 2;
                let cy = by + 1 + (y as usize);
                canvas.put_str(cx, cy, "[]", active_fg, true);
            }
        }

        // Left stats box
        let lx = 2usize;
        canvas.draw_box(lx, 1, 22, 13, Color::DarkGrey);
        canvas.put_str(lx + 2, 1, "[ BLOCK METRICS ]", Color::White, true);
        canvas.put_str(lx + 2, 3, &format!("LEVEL  : {:>6}", self.level), Color::White, false);
        canvas.put_str(lx + 2, 5, &format!("LINES  : {:>6}", self.lines), Color::White, false);
        canvas.put_str(lx + 2, 7, &format!("SCORE  : {:>6}", self.score), Color::Green, true);
        canvas.put_str(
            lx + 2,
            9,
            &format!("TARGET : {:>6}", self.target_score),
            Color::Yellow,
            false,
        );
        let pct = ((self.score as f64 / self.target_score.max(1) as f64).min(1.0) * 100.0) as u32;
        let filled = ((pct as usize) * 14) / 100;
        canvas.put_str(
            lx + 2,
            11,
            &format!("[{}{}]", "#".repeat(filled), ".".repeat(14 - filled)),
            Color::Green,
            false,
        );

        // Right next-piece box
        let rx = 52usize;
        canvas.draw_box(rx, 1, 22, 13, Color::DarkGrey);
        canvas.put_str(rx + 2, 1, "[ NEXT BLOCK ]", Color::White, true);
        let next_fg = self.next.color();
        for (px, py) in self.next.blocks(0) {
            let cx = rx + 6 + (px as usize) * 2;
            let cy = 4 + (py as usize);
            canvas.put_str(cx, cy, "[]", next_fg, true);
        }
        canvas.put_str(rx + 2, 8, "1 Line  : 100xL", Color::DarkGrey, false);
        canvas.put_str(rx + 2, 9, "2 Lines : 300xL", Color::DarkGrey, false);
        canvas.put_str(rx + 2, 10, "3 Lines : 500xL", Color::DarkGrey, false);
        canvas.put_str(rx + 2, 11, "4 Lines : 800xL", Color::Yellow, false);
    }

    fn extra_status(&self) -> String {
        format!("LVL: {} | LINES: {}", self.level, self.lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clears_full_row_and_awards_score() {
        let mut game = TetrisGame::new(Difficulty::Normal);
        game.board[BOARD_H - 1].fill(Some(Color::Cyan));
        game.active = ActivePiece {
            kind: PieceKind::O,
            rot: 0,
            x: 3,
            y: 0,
        };
        game.lock_piece();
        assert_eq!(game.lines, 1);
        assert_eq!(game.score, 100);
        assert!(game.board[BOARD_H - 1].iter().all(Option::is_none));
    }

    #[test]
    fn wall_kick_rotates_near_wall() {
        let mut game = TetrisGame::new(Difficulty::Normal);
        game.active = ActivePiece {
            kind: PieceKind::I,
            rot: 1,
            x: -2,
            y: 3,
        };
        assert!(game.fits(game.active));
        game.try_rotate(1);
        assert_eq!(game.active.rot, 2);
        assert!(game.fits(game.active));
    }
}
