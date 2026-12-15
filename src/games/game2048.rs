use rand::RngExt;

use crate::cli::Difficulty;
use crate::games::{Canvas, Color, Game, GameInput, GameKind, GameStatus};

pub struct Game2048 {
    board: [[u32; 4]; 4],
    score: u32,
    target_score: u32,
    target_tile: u32,
    moves: u32,
    last_action: String,
    status: GameStatus,
}

impl Game2048 {
    pub fn new(difficulty: Difficulty) -> Self {
        let (target_score, target_tile) = match difficulty {
            Difficulty::Easy => (1500, 256),
            Difficulty::Normal => (4096, 512),
            Difficulty::Hard => (12000, 2048),
        };
        let mut game = Self {
            board: [[0; 4]; 4],
            score: 0,
            target_score,
            target_tile,
            moves: 0,
            last_action: String::new(),
            status: GameStatus::Playing,
        };
        game.reset();
        game
    }

    fn max_tile(&self) -> u32 {
        self.board
            .iter()
            .flat_map(|row| row.iter())
            .copied()
            .max()
            .unwrap_or(0)
    }

    fn spawn_tile(&mut self) {
        let mut empties = Vec::with_capacity(16);
        for (r, row) in self.board.iter().enumerate() {
            for (c, &cell) in row.iter().enumerate() {
                if cell == 0 {
                    empties.push((r, c));
                }
            }
        }
        if empties.is_empty() {
            return;
        }
        let mut rng = rand::rng();
        let (r, c) = empties[rng.random_range(0..empties.len())];
        self.board[r][c] = if rng.random_range(0..10) == 0 { 4 } else { 2 };
    }

    fn has_moves(&self) -> bool {
        for r in 0..4 {
            for c in 0..4 {
                let v = self.board[r][c];
                if v == 0 {
                    return true;
                }
                if c + 1 < 4 && self.board[r][c + 1] == v {
                    return true;
                }
                if r + 1 < 4 && self.board[r + 1][c] == v {
                    return true;
                }
            }
        }
        false
    }

    fn apply_move(&mut self, dir: GameInput) -> bool {
        let mut moved = false;
        let mut gained = 0u32;

        match dir {
            GameInput::Left => {
                for row in &mut self.board {
                    let (next, pts) = slide_line(*row);
                    if next != *row {
                        moved = true;
                        *row = next;
                    }
                    gained += pts;
                }
            }
            GameInput::Right => {
                for row in &mut self.board {
                    let mut rev = *row;
                    rev.reverse();
                    let (mut next, pts) = slide_line(rev);
                    next.reverse();
                    if next != *row {
                        moved = true;
                        *row = next;
                    }
                    gained += pts;
                }
            }
            GameInput::Up => {
                for c in 0..4 {
                    let col = [
                        self.board[0][c],
                        self.board[1][c],
                        self.board[2][c],
                        self.board[3][c],
                    ];
                    let (next, pts) = slide_line(col);
                    if next != col {
                        moved = true;
                        for r in 0..4 {
                            self.board[r][c] = next[r];
                        }
                    }
                    gained += pts;
                }
            }
            GameInput::Down => {
                for c in 0..4 {
                    let col = [
                        self.board[3][c],
                        self.board[2][c],
                        self.board[1][c],
                        self.board[0][c],
                    ];
                    let (next, pts) = slide_line(col);
                    if next != col {
                        moved = true;
                        for r in 0..4 {
                            self.board[3 - r][c] = next[r];
                        }
                    }
                    gained += pts;
                }
            }
            _ => return false,
        }

        let dir_label = match dir {
            GameInput::Left => "LEFT",
            GameInput::Right => "RIGHT",
            GameInput::Up => "UP",
            GameInput::Down => "DOWN",
            _ => return false,
        };

        if moved {
            self.score = self.score.saturating_add(gained);
            self.moves = self.moves.saturating_add(1);
            self.last_action = if gained > 0 {
                format!("{dir_label} (+{gained} pts)")
            } else {
                format!("{dir_label} (slid)")
            };
            self.spawn_tile();
            if self.score >= self.target_score || self.max_tile() >= self.target_tile {
                self.status = GameStatus::Won;
            } else if !self.has_moves() {
                self.status = GameStatus::GameOver;
            }
        } else {
            self.last_action = format!("{dir_label} (blocked)");
        }
        moved
    }
}

fn slide_line(line: [u32; 4]) -> ([u32; 4], u32) {
    let mut compact = [0u32; 4];
    let mut idx = 0;
    for v in line {
        if v != 0 {
            compact[idx] = v;
            idx += 1;
        }
    }

    let mut out = [0u32; 4];
    let mut out_idx = 0;
    let mut i = 0;
    let mut gained = 0;
    while i < idx {
        if i + 1 < idx && compact[i] == compact[i + 1] {
            let merged = compact[i] * 2;
            out[out_idx] = merged;
            gained += merged;
            out_idx += 1;
            i += 2;
        } else {
            out[out_idx] = compact[i];
            out_idx += 1;
            i += 1;
        }
    }
    (out, gained)
}

fn tile_style(value: u32) -> (Color, bool) {
    match value {
        0 => (Color::DarkGrey, false),
        2 => (Color::White, false),
        4 => (Color::Cyan, false),
        8 => (Color::Yellow, false),
        16 => (Color::Green, false),
        32 => (Color::Magenta, false),
        64 => (Color::Red, false),
        128 => (Color::Yellow, true),
        256 => (Color::Green, true),
        512 => (Color::Cyan, true),
        1024 => (Color::Magenta, true),
        _ => (Color::Red, true),
    }
}

impl Game for Game2048 {
    fn kind(&self) -> GameKind {
        GameKind::Game2048
    }

    fn controls_hint(&self) -> &'static str {
        "Arrows/WASD/HJKL: Slide & Merge Tiles"
    }

    fn objective(&self) -> String {
        format!(
            "Reach {} pts or merge a {} tile to pass matrix verification.",
            self.target_score, self.target_tile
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

    fn handle_input(&mut self, input: GameInput) {
        if self.status != GameStatus::Playing {
            return;
        }
        match input {
            GameInput::Up | GameInput::Down | GameInput::Left | GameInput::Right => {
                self.apply_move(input);
            }
            GameInput::Restart => self.reset(),
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.board = [[0; 4]; 4];
        self.score = 0;
        self.moves = 0;
        self.last_action = "READY".to_string();
        self.status = GameStatus::Playing;
        self.spawn_tile();
        self.spawn_tile();
    }

    fn render(&self, canvas: &mut Canvas) {
        canvas.clear();

        // 4x4 ASCII grid centered left: width 29, height 9 (at x=5, y=3)
        let ox = 5usize;
        let oy = 3usize;
        let horiz = "+------+------+------+------+";

        for (r, row) in self.board.iter().enumerate() {
            let y = oy + r * 2;
            canvas.put_str(ox, y, horiz, Color::DarkGrey, false);
            for (c, &val) in row.iter().enumerate() {
                let cx = ox + c * 7;
                canvas.set(cx, y + 1, '|', Color::DarkGrey, false);
                if val > 0 {
                    let (fg, bold) = tile_style(val);
                    let text = format!("{val:^6}");
                    canvas.put_str(cx + 1, y + 1, &text, fg, bold);
                } else {
                    canvas.put_str(cx + 1, y + 1, "  .   ", Color::DarkGrey, false);
                }
            }
            canvas.set(ox + 28, y + 1, '|', Color::DarkGrey, false);
        }
        canvas.put_str(ox, oy + 8, horiz, Color::DarkGrey, false);

        // Right-side telemetry panel
        let px = 39usize;
        let py = 1usize;
        let pw = 33usize;
        let ph = 14usize;
        canvas.draw_box(px, py, pw, ph, Color::Cyan);
        canvas.put_str(px + 2, py, "[ MATRIX TELEMETRY ]", Color::Cyan, true);

        let max_tile = self.max_tile();
        canvas.put_str(
            px + 2,
            py + 2,
            &format!("MAX TILE   : {max_tile:>6} / {:<4}", self.target_tile),
            Color::White,
            false,
        );
        canvas.put_str(
            px + 2,
            py + 4,
            &format!("SCORE      : {:>6} / {:<5}", self.score, self.target_score),
            Color::White,
            false,
        );
        canvas.put_str(
            px + 2,
            py + 6,
            &format!("MOVES      : {:>6}", self.moves),
            Color::White,
            false,
        );
        canvas.put_str_clipped(
            px + 2,
            py + 8,
            29,
            &format!("LAST       : {}", self.last_action),
            Color::Yellow,
            false,
        );

        let pct = if self.status == GameStatus::Won {
            100usize
        } else {
            ((u64::from(self.score) * 100) / u64::from(self.target_score.max(1))).min(100) as usize
        };
        let bar_w = 20usize;
        let filled = (pct * bar_w) / 100;
        let bar = format!(
            "[{}{}] {:>3}%",
            "#".repeat(filled),
            ".".repeat(bar_w - filled),
            pct
        );
        canvas.put_str(px + 2, py + 10, &bar, Color::Green, true);
        canvas.put_str(
            px + 2,
            py + 12,
            "Combine equal tiles to pass.",
            Color::DarkGrey,
            false,
        );
    }

    fn extra_status(&self) -> String {
        format!("MAX: {}", self.max_tile())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slides_and_merges_once_per_pair() {
        assert_eq!(slide_line([2, 2, 4, 0]), ([4, 4, 0, 0], 4));
        assert_eq!(slide_line([2, 2, 2, 2]), ([4, 4, 0, 0], 8));
        assert_eq!(slide_line([0, 2, 0, 2]), ([4, 0, 0, 0], 4));
        assert_eq!(slide_line([4, 2, 4, 2]), ([4, 2, 4, 2], 0));
    }

    #[test]
    fn detects_game_over_when_no_merges_remain() {
        let mut game = Game2048::new(Difficulty::Normal);
        game.board = [[2, 4, 2, 4], [4, 2, 4, 2], [2, 4, 2, 4], [4, 2, 4, 2]];
        assert!(!game.has_moves());

        game.board[3][3] = 4;
        assert!(game.has_moves());
    }

    #[test]
    fn wins_when_target_tile_merged() {
        let mut game = Game2048::new(Difficulty::Easy);
        game.board = [[128, 128, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]];
        game.apply_move(GameInput::Left);
        assert_eq!(game.max_tile(), 256);
        assert_eq!(game.status(), GameStatus::Won);
        assert!(game.last_action.contains("LEFT") && game.last_action.contains("+256"));

        // Progress bar should read 100% on victory even when won via target_tile
        let mut canvas = Canvas::new(crate::games::CANVAS_WIDTH, crate::games::CANVAS_HEIGHT);
        game.render(&mut canvas);
        let row11: String = (0..canvas.width)
            .map(|x| canvas.get(x, 11).unwrap().ch)
            .collect();
        assert!(row11.contains("100%"));
    }

    #[test]
    fn reports_blocked_swipe_in_last_action() {
        let mut game = Game2048::new(Difficulty::Normal);
        game.board = [[2, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]];
        assert!(!game.apply_move(GameInput::Left));
        assert!(game.last_action.contains("blocked"));
    }
}
