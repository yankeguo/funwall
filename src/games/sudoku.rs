use std::collections::VecDeque;

use rand::Rng;
use rand::seq::SliceRandom;

use crate::cli::Difficulty;
use crate::games::{Canvas, Color, Game, GameInput, GameKind, GameStatus};

/// Valid canonical 9x9 Sudoku solution grid used as seed for randomized generation.
const BASE_SOLUTION: [[u8; 9]; 9] = [
    [5, 3, 4, 6, 7, 8, 9, 1, 2],
    [6, 7, 2, 1, 9, 5, 3, 4, 8],
    [1, 9, 8, 3, 4, 2, 5, 6, 7],
    [8, 5, 9, 7, 6, 1, 4, 2, 3],
    [4, 2, 6, 8, 5, 3, 7, 9, 1],
    [7, 1, 3, 9, 2, 4, 8, 5, 6],
    [9, 6, 1, 5, 3, 7, 2, 8, 4],
    [2, 8, 7, 4, 1, 9, 6, 3, 5],
    [3, 4, 5, 2, 8, 6, 1, 7, 9],
];

pub struct SudokuGame {
    difficulty: Difficulty,
    grid: [[u8; 9]; 9],
    fixed: [[bool; 9]; 9],
    initial_blanks: usize,
    cursor_x: usize,
    cursor_y: usize,
    undo_stack: VecDeque<(usize, usize, u8)>,
    score: u32,
    target_score: u32,
    status: GameStatus,
}

impl SudokuGame {
    pub fn new(difficulty: Difficulty) -> Self {
        let mut game = Self {
            difficulty,
            grid: [[0; 9]; 9],
            fixed: [[false; 9]; 9],
            initial_blanks: 0,
            cursor_x: 4,
            cursor_y: 4,
            undo_stack: VecDeque::new(),
            score: 0,
            target_score: 0,
            status: GameStatus::Playing,
        };
        game.reset();
        game
    }

    fn has_conflict(&self, r: usize, c: usize) -> bool {
        let val = self.grid[r][c];
        if val == 0 {
            return false;
        }
        for i in 0..9 {
            if i != c && self.grid[r][i] == val {
                return true;
            }
            if i != r && self.grid[i][c] == val {
                return true;
            }
        }
        let br = (r / 3) * 3;
        let bc = (c / 3) * 3;
        for dr in 0..3 {
            for dc in 0..3 {
                let nr = br + dr;
                let nc = bc + dc;
                if (nr != r || nc != c) && self.grid[nr][nc] == val {
                    return true;
                }
            }
        }
        false
    }

    fn count_stats(&self) -> (usize, usize, usize) {
        let mut empty = 0usize;
        let mut conflicts = 0usize;
        let mut filled_clean = 0usize;
        for r in 0..9 {
            for c in 0..9 {
                let v = self.grid[r][c];
                if v == 0 {
                    empty += 1;
                } else if self.has_conflict(r, c) {
                    conflicts += 1;
                } else if !self.fixed[r][c] {
                    filled_clean += 1;
                }
            }
        }
        (empty, conflicts, filled_clean)
    }

    fn recompute_progress(&mut self) {
        let (empty, conflicts, filled_clean) = self.count_stats();
        self.score = (filled_clean as u32) * 10;
        if empty == 0 && conflicts == 0 {
            self.score = self.target_score;
            self.status = GameStatus::Won;
        }
    }

    fn place_digit(&mut self, digit: u8) {
        if self.fixed[self.cursor_y][self.cursor_x] {
            return;
        }
        if digit <= 9 {
            let prev = self.grid[self.cursor_y][self.cursor_x];
            if prev == digit {
                return;
            }
            if self.undo_stack.len() >= 512 {
                self.undo_stack.pop_front();
            }
            self.undo_stack
                .push_back((self.cursor_x, self.cursor_y, prev));
            self.grid[self.cursor_y][self.cursor_x] = digit;
            self.recompute_progress();
        }
    }

    fn undo(&mut self) {
        if let Some((x, y, prev)) = self.undo_stack.pop_back() {
            self.cursor_x = x;
            self.cursor_y = y;
            if !self.fixed[y][x] {
                self.grid[y][x] = prev;
                self.recompute_progress();
            }
        }
    }

    fn pick_initial_cursor(&self) -> (usize, usize) {
        let mut best = (4usize, 4usize);
        let mut best_dist = usize::MAX;
        for (r, row) in self.fixed.iter().enumerate() {
            for (c, &is_fixed) in row.iter().enumerate() {
                if !is_fixed {
                    let dist = r.abs_diff(4) + c.abs_diff(4);
                    if dist < best_dist {
                        best_dist = dist;
                        best = (c, r);
                    }
                }
            }
        }
        best
    }
}

fn generate_unique_puzzle(target_blanks: usize) -> ([[u8; 9]; 9], [[bool; 9]; 9], usize) {
    let mut rng = rand::thread_rng();

    // 1. Random digit relabeling 1..=9
    let mut digits = [1u8, 2, 3, 4, 5, 6, 7, 8, 9];
    digits.shuffle(&mut rng);

    // 2. Random band/row and stack/col permutations preserving Sudoku validity
    let mut bands = [0usize, 1, 2];
    bands.shuffle(&mut rng);
    let mut row_order = [0usize; 9];
    for (bi, &b) in bands.iter().enumerate() {
        let mut inner = [0usize, 1, 2];
        inner.shuffle(&mut rng);
        for (i, &offset) in inner.iter().enumerate() {
            row_order[bi * 3 + i] = b * 3 + offset;
        }
    }

    let mut stacks = [0usize, 1, 2];
    stacks.shuffle(&mut rng);
    let mut col_order = [0usize; 9];
    for (si, &s) in stacks.iter().enumerate() {
        let mut inner = [0usize, 1, 2];
        inner.shuffle(&mut rng);
        for (i, &offset) in inner.iter().enumerate() {
            col_order[si * 3 + i] = s * 3 + offset;
        }
    }

    let transpose = rng.gen_bool(0.5);
    let mut board = [[0u8; 9]; 9];
    for r in 0..9 {
        for c in 0..9 {
            let raw = BASE_SOLUTION[row_order[r]][col_order[c]];
            let mapped = digits[(raw - 1) as usize];
            if transpose {
                board[c][r] = mapped;
            } else {
                board[r][c] = mapped;
            }
        }
    }

    // 3. Carve out cells while preserving a strictly unique solution
    let mut coords: Vec<(usize, usize)> =
        (0..9).flat_map(|r| (0..9).map(move |c| (r, c))).collect();
    coords.shuffle(&mut rng);

    let mut removed = 0usize;
    for (r, c) in coords {
        if removed >= target_blanks {
            break;
        }
        let backup = board[r][c];
        board[r][c] = 0;
        if count_solutions(&mut board, 2) == 1 {
            removed += 1;
        } else {
            board[r][c] = backup;
        }
    }

    let mut fixed = [[false; 9]; 9];
    for r in 0..9 {
        for c in 0..9 {
            fixed[r][c] = board[r][c] != 0;
        }
    }
    (board, fixed, removed)
}

fn count_solutions(board: &mut [[u8; 9]; 9], limit: u32) -> u32 {
    let mut row_mask = [0u16; 9];
    let mut col_mask = [0u16; 9];
    let mut box_mask = [0u16; 9];
    for (r, row) in board.iter().enumerate() {
        for (c, &v) in row.iter().enumerate() {
            if v != 0 {
                let bit = 1u16 << v;
                let b = (r / 3) * 3 + (c / 3);
                row_mask[r] |= bit;
                col_mask[c] |= bit;
                box_mask[b] |= bit;
            }
        }
    }
    let mut found = 0u32;
    solve_rec(
        board,
        &mut row_mask,
        &mut col_mask,
        &mut box_mask,
        &mut found,
        limit,
    );
    found
}

fn solve_rec(
    board: &mut [[u8; 9]; 9],
    row_mask: &mut [u16; 9],
    col_mask: &mut [u16; 9],
    box_mask: &mut [u16; 9],
    found: &mut u32,
    limit: u32,
) {
    if *found >= limit {
        return;
    }

    // MRV heuristic: pick the empty cell with fewest valid candidates
    let mut best: Option<(usize, usize, u16)> = None;
    let mut best_count = 10u32;
    for (r, row) in board.iter().enumerate() {
        for (c, &v) in row.iter().enumerate() {
            if v == 0 {
                let b = (r / 3) * 3 + (c / 3);
                let used = row_mask[r] | col_mask[c] | box_mask[b];
                let avail = (!used) & 0x03FE; // bits 1..=9
                let count = avail.count_ones();
                if count == 0 {
                    return;
                }
                if count < best_count {
                    best_count = count;
                    best = Some((r, c, avail));
                    if count == 1 {
                        break;
                    }
                }
            }
        }
        if best_count == 1 {
            break;
        }
    }

    let Some((r, c, mut avail)) = best else {
        *found += 1;
        return;
    };

    let b = (r / 3) * 3 + (c / 3);
    while avail != 0 {
        let bit = avail.isolate_lowest_one();
        let digit = bit.trailing_zeros() as u8;
        avail ^= bit;

        board[r][c] = digit;
        row_mask[r] |= bit;
        col_mask[c] |= bit;
        box_mask[b] |= bit;

        solve_rec(board, row_mask, col_mask, box_mask, found, limit);

        board[r][c] = 0;
        row_mask[r] ^= bit;
        col_mask[c] ^= bit;
        box_mask[b] ^= bit;

        if *found >= limit {
            return;
        }
    }
}

impl Game for SudokuGame {
    fn kind(&self) -> GameKind {
        GameKind::Sudoku
    }

    fn controls_hint(&self) -> &'static str {
        "Arrows/WASD:Move | 1-9:Place | 0/BS:Clear"
    }

    fn objective(&self) -> String {
        format!(
            "Solve the unique 9x9 Sudoku ({} empty cells, zero conflicts).",
            self.initial_blanks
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
            GameInput::Down => self.cursor_y = (self.cursor_y + 1).min(8),
            GameInput::Left => self.cursor_x = self.cursor_x.saturating_sub(1),
            GameInput::Right => self.cursor_x = (self.cursor_x + 1).min(8),
            GameInput::Digit(d) => self.place_digit(d),
            GameInput::Backspace => self.place_digit(0),
            GameInput::Undo => self.undo(),
            GameInput::Restart => {
                // Clear user entries on current puzzle
                for r in 0..9 {
                    for c in 0..9 {
                        if !self.fixed[r][c] {
                            self.grid[r][c] = 0;
                        }
                    }
                }
                self.undo_stack.clear();
                self.recompute_progress();
            }
            _ => {}
        }
    }

    fn reset(&mut self) {
        let blanks = match self.difficulty {
            Difficulty::Easy => 24,
            Difficulty::Normal => 38,
            Difficulty::Hard => 48,
        };
        let (board, fixed, actual_blanks) = generate_unique_puzzle(blanks);
        self.grid = board;
        self.fixed = fixed;
        self.initial_blanks = actual_blanks;
        let (cx, cy) = self.pick_initial_cursor();
        self.cursor_x = cx;
        self.cursor_y = cy;
        self.undo_stack.clear();
        self.score = 0;
        self.target_score = (actual_blanks as u32) * 10;
        self.status = GameStatus::Playing;
    }

    fn render(&self, canvas: &mut Canvas) {
        canvas.clear();

        // Column headers A..I on row 0
        let gx = 4usize;
        for c in 0..9 {
            let box_offset = c / 3;
            let x = gx + 1 + c * 3 + box_offset + 1;
            let is_cur = c == self.cursor_x;
            canvas.set(
                x,
                0,
                char::from(b'A' + c as u8),
                if is_cur {
                    Color::Yellow
                } else {
                    Color::DarkGrey
                },
                is_cur,
            );
        }

        let divider = "+---------+---------+---------+";
        let mut row_y = 1usize;
        for r in 0..9 {
            if r % 3 == 0 {
                canvas.put_str(gx, row_y, divider, Color::Cyan, false);
                row_y += 1;
            }
            let is_cur_row = r == self.cursor_y;
            canvas.set(
                2,
                row_y,
                char::from(b'1' + r as u8),
                if is_cur_row {
                    Color::Yellow
                } else {
                    Color::DarkGrey
                },
                is_cur_row,
            );

            for c in 0..9 {
                let box_offset = c / 3;
                if c % 3 == 0 {
                    canvas.set(gx + c * 3 + box_offset, row_y, '|', Color::Cyan, false);
                }
                let cx = gx + 1 + c * 3 + box_offset;
                let val = self.grid[r][c];
                let is_cursor = c == self.cursor_x && r == self.cursor_y;
                let conflict = self.has_conflict(r, c);

                let (ch, fg, bold) = if val == 0 {
                    ('.', Color::DarkGrey, false)
                } else if conflict {
                    (char::from(b'0' + val), Color::Red, true)
                } else if self.fixed[r][c] {
                    (char::from(b'0' + val), Color::White, true)
                } else {
                    (char::from(b'0' + val), Color::Green, true)
                };

                if is_cursor {
                    canvas.set(cx, row_y, '[', Color::Yellow, true);
                    canvas.set(cx + 1, row_y, ch, fg, true);
                    canvas.set(cx + 2, row_y, ']', Color::Yellow, true);
                } else {
                    canvas.set(cx, row_y, ' ', Color::Default, false);
                    canvas.set(cx + 1, row_y, ch, fg, bold);
                    canvas.set(cx + 2, row_y, ' ', Color::Default, false);
                }
            }
            canvas.set(gx + 30, row_y, '|', Color::Cyan, false);
            row_y += 1;
        }
        canvas.put_str(gx, row_y, divider, Color::Cyan, false);

        // Right telemetry box: x=39, y=1, w=36, h=13
        let px = 39usize;
        let py = 1usize;
        canvas.draw_box(px, py, 36, 13, Color::DarkGrey);
        canvas.put_str(px + 2, py, "[ LOGIC MATRIX (9x9) ]", Color::White, true);

        let (empty, conflicts, _) = self.count_stats();
        let col_ch = char::from(b'A' + self.cursor_x as u8);
        let cell_state = if self.fixed[self.cursor_y][self.cursor_x] {
            "FIXED"
        } else {
            "EDITABLE"
        };

        canvas.put_str(
            px + 2,
            py + 2,
            &format!("CURSOR    : {col_ch}{} ({cell_state})", self.cursor_y + 1),
            Color::Cyan,
            false,
        );
        canvas.put_str(
            px + 2,
            py + 3,
            &format!("EMPTY     : {empty:>2} / {:<2} cells", self.initial_blanks),
            Color::White,
            false,
        );
        canvas.put_str(
            px + 2,
            py + 4,
            &format!("CONFLICTS : {conflicts:>2}"),
            if conflicts > 0 {
                Color::Red
            } else {
                Color::Green
            },
            conflicts > 0,
        );

        canvas.put_str(
            px + 2,
            py + 6,
            "---------- RULES ----------",
            Color::DarkGrey,
            false,
        );
        canvas.put_str(
            px + 2,
            py + 7,
            "Each row, column, and 3x3 box",
            Color::White,
            false,
        );
        canvas.put_str(
            px + 2,
            py + 8,
            "must contain digits 1 to 9 once.",
            Color::White,
            false,
        );
        canvas.put_str(
            px + 2,
            py + 10,
            "White: Fixed  Green: Entry",
            Color::DarkGrey,
            false,
        );
        canvas.put_str(
            px + 2,
            py + 11,
            "Red  : Duplicate conflict",
            Color::Red,
            false,
        );
    }

    fn extra_status(&self) -> String {
        let (empty, conflicts, _) = self.count_stats();
        format!("LEFT:{empty} ERR:{conflicts}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_sudoku_has_unique_solution() {
        let (mut board, _, blanks) = generate_unique_puzzle(38);
        assert!(blanks >= 30);
        assert_eq!(count_solutions(&mut board, 2), 1);

        let (mut hard_board, _, hard_blanks) = generate_unique_puzzle(48);
        assert!(hard_blanks >= 40);
        assert_eq!(count_solutions(&mut hard_board, 2), 1);
    }

    #[test]
    fn starts_cursor_on_editable_cell_and_supports_undo() {
        let mut game = SudokuGame::new(Difficulty::Normal);
        assert!(!game.fixed[game.cursor_y][game.cursor_x]);

        let (cx, cy) = (game.cursor_x, game.cursor_y);
        game.handle_input(GameInput::Digit(7));
        assert_eq!(game.grid[cy][cx], 7);

        game.handle_input(GameInput::Backspace);
        assert_eq!(game.grid[cy][cx], 0);

        // Undo restores the 7, then restores 0
        game.handle_input(GameInput::Undo);
        assert_eq!(game.grid[cy][cx], 7);
        game.handle_input(GameInput::Undo);
        assert_eq!(game.grid[cy][cx], 0);
    }

    #[test]
    fn detects_conflicts_and_wins_when_complete() {
        let mut game = SudokuGame::new(Difficulty::Easy);
        game.grid = BASE_SOLUTION;
        game.fixed = [[true; 9]; 9];
        game.fixed[0][0] = false;
        game.grid[0][0] = 0;
        game.initial_blanks = 1;
        game.target_score = 10;
        game.cursor_x = 0;
        game.cursor_y = 0;

        // Place wrong conflicting digit
        game.place_digit(3);
        assert!(game.has_conflict(0, 0));
        assert_eq!(game.status(), GameStatus::Playing);

        // Place correct digit (5)
        game.place_digit(5);
        assert!(!game.has_conflict(0, 0));
        assert_eq!(game.status(), GameStatus::Won);
    }
}
