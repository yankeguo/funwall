use crate::cli::Difficulty;
use crate::games::{Canvas, Color, Game, GameInput, GameKind, GameStatus};

const ARENA_W: usize = 72;
const ARENA_H: usize = 14;
const BRICK_ROWS: usize = 4;
const BRICK_COLS: usize = 12;
const BRICK_W: usize = 6; // 12 * 6 = 72
const PADDLE_Y: usize = 13;

pub struct BreakoutGame {
    difficulty: Difficulty,
    bricks: [[bool; BRICK_COLS]; BRICK_ROWS],
    paddle_x: i32,
    paddle_w: i32,
    ball_x: f32,
    ball_y: f32,
    vel_x: f32,
    vel_y: f32,
    launched: bool,
    lives: u8,
    wave: u32,
    score: u32,
    target_score: u32,
    status: GameStatus,
}

impl BreakoutGame {
    pub fn new(difficulty: Difficulty) -> Self {
        let (target_score, paddle_w) = match difficulty {
            Difficulty::Easy => (200, 11),
            Difficulty::Normal => (600, 9),
            Difficulty::Hard => (1200, 7),
        };
        let mut game = Self {
            difficulty,
            bricks: [[true; BRICK_COLS]; BRICK_ROWS],
            paddle_x: (ARENA_W as i32 - paddle_w) / 2,
            paddle_w,
            ball_x: 0.0,
            ball_y: 0.0,
            vel_x: 0.75,
            vel_y: -0.65,
            launched: false,
            lives: 3,
            wave: 1,
            score: 0,
            target_score,
            status: GameStatus::Playing,
        };
        game.reset();
        game
    }

    fn reset_ball_on_paddle(&mut self) {
        self.launched = false;
        self.ball_x = (self.paddle_x as f32) + (self.paddle_w as f32) / 2.0;
        self.ball_y = (PADDLE_Y - 1) as f32;
        let speed = self.ball_speed();
        self.vel_x = speed * 0.72;
        self.vel_y = -speed * 0.68;
    }

    fn ball_speed(&self) -> f32 {
        let base = match self.difficulty {
            Difficulty::Easy => 0.85,
            Difficulty::Normal => 1.0,
            Difficulty::Hard => 1.15,
        };
        (base + (self.wave.saturating_sub(1) as f32) * 0.1).min(1.45)
    }

    fn bricks_remaining(&self) -> usize {
        self.bricks
            .iter()
            .flat_map(|row| row.iter())
            .filter(|&&b| b)
            .count()
    }
}

fn brick_row_style(row: usize) -> (Color, u32) {
    match row {
        0 => (Color::Red, 40),
        1 => (Color::Yellow, 30),
        2 => (Color::Green, 20),
        _ => (Color::Cyan, 10),
    }
}

impl Game for BreakoutGame {
    fn kind(&self) -> GameKind {
        GameKind::Breakout
    }

    fn controls_hint(&self) -> &'static str {
        "A/D/Arrows:Paddle | Space:Launch"
    }

    fn objective(&self) -> String {
        format!(
            "Reach {} pts smashing firewall layers to unlock shell.",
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
        65
    }

    fn handle_input(&mut self, input: GameInput) {
        if self.status != GameStatus::Playing {
            return;
        }
        match input {
            GameInput::Left => {
                self.paddle_x = (self.paddle_x - 4).max(0);
                if !self.launched {
                    self.ball_x = (self.paddle_x as f32) + (self.paddle_w as f32) / 2.0;
                }
            }
            GameInput::Right => {
                self.paddle_x = (self.paddle_x + 4).min((ARENA_W as i32) - self.paddle_w);
                if !self.launched {
                    self.ball_x = (self.paddle_x as f32) + (self.paddle_w as f32) / 2.0;
                }
            }
            GameInput::Action | GameInput::Up => {
                self.launched = true;
            }
            GameInput::Restart => self.reset(),
            GameInput::Down | GameInput::Secondary => {}
        }
    }

    fn tick(&mut self) {
        if self.status != GameStatus::Playing || !self.launched {
            return;
        }

        let prev_x = self.ball_x;
        let prev_y = self.ball_y;
        let mut next_x = prev_x + self.vel_x;
        let mut next_y = prev_y + self.vel_y;

        // Left / right wall bounce
        if next_x < 0.0 {
            next_x = -next_x;
            self.vel_x = self.vel_x.abs();
        } else if next_x >= (ARENA_W - 1) as f32 {
            next_x = ((ARENA_W - 1) as f32) * 2.0 - next_x;
            self.vel_x = -self.vel_x.abs();
        }

        // Top ceiling bounce
        if next_y < 0.0 {
            next_y = -next_y;
            self.vel_y = self.vel_y.abs();
        }

        // Brick collision (rows 1..=4 in arena coordinates)
        let gx = next_x.round() as i32;
        let gy = next_y.round() as i32;
        if gy >= 1 && (gy as usize) <= BRICK_ROWS && gx >= 0 && (gx as usize) < ARENA_W {
            let row = (gy as usize) - 1;
            let col = (gx as usize) / BRICK_W;
            if col < BRICK_COLS && self.bricks[row][col] {
                self.bricks[row][col] = false;
                let (_, pts) = brick_row_style(row);
                self.score += pts;

                // Determine bounce axis
                let prev_gy = prev_y.round() as i32;
                if prev_gy != gy {
                    self.vel_y = -self.vel_y;
                } else {
                    self.vel_x = -self.vel_x;
                }

                if self.bricks_remaining() == 0 {
                    self.score += 100;
                    self.wave += 1;
                    if self.score >= self.target_score {
                        self.status = GameStatus::Won;
                        return;
                    }
                    self.bricks = [[true; BRICK_COLS]; BRICK_ROWS];
                    self.reset_ball_on_paddle();
                    return;
                }

                if self.score >= self.target_score {
                    self.status = GameStatus::Won;
                    return;
                }
            }
        }

        // Paddle collision
        if self.vel_y > 0.0 && next_y >= (PADDLE_Y as f32) - 0.5 && prev_y < PADDLE_Y as f32 {
            let p_left = (self.paddle_x as f32) - 0.6;
            let p_right = (self.paddle_x + self.paddle_w) as f32 + 0.6;
            if next_x >= p_left && next_x <= p_right {
                let center = (self.paddle_x as f32) + (self.paddle_w as f32) / 2.0;
                let rel = ((next_x - center) / ((self.paddle_w as f32) / 2.0)).clamp(-1.0, 1.0);
                let speed = self.ball_speed();
                self.vel_x = (rel * 1.05 * speed).clamp(-1.35, 1.35);
                if self.vel_x.abs() < 0.25 {
                    self.vel_x = if rel >= 0.0 { 0.35 } else { -0.35 };
                }
                self.vel_y = -(speed * 0.72).max(0.55);
                next_y = (PADDLE_Y - 1) as f32;
            }
        }

        // Bottom void miss
        if next_y >= ARENA_H as f32 {
            self.lives = self.lives.saturating_sub(1);
            if self.lives == 0 {
                self.status = GameStatus::GameOver;
            } else {
                self.reset_ball_on_paddle();
            }
            return;
        }

        self.ball_x = next_x.clamp(0.0, (ARENA_W - 1) as f32);
        self.ball_y = next_y.clamp(0.0, (ARENA_H - 1) as f32);
    }

    fn reset(&mut self) {
        self.bricks = [[true; BRICK_COLS]; BRICK_ROWS];
        self.paddle_x = (ARENA_W as i32 - self.paddle_w) / 2;
        self.lives = 3;
        self.wave = 1;
        self.score = 0;
        self.status = GameStatus::Playing;
        self.reset_ball_on_paddle();
    }

    fn render(&self, canvas: &mut Canvas) {
        canvas.clear();
        canvas.draw_box(1, 0, ARENA_W + 2, ARENA_H + 2, Color::DarkGrey);

        let ox = 2usize;
        let oy = 1usize;

        // Draw bricks
        for (r, brick_row) in self.bricks.iter().enumerate() {
            let (fg, _) = brick_row_style(r);
            for (c, &alive) in brick_row.iter().enumerate() {
                if alive {
                    canvas.put_str(ox + c * BRICK_W, oy + 1 + r, "[===]", fg, true);
                }
            }
        }

        // Launch prompt
        if !self.launched && self.status == GameStatus::Playing {
            canvas.put_centered(oy + 8, "PRESS [SPACE] TO LAUNCH PROBE", Color::Cyan, true);
        }

        // Paddle: <=======>
        let inner_len = (self.paddle_w as usize).saturating_sub(2);
        let paddle_str = format!("<{}>", "=".repeat(inner_len));
        canvas.put_str(
            ox + self.paddle_x as usize,
            oy + PADDLE_Y,
            &paddle_str,
            Color::White,
            true,
        );

        // Ball
        let bx = (self.ball_x.round() as usize).min(ARENA_W - 1);
        let by = (self.ball_y.round() as usize).min(ARENA_H - 1);
        canvas.set(ox + bx, oy + by, 'O', Color::Yellow, true);
    }

    fn extra_status(&self) -> String {
        format!("HP:{} W:{}", self.lives, self.wave)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ball_breaks_brick_and_scores() {
        let mut game = BreakoutGame::new(Difficulty::Easy);
        game.launched = true;
        game.ball_x = 2.0;
        game.ball_y = 5.0;
        game.vel_x = 0.0;
        game.vel_y = -1.0;

        game.tick();

        assert!(!game.bricks[3][0]);
        assert_eq!(game.score(), 10);
        assert!(game.vel_y > 0.0);
    }

    #[test]
    fn missing_ball_loses_life_and_ends_game() {
        let mut game = BreakoutGame::new(Difficulty::Normal);
        game.lives = 1;
        game.launched = true;
        game.paddle_x = 0;
        game.ball_x = 60.0;
        game.ball_y = (ARENA_H - 1) as f32;
        game.vel_x = 0.0;
        game.vel_y = 1.5;

        game.tick();

        assert_eq!(game.status(), GameStatus::GameOver);
    }
}
