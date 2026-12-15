use std::collections::VecDeque;

use rand::seq::SliceRandom;

use crate::cli::Difficulty;
use crate::games::{Canvas, Color, Game, GameInput, GameKind, GameStatus};

const COLS: usize = 16;
const ROWS: usize = 12;

#[derive(Debug, Clone, Copy, Default)]
struct Tile {
    mine: bool,
    revealed: bool,
    flagged: bool,
    adjacent: u8,
}

pub struct MinesweeperGame {
    grid: [[Tile; COLS]; ROWS],
    mine_count: usize,
    generated: bool,
    cursor_x: usize,
    cursor_y: usize,
    revealed_safe: usize,
    flags_placed: usize,
    hit_mine: Option<(usize, usize)>,
    score: u32,
    target_score: u32,
    status: GameStatus,
}

impl MinesweeperGame {
    pub fn new(difficulty: Difficulty) -> Self {
        let mine_count = match difficulty {
            Difficulty::Easy => 14,
            Difficulty::Normal => 24,
            Difficulty::Hard => 36,
        };
        let safe_cells = COLS * ROWS - mine_count;
        let mut game = Self {
            grid: [[Tile::default(); COLS]; ROWS],
            mine_count,
            generated: false,
            cursor_x: COLS / 2,
            cursor_y: ROWS / 2,
            revealed_safe: 0,
            flags_placed: 0,
            hit_mine: None,
            score: 0,
            target_score: (safe_cells as u32) * 10,
            status: GameStatus::Playing,
        };
        game.reset();
        game
    }

    fn generate_mines(&mut self, safe_x: usize, safe_y: usize) {
        let mut candidates = Vec::with_capacity(COLS * ROWS);
        for r in 0..ROWS {
            for c in 0..COLS {
                let dx = c.abs_diff(safe_x);
                let dy = r.abs_diff(safe_y);
                if dx <= 1 && dy <= 1 {
                    continue;
                }
                candidates.push((c, r));
            }
        }
        let mut rng = rand::thread_rng();
        candidates.shuffle(&mut rng);
        debug_assert!(self.mine_count <= candidates.len());
        for &(c, r) in candidates.iter().take(self.mine_count) {
            self.grid[r][c].mine = true;
        }
        self.compute_adjacencies();
        self.generated = true;
    }

    fn compute_adjacencies(&mut self) {
        for r in 0..ROWS {
            for c in 0..COLS {
                if self.grid[r][c].mine {
                    self.grid[r][c].adjacent = 0;
                    continue;
                }
                let mut count = 0u8;
                for &(nx, ny) in neighbors(c, r).as_slice() {
                    if self.grid[ny][nx].mine {
                        count += 1;
                    }
                }
                self.grid[r][c].adjacent = count;
            }
        }
    }

    fn reveal_cell(&mut self, x: usize, y: usize) {
        if !self.generated {
            self.generate_mines(x, y);
        }

        let tile = self.grid[y][x];
        if tile.flagged {
            return;
        }

        // Chord reveal on an already-revealed numbered tile
        if tile.revealed {
            if tile.adjacent > 0 {
                let adj = neighbors(x, y);
                let adj_flags = adj
                    .as_slice()
                    .iter()
                    .filter(|&&(nx, ny)| self.grid[ny][nx].flagged)
                    .count() as u8;
                if adj_flags == tile.adjacent {
                    for &(nx, ny) in adj.as_slice() {
                        if !self.grid[ny][nx].revealed && !self.grid[ny][nx].flagged {
                            self.reveal_single_or_flood(nx, ny);
                            if self.status != GameStatus::Playing {
                                return;
                            }
                        }
                    }
                }
            }
            return;
        }

        self.reveal_single_or_flood(x, y);
    }

    fn reveal_single_or_flood(&mut self, start_x: usize, start_y: usize) {
        if self.grid[start_y][start_x].mine {
            self.grid[start_y][start_x].revealed = true;
            self.hit_mine = Some((start_x, start_y));
            self.status = GameStatus::GameOver;
            return;
        }

        let mut queue = VecDeque::new();
        queue.push_back((start_x, start_y));

        while let Some((cx, cy)) = queue.pop_front() {
            if self.grid[cy][cx].revealed || self.grid[cy][cx].flagged || self.grid[cy][cx].mine {
                continue;
            }
            self.grid[cy][cx].revealed = true;
            self.revealed_safe += 1;
            self.score = (self.revealed_safe as u32) * 10;

            if self.grid[cy][cx].adjacent == 0 {
                for &(nx, ny) in neighbors(cx, cy).as_slice() {
                    if !self.grid[ny][nx].revealed && !self.grid[ny][nx].flagged {
                        queue.push_back((nx, ny));
                    }
                }
            }
        }

        let total_safe = COLS * ROWS - self.mine_count;
        if self.revealed_safe >= total_safe {
            self.score = self.target_score;
            self.status = GameStatus::Won;
        }
    }

    fn toggle_flag(&mut self) {
        let tile = &mut self.grid[self.cursor_y][self.cursor_x];
        if tile.revealed {
            return;
        }
        tile.flagged = !tile.flagged;
        if tile.flagged {
            self.flags_placed += 1;
        } else {
            self.flags_placed = self.flags_placed.saturating_sub(1);
        }
    }
}

struct NeighborList {
    coords: [(usize, usize); 8],
    len: usize,
}

impl NeighborList {
    fn as_slice(&self) -> &[(usize, usize)] {
        &self.coords[..self.len]
    }
}

fn neighbors(x: usize, y: usize) -> NeighborList {
    let mut coords = [(0usize, 0usize); 8];
    let mut len = 0usize;
    for dy in -1i32..=1 {
        for dx in -1i32..=1 {
            if dx == 0 && dy == 0 {
                continue;
            }
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx >= 0 && nx < COLS as i32 && ny >= 0 && ny < ROWS as i32 {
                coords[len] = (nx as usize, ny as usize);
                len += 1;
            }
        }
    }
    NeighborList { coords, len }
}

fn number_color(n: u8) -> Color {
    match n {
        1 => Color::Cyan,
        2 => Color::Green,
        3 => Color::Red,
        4 => Color::Blue,
        5 => Color::Magenta,
        _ => Color::Yellow,
    }
}

impl Game for MinesweeperGame {
    fn kind(&self) -> GameKind {
        GameKind::Minesweeper
    }

    fn controls_hint(&self) -> &'static str {
        "Arrows/WASD:Move | Space:Sweep | F:Flag"
    }

    fn objective(&self) -> String {
        format!(
            "Sweep all {} safe sectors ({} mines hidden) to authenticate.",
            COLS * ROWS - self.mine_count,
            self.mine_count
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
            GameInput::Up => self.cursor_y = self.cursor_y.saturating_sub(1),
            GameInput::Down => self.cursor_y = (self.cursor_y + 1).min(ROWS - 1),
            GameInput::Left => self.cursor_x = self.cursor_x.saturating_sub(1),
            GameInput::Right => self.cursor_x = (self.cursor_x + 1).min(COLS - 1),
            GameInput::Action => self.reveal_cell(self.cursor_x, self.cursor_y),
            GameInput::Secondary => self.toggle_flag(),
            GameInput::Restart => self.reset(),
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.grid = [[Tile::default(); COLS]; ROWS];
        self.generated = false;
        self.cursor_x = COLS / 2;
        self.cursor_y = ROWS / 2;
        self.revealed_safe = 0;
        self.flags_placed = 0;
        self.hit_mine = None;
        self.score = 0;
        self.status = GameStatus::Playing;
    }

    fn render(&self, canvas: &mut Canvas) {
        canvas.clear();

        // Column headers A..P on row 0; row labels 01..12 at cols 0..2
        let bx = 2usize;
        let by = 1usize;
        for c in 0..COLS {
            let label = char::from(b'A' + c as u8);
            let is_cur_col = c == self.cursor_x;
            canvas.set(
                bx + 2 + c * 3,
                0,
                label,
                if is_cur_col {
                    Color::Yellow
                } else {
                    Color::DarkGrey
                },
                is_cur_col,
            );
        }

        // Board box: x=2, y=1, w=50 (16*3 + 2), h=14 (12 + 2)
        canvas.draw_box(bx, by, COLS * 3 + 2, ROWS + 2, Color::Cyan);

        for r in 0..ROWS {
            let is_cur_row = r == self.cursor_y;
            canvas.put_str(
                0,
                by + 1 + r,
                &format!("{:>2}", r + 1),
                if is_cur_row {
                    Color::Yellow
                } else {
                    Color::DarkGrey
                },
                is_cur_row,
            );
            for c in 0..COLS {
                let tile = self.grid[r][c];
                let is_cursor = c == self.cursor_x && r == self.cursor_y;
                let cx = bx + 1 + c * 3;
                let cy = by + 1 + r;

                let (ch, fg, bold) = if self.status == GameStatus::GameOver && tile.mine {
                    if self.hit_mine == Some((c, r)) {
                        ('X', Color::Red, true)
                    } else if tile.flagged {
                        ('F', Color::Green, true)
                    } else {
                        ('*', Color::Red, false)
                    }
                } else if self.status == GameStatus::GameOver && tile.flagged && !tile.mine {
                    ('x', Color::Magenta, true)
                } else if self.status == GameStatus::Won && tile.mine {
                    ('F', Color::Green, true)
                } else if tile.revealed {
                    if tile.adjacent == 0 {
                        ('.', Color::DarkGrey, false)
                    } else {
                        (
                            char::from(b'0' + tile.adjacent),
                            number_color(tile.adjacent),
                            true,
                        )
                    }
                } else if tile.flagged {
                    ('F', Color::Yellow, true)
                } else {
                    ('#', Color::White, false)
                };

                if is_cursor {
                    canvas.set(cx, cy, '[', Color::Yellow, true);
                    canvas.set(cx + 1, cy, ch, fg, true);
                    canvas.set(cx + 2, cy, ']', Color::Yellow, true);
                } else {
                    canvas.set(cx, cy, ' ', Color::Default, false);
                    canvas.set(cx + 1, cy, ch, fg, bold);
                    canvas.set(cx + 2, cy, ' ', Color::Default, false);
                }
            }
        }

        // Right telemetry box: x=54, y=1, w=22, h=14
        let px = 54usize;
        let py = 1usize;
        canvas.draw_box(px, py, 22, 14, Color::DarkGrey);
        canvas.put_str(px + 2, py, "[ SECTOR SWEEP ]", Color::White, true);

        let total_safe = COLS * ROWS - self.mine_count;
        let remaining_safe = total_safe.saturating_sub(self.revealed_safe);
        let mines_est = (self.mine_count as i32) - (self.flags_placed as i32);
        let col_char = char::from(b'A' + self.cursor_x as u8);

        canvas.put_str(
            px + 2,
            py + 2,
            &format!("MINES  : {mines_est:>4}"),
            Color::Red,
            true,
        );
        canvas.put_str(
            px + 2,
            py + 3,
            &format!("FLAGS  : {:>4}", self.flags_placed),
            Color::Yellow,
            false,
        );
        canvas.put_str(
            px + 2,
            py + 4,
            &format!("SAFE   : {remaining_safe:>4}"),
            Color::Green,
            false,
        );
        canvas.put_str(
            px + 2,
            py + 5,
            &format!("CURSOR : {col_char}{:02}", self.cursor_y + 1),
            Color::Cyan,
            false,
        );

        canvas.put_str(px + 2, py + 7, "--- LEGEND ---", Color::DarkGrey, false);
        canvas.put_str(px + 2, py + 8, "#  Unscanned", Color::White, false);
        canvas.put_str(px + 2, py + 9, "F  Flagged mine", Color::Yellow, false);
        canvas.put_str(px + 2, py + 10, ".  Safe clear", Color::DarkGrey, false);
        canvas.put_str(px + 2, py + 11, "1-8 Adjacent", Color::Cyan, false);
        canvas.put_str(
            px + 2,
            py + 12,
            "Space on 1-8:Chord",
            Color::DarkGrey,
            false,
        );
    }

    fn extra_status(&self) -> String {
        let total_safe = COLS * ROWS - self.mine_count;
        format!("LEFT: {}", total_safe.saturating_sub(self.revealed_safe))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_click_is_always_safe() {
        for _ in 0..20 {
            let mut game = MinesweeperGame::new(Difficulty::Hard);
            game.reveal_cell(4, 4);
            assert_ne!(game.status(), GameStatus::GameOver);
            assert!(game.grid[4][4].revealed);
            assert!(!game.grid[4][4].mine);
            assert_eq!(game.grid[4][4].adjacent, 0);
        }
    }

    #[test]
    fn flagging_blocks_reveal_and_mine_ends_game() {
        let mut game = MinesweeperGame::new(Difficulty::Easy);
        game.generated = true;
        game.grid[0][0].mine = true;
        game.compute_adjacencies();

        game.cursor_x = 0;
        game.cursor_y = 0;
        game.toggle_flag();
        game.reveal_cell(0, 0);
        assert_eq!(game.status(), GameStatus::Playing);

        game.toggle_flag();
        game.reveal_cell(0, 0);
        assert_eq!(game.status(), GameStatus::GameOver);
    }

    #[test]
    fn clears_board_to_win() {
        let mut game = MinesweeperGame::new(Difficulty::Easy);
        game.mine_count = 1;
        game.target_score = ((COLS * ROWS - 1) as u32) * 10;
        game.generated = true;
        game.grid[0][0].mine = true;
        game.compute_adjacencies();

        game.reveal_cell(COLS - 1, ROWS - 1);
        assert_eq!(game.status(), GameStatus::Won);
        assert_eq!(game.score(), game.target_score());
    }

    #[test]
    fn chord_reveal_opens_safe_neighbors_when_flag_count_matches() {
        let mut game = MinesweeperGame::new(Difficulty::Easy);
        game.mine_count = 1;
        game.target_score = ((COLS * ROWS - 1) as u32) * 10;
        game.generated = true;
        game.grid[0][0].mine = true;
        game.compute_adjacencies();

        // Reveal (1, 0) which has adjacent == 1
        game.reveal_cell(1, 0);
        assert_eq!(game.grid[0][1].adjacent, 1);
        assert!(!game.grid[1][0].revealed);

        // Flag the mine at (0, 0) and chord on (1, 0)
        game.cursor_x = 0;
        game.cursor_y = 0;
        game.toggle_flag();
        game.reveal_cell(1, 0);
        assert!(game.grid[1][0].revealed);
        assert!(game.grid[1][1].revealed);
        assert_eq!(game.status(), GameStatus::Won);
    }

    #[test]
    fn gameover_render_distinguishes_false_flags_and_clear_legend() {
        let mut game = MinesweeperGame::new(Difficulty::Easy);
        game.generated = true;
        game.grid[0][0].mine = true;
        game.grid[0][1].flagged = true; // false flag on non-mine
        game.compute_adjacencies();
        game.reveal_cell(0, 0);
        assert_eq!(game.status(), GameStatus::GameOver);

        let mut canvas = Canvas::new(crate::games::CANVAS_WIDTH, crate::games::CANVAS_HEIGHT);
        game.render(&mut canvas);
        let full: String = (0..canvas.height)
            .map(|y| {
                (0..canvas.width)
                    .map(|x| canvas.get(x, y).unwrap().ch)
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(full.contains("Space on 1-8:Chord"));
        // Cell (0, 0) is hit mine 'X' and (1, 0) is false flag 'x'
        assert_eq!(canvas.get(2 + 1 + 1, 2).unwrap().ch, 'X');
        assert_eq!(canvas.get(2 + 1 + 3 + 1, 2).unwrap().ch, 'x');
    }
}
