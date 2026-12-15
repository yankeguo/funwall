use rand::seq::SliceRandom;

use crate::cli::Difficulty;
use crate::games::{Canvas, Color, Game, GameInput, GameKind, GameStatus};

const SIZE: usize = 8;

const DIRS: [(i32, i32); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

/// Classic Othello positional heuristic weights (corners prized, X-squares penalized).
const WEIGHTS: [[i32; SIZE]; SIZE] = [
    [100, -25, 10, 5, 5, 10, -25, 100],
    [-25, -40, -2, -2, -2, -2, -40, -25],
    [10, -2, 5, 1, 1, 5, -2, 10],
    [5, -2, 1, 0, 0, 1, -2, 5],
    [5, -2, 1, 0, 0, 1, -2, 5],
    [10, -2, 5, 1, 1, 5, -2, 10],
    [-25, -40, -2, -2, -2, -2, -40, -25],
    [100, -25, 10, 5, 5, 10, -25, 100],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Disc {
    Empty,
    Player,
    Cpu,
}

impl Disc {
    fn opponent(self) -> Self {
        match self {
            Self::Player => Self::Cpu,
            Self::Cpu => Self::Player,
            Self::Empty => Self::Empty,
        }
    }
}

pub struct OthelloGame {
    difficulty: Difficulty,
    board: [[Disc; SIZE]; SIZE],
    cursor_x: usize,
    cursor_y: usize,
    last_event: String,
    score: u32,
    target_score: u32,
    status: GameStatus,
}

impl OthelloGame {
    pub fn new(difficulty: Difficulty) -> Self {
        let mut game = Self {
            difficulty,
            board: [[Disc::Empty; SIZE]; SIZE],
            cursor_x: 5,
            cursor_y: 3,
            last_event: String::new(),
            score: 0,
            target_score: 330,
            status: GameStatus::Playing,
        };
        game.reset();
        game
    }

    fn counts(&self) -> (u32, u32) {
        count_discs(&self.board)
    }

    fn play_at_cursor(&mut self) {
        let flips = flips_for_move(&self.board, self.cursor_x, self.cursor_y, Disc::Player);
        if flips.is_empty() {
            self.last_event = format!(
                "{}{} is not a legal capture (*).",
                coord_label(self.cursor_x, self.cursor_y).0,
                coord_label(self.cursor_x, self.cursor_y).1
            );
            return;
        }

        let (px_ch, py_num) = coord_label(self.cursor_x, self.cursor_y);
        let player_flips = flips.len();
        apply_move(
            &mut self.board,
            self.cursor_x,
            self.cursor_y,
            Disc::Player,
            flips.as_slice(),
        );

        let mut cpu_log: Vec<String> = Vec::new();
        let mut cpu_passed = false;
        let mut player_passed = false;

        // Let CPU move (loop if Player has no legal moves after CPU plays)
        loop {
            let cpu_moves = legal_moves(&self.board, Disc::Cpu);
            if cpu_moves.is_empty() {
                if !has_legal_move(&self.board, Disc::Player) {
                    self.finish_match();
                    return;
                }
                cpu_passed = true;
                break;
            }

            let (cx, cy) = choose_cpu_move(&self.board, &cpu_moves, self.difficulty);
            let cflips = flips_for_move(&self.board, cx, cy, Disc::Cpu);
            let ccount = cflips.len();
            apply_move(&mut self.board, cx, cy, Disc::Cpu, cflips.as_slice());
            let (cx_ch, cy_num) = coord_label(cx, cy);
            cpu_log.push(format!("{cx_ch}{cy_num}(+{ccount})"));

            if has_legal_move(&self.board, Disc::Player) {
                break;
            }
            if !has_legal_move(&self.board, Disc::Cpu) {
                self.finish_match();
                return;
            }
            player_passed = true;
        }

        self.last_event = if cpu_passed {
            format!("You: {px_ch}{py_num} (+{player_flips}) | CPU had no moves - your turn!")
        } else if player_passed {
            format!(
                "You: {px_ch}{py_num} (+{player_flips}) | Pass! CPU: {}",
                cpu_log.join(", ")
            )
        } else if let Some(first) = cpu_log.first() {
            format!("You: {px_ch}{py_num} (+{player_flips}) | CPU: {first}")
        } else {
            format!("You: {px_ch}{py_num} (+{player_flips})")
        };

        let (player_cnt, _) = self.counts();
        self.score = player_cnt * 10;
    }

    fn finish_match(&mut self) {
        let (player_cnt, cpu_cnt) = self.counts();
        match player_cnt.cmp(&cpu_cnt) {
            std::cmp::Ordering::Greater => {
                self.score = (player_cnt * 10).max(self.target_score);
                self.status = GameStatus::Won;
                self.last_event =
                    format!("Match complete! YOU {player_cnt} - CPU {cpu_cnt} (Majority achieved)");
            }
            std::cmp::Ordering::Equal => {
                self.score = player_cnt * 10;
                self.status = GameStatus::GameOver;
                self.last_event =
                    format!("Draw ({player_cnt}-{cpu_cnt}) - Gateway requires strict majority.");
            }
            std::cmp::Ordering::Less => {
                self.score = player_cnt * 10;
                self.status = GameStatus::GameOver;
                self.last_event = format!("Match lost: YOU {player_cnt} - CPU {cpu_cnt}.");
            }
        }
    }
}

fn coord_label(x: usize, y: usize) -> (char, usize) {
    (char::from(b'A' + x as u8), y + 1)
}

struct FlipList {
    coords: [(usize, usize); 24],
    len: usize,
}

impl FlipList {
    fn new() -> Self {
        Self {
            coords: [(0, 0); 24],
            len: 0,
        }
    }

    fn push(&mut self, coord: (usize, usize)) {
        if self.len < self.coords.len() {
            self.coords[self.len] = coord;
            self.len += 1;
        }
    }

    fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn len(&self) -> usize {
        self.len
    }

    fn as_slice(&self) -> &[(usize, usize)] {
        &self.coords[..self.len]
    }
}

fn count_discs(board: &[[Disc; SIZE]; SIZE]) -> (u32, u32) {
    let mut p = 0u32;
    let mut c = 0u32;
    for row in board {
        for &d in row {
            match d {
                Disc::Player => p += 1,
                Disc::Cpu => c += 1,
                Disc::Empty => {}
            }
        }
    }
    (p, c)
}

fn has_any_flip(board: &[[Disc; SIZE]; SIZE], x: usize, y: usize, who: Disc) -> bool {
    if board[y][x] != Disc::Empty {
        return false;
    }
    let opp = who.opponent();
    for (dx, dy) in DIRS {
        let mut nx = x as i32 + dx;
        let mut ny = y as i32 + dy;
        let mut seen_opp = false;
        while (0..SIZE as i32).contains(&nx) && (0..SIZE as i32).contains(&ny) {
            let cell = board[ny as usize][nx as usize];
            if cell == opp {
                seen_opp = true;
            } else if cell == who {
                if seen_opp {
                    return true;
                }
                break;
            } else {
                break;
            }
            nx += dx;
            ny += dy;
        }
    }
    false
}

fn has_legal_move(board: &[[Disc; SIZE]; SIZE], who: Disc) -> bool {
    for y in 0..SIZE {
        for x in 0..SIZE {
            if has_any_flip(board, x, y, who) {
                return true;
            }
        }
    }
    false
}

fn count_legal_moves(board: &[[Disc; SIZE]; SIZE], who: Disc) -> i32 {
    let mut count = 0i32;
    for y in 0..SIZE {
        for x in 0..SIZE {
            if has_any_flip(board, x, y, who) {
                count += 1;
            }
        }
    }
    count
}

fn flips_for_move(board: &[[Disc; SIZE]; SIZE], x: usize, y: usize, who: Disc) -> FlipList {
    let mut all_flips = FlipList::new();
    if board[y][x] != Disc::Empty {
        return all_flips;
    }
    let opp = who.opponent();
    let mut line = [(0usize, 0usize); SIZE];
    for (dx, dy) in DIRS {
        let mut line_len = 0usize;
        let mut nx = x as i32 + dx;
        let mut ny = y as i32 + dy;
        while (0..SIZE as i32).contains(&nx) && (0..SIZE as i32).contains(&ny) {
            let cell = board[ny as usize][nx as usize];
            if cell == opp {
                line[line_len] = (nx as usize, ny as usize);
                line_len += 1;
            } else if cell == who {
                for &pos in &line[..line_len] {
                    all_flips.push(pos);
                }
                break;
            } else {
                break;
            }
            nx += dx;
            ny += dy;
        }
    }
    all_flips
}

fn legal_moves(board: &[[Disc; SIZE]; SIZE], who: Disc) -> Vec<(usize, usize)> {
    let mut out = Vec::with_capacity(16);
    for y in 0..SIZE {
        for x in 0..SIZE {
            if has_any_flip(board, x, y, who) {
                out.push((x, y));
            }
        }
    }
    out
}

fn apply_move(
    board: &mut [[Disc; SIZE]; SIZE],
    x: usize,
    y: usize,
    who: Disc,
    flips: &[(usize, usize)],
) {
    board[y][x] = who;
    for &(fx, fy) in flips {
        board[fy][fx] = who;
    }
}

fn evaluate_board(board: &[[Disc; SIZE]; SIZE]) -> i32 {
    let (player_cnt, cpu_cnt) = count_discs(board);
    if player_cnt == 0 {
        return 10_000;
    }
    if cpu_cnt == 0 {
        return -10_000;
    }

    let empty = (SIZE * SIZE) as u32 - player_cnt - cpu_cnt;
    let disc_diff = cpu_cnt as i32 - player_cnt as i32;
    if empty == 0 {
        return disc_diff * 500;
    }

    let mut score = 0i32;
    for (y, row) in board.iter().enumerate() {
        for (x, &cell) in row.iter().enumerate() {
            match cell {
                Disc::Cpu => score += WEIGHTS[y][x],
                Disc::Player => score -= WEIGHTS[y][x],
                Disc::Empty => {}
            }
        }
    }
    let cpu_mob = count_legal_moves(board, Disc::Cpu);
    let player_mob = count_legal_moves(board, Disc::Player);
    let endgame_bonus = if empty <= 10 { disc_diff * 12 } else { 0 };
    score + (cpu_mob - player_mob) * 4 + endgame_bonus
}

fn choose_cpu_move(
    board: &[[Disc; SIZE]; SIZE],
    moves: &[(usize, usize)],
    difficulty: Difficulty,
) -> (usize, usize) {
    let mut rng = rand::thread_rng();
    if difficulty == Difficulty::Easy {
        return *moves.choose(&mut rng).unwrap_or(&moves[0]);
    }

    let mut best_moves = Vec::with_capacity(moves.len());
    let mut best_score = i32::MIN;

    for &(mx, my) in moves {
        let mut next = *board;
        let flips = flips_for_move(&next, mx, my, Disc::Cpu);
        apply_move(&mut next, mx, my, Disc::Cpu, flips.as_slice());

        let val = if difficulty == Difficulty::Hard {
            // 2-ply minimax: assume player picks their strongest reply
            let replies = legal_moves(&next, Disc::Player);
            if replies.is_empty() {
                evaluate_board(&next) + 25
            } else {
                replies
                    .into_iter()
                    .map(|(px, py)| {
                        let mut after = next;
                        let pflips = flips_for_move(&after, px, py, Disc::Player);
                        apply_move(&mut after, px, py, Disc::Player, pflips.as_slice());
                        evaluate_board(&after)
                    })
                    .min()
                    .unwrap_or_else(|| evaluate_board(&next))
            }
        } else {
            evaluate_board(&next)
        };

        if val > best_score {
            best_score = val;
            best_moves.clear();
            best_moves.push((mx, my));
        } else if val == best_score {
            best_moves.push((mx, my));
        }
    }

    *best_moves.choose(&mut rng).unwrap_or(&moves[0])
}

impl Game for OthelloGame {
    fn kind(&self) -> GameKind {
        GameKind::Othello
    }

    fn controls_hint(&self) -> &'static str {
        "Arrows/WASD:Move | Space/Enter:Place @"
    }

    fn objective(&self) -> String {
        "Defeat the Gateway AI (O) in 8x8 Othello with more discs (@).".to_string()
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
            GameInput::Down => self.cursor_y = (self.cursor_y + 1).min(SIZE - 1),
            GameInput::Left => self.cursor_x = self.cursor_x.saturating_sub(1),
            GameInput::Right => self.cursor_x = (self.cursor_x + 1).min(SIZE - 1),
            GameInput::Action => self.play_at_cursor(),
            GameInput::Restart => self.reset(),
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.board = [[Disc::Empty; SIZE]; SIZE];
        self.board[3][3] = Disc::Cpu;
        self.board[4][4] = Disc::Cpu;
        self.board[3][4] = Disc::Player;
        self.board[4][3] = Disc::Player;
        self.cursor_x = 2;
        self.cursor_y = 3;
        self.score = 20;
        self.status = GameStatus::Playing;
        self.last_event = "Select a '*' cell and press Space/Enter.".to_string();
    }

    fn render(&self, canvas: &mut Canvas) {
        canvas.clear();

        let valid = legal_moves(&self.board, Disc::Player);
        let bx = 5usize;
        let by = 2usize;

        // Column headers A..H
        for c in 0..SIZE {
            let is_cur = c == self.cursor_x;
            canvas.set(
                bx + 2 + c * 3,
                1,
                char::from(b'A' + c as u8),
                if is_cur {
                    Color::Yellow
                } else {
                    Color::DarkGrey
                },
                is_cur,
            );
        }

        // 8x8 board box: w = 8*3 + 2 = 26, h = 8 + 2 = 10
        canvas.draw_box(bx, by, SIZE * 3 + 2, SIZE + 2, Color::Cyan);

        for r in 0..SIZE {
            let is_cur_row = r == self.cursor_y;
            canvas.set(
                bx - 2,
                by + 1 + r,
                char::from(b'1' + r as u8),
                if is_cur_row {
                    Color::Yellow
                } else {
                    Color::DarkGrey
                },
                is_cur_row,
            );
            for c in 0..SIZE {
                let cx = bx + 1 + c * 3;
                let cy = by + 1 + r;
                let is_cursor = c == self.cursor_x && r == self.cursor_y;
                let is_valid = valid.contains(&(c, r));

                let (ch, fg, bold) = match self.board[r][c] {
                    Disc::Player => ('@', Color::Green, true),
                    Disc::Cpu => ('O', Color::Red, true),
                    Disc::Empty if is_valid => ('*', Color::Yellow, true),
                    Disc::Empty => ('.', Color::DarkGrey, false),
                };

                if is_cursor {
                    canvas.set(cx, cy, '[', Color::Cyan, true);
                    canvas.set(cx + 1, cy, ch, fg, true);
                    canvas.set(cx + 2, cy, ']', Color::Cyan, true);
                } else {
                    canvas.set(cx, cy, ' ', Color::Default, false);
                    canvas.set(cx + 1, cy, ch, fg, bold);
                    canvas.set(cx + 2, cy, ' ', Color::Default, false);
                }
            }
        }

        // Right telemetry box: x=36, y=1, w=38, h=13 (occupies rows 1..=13)
        let px = 36usize;
        let py = 1usize;
        canvas.draw_box(px, py, 38, 13, Color::DarkGrey);
        canvas.put_str(
            px + 2,
            py,
            "[ BOARD CONTROL (OTHELLO) ]",
            Color::White,
            true,
        );

        let (p_cnt, c_cnt) = self.counts();
        let cur_valid = valid.contains(&(self.cursor_x, self.cursor_y));
        let col_ch = char::from(b'A' + self.cursor_x as u8);

        canvas.put_str(
            px + 2,
            py + 2,
            &format!("YOU (@)   : {p_cnt:>2} discs"),
            Color::Green,
            true,
        );
        canvas.put_str(
            px + 2,
            py + 3,
            &format!("CPU (O)   : {c_cnt:>2} discs"),
            Color::Red,
            true,
        );
        canvas.put_str(
            px + 2,
            py + 4,
            &format!("MOVES (*) : {:>2} legal", valid.len()),
            Color::Yellow,
            false,
        );
        canvas.put_str(
            px + 2,
            py + 5,
            &format!(
                "CURSOR    : {col_ch}{} ({})",
                self.cursor_y + 1,
                if cur_valid { "LEGAL" } else { "---" }
            ),
            Color::Cyan,
            false,
        );

        canvas.put_str(
            px + 2,
            py + 7,
            "---------- LEGEND ----------",
            Color::DarkGrey,
            false,
        );
        canvas.put_str(px + 2, py + 8, "@  Operator disc (You)", Color::Green, true);
        canvas.put_str(px + 2, py + 9, "O  Gateway AI disc", Color::Red, true);
        canvas.put_str(
            px + 2,
            py + 10,
            "*  Valid capture square",
            Color::Yellow,
            true,
        );
        canvas.put_str(
            px + 2,
            py + 11,
            "Outflank O to flip them to @.",
            Color::DarkGrey,
            false,
        );

        // Event banner on row 14 (completely below both board and telemetry box)
        canvas.put_str_clipped(3, 14, 70, &self.last_event, Color::White, false);
    }

    fn extra_status(&self) -> String {
        let (p, c) = self.counts();
        format!("YOU:{p} CPU:{c}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_position_has_four_legal_moves() {
        let game = OthelloGame::new(Difficulty::Normal);
        let moves = legal_moves(&game.board, Disc::Player);
        assert_eq!(moves.len(), 4);
    }

    #[test]
    fn valid_move_flips_opponent_and_triggers_cpu_reply() {
        let mut game = OthelloGame::new(Difficulty::Normal);
        game.cursor_x = 2;
        game.cursor_y = 3;
        game.handle_input(GameInput::Action);
        let (p, c) = game.counts();
        assert_eq!(p + c, 6);
        assert!(p >= 2 && c >= 2);
        assert!(game.last_event.contains("You: C4"));
        assert!(game.last_event.contains("CPU:"));
    }

    #[test]
    fn event_banner_does_not_collide_with_telemetry_box() {
        let game = OthelloGame::new(Difficulty::Normal);
        let mut canvas = Canvas::new(crate::games::CANVAS_WIDTH, crate::games::CANVAS_HEIGHT);
        game.render(&mut canvas);

        let row13: String = (0..canvas.width)
            .map(|x| canvas.get(x, 13).unwrap().ch)
            .collect();
        let row14: String = (0..canvas.width)
            .map(|x| canvas.get(x, 14).unwrap().ch)
            .collect();

        assert!(row13.contains("+------------------------------------+"));
        assert!(row14.contains("Select a '*' cell and press Space/Enter."));
    }

    #[test]
    fn evaluate_board_scores_wipeout_and_endgame_decisively() {
        let mut cpu_wipeout = [[Disc::Empty; SIZE]; SIZE];
        cpu_wipeout[0][0] = Disc::Cpu;
        assert_eq!(evaluate_board(&cpu_wipeout), 10_000);

        let mut player_wipeout = [[Disc::Empty; SIZE]; SIZE];
        player_wipeout[0][0] = Disc::Player;
        assert_eq!(evaluate_board(&player_wipeout), -10_000);
    }
}
