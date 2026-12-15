use std::collections::VecDeque;

use rand::Rng;

use crate::cli::Difficulty;
use crate::games::{Canvas, Color, Game, GameInput, GameKind, GameStatus};

const GRID_W: i32 = 36;
const GRID_H: i32 = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    fn is_opposite(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::Up, Self::Down)
                | (Self::Down, Self::Up)
                | (Self::Left, Self::Right)
                | (Self::Right, Self::Left)
        )
    }

    fn delta(self) -> (i32, i32) {
        match self {
            Self::Up => (0, -1),
            Self::Down => (0, 1),
            Self::Left => (-1, 0),
            Self::Right => (1, 0),
        }
    }

    fn head_glyph(self) -> &'static str {
        match self {
            Self::Up => "^^",
            Self::Down => "vv",
            Self::Left => "<<",
            Self::Right => ">>",
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BonusFood {
    pos: (i32, i32),
    ttl: u32,
}

pub struct SnakeGame {
    difficulty: Difficulty,
    body: VecDeque<(i32, i32)>,
    dir: Dir,
    pending_dirs: VecDeque<Dir>,
    food: (i32, i32),
    bonus: Option<BonusFood>,
    apples_eaten: u32,
    score: u32,
    target_score: u32,
    status: GameStatus,
}

impl SnakeGame {
    pub fn new(difficulty: Difficulty) -> Self {
        let target_score = match difficulty {
            Difficulty::Easy => 80,
            Difficulty::Normal => 300,
            Difficulty::Hard => 600,
        };
        let mut game = Self {
            difficulty,
            body: VecDeque::new(),
            dir: Dir::Right,
            pending_dirs: VecDeque::with_capacity(2),
            food: (0, 0),
            bonus: None,
            apples_eaten: 0,
            score: 0,
            target_score,
            status: GameStatus::Playing,
        };
        game.reset();
        game
    }

    fn spawn_free_cell(&self) -> Option<(i32, i32)> {
        let mut rng = rand::thread_rng();
        let total = (GRID_W * GRID_H) as usize;
        if self.body.len() + usize::from(self.bonus.is_some()) + 1 >= total {
            return None;
        }
        for _ in 0..200 {
            let x = rng.gen_range(0..GRID_W);
            let y = rng.gen_range(0..GRID_H);
            if self.is_free((x, y)) {
                return Some((x, y));
            }
        }
        for y in 0..GRID_H {
            for x in 0..GRID_W {
                if self.is_free((x, y)) {
                    return Some((x, y));
                }
            }
        }
        None
    }

    fn is_free(&self, pos: (i32, i32)) -> bool {
        if self.body.contains(&pos) || self.food == pos {
            return false;
        }
        if let Some(bonus) = self.bonus
            && bonus.pos == pos
        {
            return false;
        }
        true
    }

    fn queue_dir(&mut self, next: Dir) {
        if self.pending_dirs.len() >= 2 {
            return;
        }
        let reference = self.pending_dirs.back().copied().unwrap_or(self.dir);
        if next != reference && !reference.is_opposite(next) {
            self.pending_dirs.push_back(next);
        }
    }
}

impl Game for SnakeGame {
    fn kind(&self) -> GameKind {
        GameKind::Snake
    }

    fn controls_hint(&self) -> &'static str {
        "Arrows/WASD/HJKL: Steer"
    }

    fn objective(&self) -> String {
        format!(
            "Reach {} pts (eat ** +10, $$ +30) to verify human operator status.",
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
        let base: u64 = match self.difficulty {
            Difficulty::Easy => 150,
            Difficulty::Normal => 120,
            Difficulty::Hard => 90,
        };
        let speedup = (self.apples_eaten as u64 * 2).min(45);
        base.saturating_sub(speedup).max(65)
    }

    fn handle_input(&mut self, input: GameInput) {
        if self.status != GameStatus::Playing {
            return;
        }
        match input {
            GameInput::Up => self.queue_dir(Dir::Up),
            GameInput::Down => self.queue_dir(Dir::Down),
            GameInput::Left => self.queue_dir(Dir::Left),
            GameInput::Right => self.queue_dir(Dir::Right),
            GameInput::Restart => self.reset(),
            GameInput::Action | GameInput::Secondary => {}
        }
    }

    fn tick(&mut self) {
        if self.status != GameStatus::Playing {
            return;
        }

        if let Some(next_dir) = self.pending_dirs.pop_front()
            && !self.dir.is_opposite(next_dir)
        {
            self.dir = next_dir;
        }

        let (hx, hy) = *self.body.front().expect("snake has head");
        let (dx, dy) = self.dir.delta();
        let next = (hx + dx, hy + dy);

        // Wall collision
        if next.0 < 0 || next.0 >= GRID_W || next.1 < 0 || next.1 >= GRID_H {
            self.status = GameStatus::GameOver;
            return;
        }

        let ate_food = next == self.food;
        let ate_bonus = self.bonus.is_some_and(|b| b.pos == next);
        let growing = ate_food || ate_bonus;

        // Check self collision (moving into the vacating tail cell is legal when not growing)
        let tail = self.body.back().copied();
        let hits_self = self
            .body
            .iter()
            .any(|&seg| seg == next && (growing || Some(seg) != tail));
        if hits_self {
            self.status = GameStatus::GameOver;
            return;
        }

        self.body.push_front(next);
        if !growing {
            self.body.pop_back();
        }

        if let Some(mut bonus) = self.bonus {
            if ate_bonus {
                self.score += 30;
                self.bonus = None;
            } else if bonus.ttl <= 1 {
                self.bonus = None;
            } else {
                bonus.ttl -= 1;
                self.bonus = Some(bonus);
            }
        }

        if ate_food {
            self.apples_eaten += 1;
            self.score += 10;
            if let Some(pos) = self.spawn_free_cell() {
                self.food = pos;
            } else {
                self.status = GameStatus::Won;
                return;
            }
            if self.apples_eaten.is_multiple_of(5)
                && self.bonus.is_none()
                && let Some(pos) = self.spawn_free_cell()
            {
                self.bonus = Some(BonusFood { pos, ttl: 45 });
            }
        }

        if self.score >= self.target_score {
            self.status = GameStatus::Won;
        }
    }

    fn reset(&mut self) {
        self.body.clear();
        let cx = GRID_W / 2;
        let cy = GRID_H / 2;
        for i in 0..4 {
            self.body.push_back((cx - i, cy));
        }
        self.dir = Dir::Right;
        self.pending_dirs.clear();
        self.bonus = None;
        self.apples_eaten = 0;
        self.score = 0;
        self.status = GameStatus::Playing;
        self.food = (-1, -1);
        self.food = self.spawn_free_cell().unwrap_or((cx + 5, cy));
    }

    fn render(&self, canvas: &mut Canvas) {
        canvas.clear();
        // Arena box: x=1, y=0, w=74 (72 interior + 2 borders), h=16 (14 interior + 2 borders)
        canvas.draw_box(1, 0, (GRID_W as usize) * 2 + 2, (GRID_H as usize) + 2, Color::DarkGrey);

        // Draw regular food
        let fx = 2 + (self.food.0 as usize) * 2;
        let fy = 1 + (self.food.1 as usize);
        canvas.put_str(fx, fy, "**", Color::Red, true);

        // Draw bonus food
        if let Some(bonus) = self.bonus {
            let bx = 2 + (bonus.pos.0 as usize) * 2;
            let by = 1 + (bonus.pos.1 as usize);
            let fg = if bonus.ttl < 12 && bonus.ttl % 2 == 0 {
                Color::White
            } else {
                Color::Yellow
            };
            canvas.put_str(bx, by, "$$", fg, true);
        }

        // Draw snake body from tail to head
        let len = self.body.len();
        for (idx, &(sx, sy)) in self.body.iter().enumerate().rev() {
            let cx = 2 + (sx as usize) * 2;
            let cy = 1 + (sy as usize);
            if idx == 0 {
                canvas.put_str(cx, cy, self.dir.head_glyph(), Color::Green, true);
            } else if idx + 1 == len {
                canvas.put_str(cx, cy, "oo", Color::DarkGrey, false);
            } else {
                canvas.put_str(cx, cy, "oo", Color::Green, false);
            }
        }
    }

    fn extra_status(&self) -> String {
        format!("LEN: {}", self.body.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eats_food_and_grows() {
        let mut game = SnakeGame::new(Difficulty::Easy);
        let head = *game.body.front().unwrap();
        game.food = (head.0 + 1, head.1);
        let initial_len = game.body.len();

        game.tick();

        assert_eq!(game.score(), 10);
        assert_eq!(game.body.len(), initial_len + 1);
        assert_eq!(game.status(), GameStatus::Playing);
    }

    #[test]
    fn ignores_instant_reverse() {
        let mut game = SnakeGame::new(Difficulty::Easy);
        game.handle_input(GameInput::Left);
        game.tick();
        assert_eq!(game.status(), GameStatus::Playing);
        assert_eq!(game.dir, Dir::Right);
    }

    #[test]
    fn detects_wall_collision() {
        let mut game = SnakeGame::new(Difficulty::Easy);
        game.body = VecDeque::from([(GRID_W - 1, 5), (GRID_W - 2, 5), (GRID_W - 3, 5)]);
        game.dir = Dir::Right;
        game.tick();
        assert_eq!(game.status(), GameStatus::GameOver);
    }

    #[test]
    fn wins_at_target_score() {
        let mut game = SnakeGame::new(Difficulty::Easy);
        game.score = game.target_score - 10;
        let head = *game.body.front().unwrap();
        game.food = (head.0 + 1, head.1);
        game.tick();
        assert_eq!(game.status(), GameStatus::Won);
    }
}
