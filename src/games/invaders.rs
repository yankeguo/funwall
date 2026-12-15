use rand::Rng;

use crate::cli::Difficulty;
use crate::games::{Canvas, Color, Game, GameInput, GameKind, GameStatus};

const ARENA_W: i32 = 72;
const ARENA_H: i32 = 14;
const PLAYER_Y: i32 = 13;
const BUNKER_Y: i32 = 10;

#[derive(Debug, Clone)]
struct Alien {
    x: i32,
    y: i32,
    row_type: u8,
    alive: bool,
}

#[derive(Debug, Clone, Copy)]
struct Bullet {
    x: i32,
    y: i32,
}

#[derive(Debug, Clone, Copy)]
struct Ufo {
    x: i32,
    dir: i32,
}

pub struct InvadersGame {
    difficulty: Difficulty,
    player_x: i32,
    lives: u8,
    wave: u32,
    aliens: Vec<Alien>,
    alien_dir: i32,
    alien_frame: bool,
    player_bullets: Vec<Bullet>,
    alien_bullets: Vec<Bullet>,
    bunkers: [[bool; ARENA_W as usize]; 2],
    ufo: Option<Ufo>,
    fire_cooldown: u32,
    tick_count: u32,
    score: u32,
    target_score: u32,
    status: GameStatus,
}

impl InvadersGame {
    pub fn new(difficulty: Difficulty) -> Self {
        let target_score = match difficulty {
            Difficulty::Easy => 300,
            Difficulty::Normal => 1000,
            Difficulty::Hard => 2500,
        };
        let mut game = Self {
            difficulty,
            player_x: ARENA_W / 2,
            lives: 3,
            wave: 1,
            aliens: Vec::new(),
            alien_dir: 1,
            alien_frame: false,
            player_bullets: Vec::new(),
            alien_bullets: Vec::new(),
            bunkers: [[false; ARENA_W as usize]; 2],
            ufo: None,
            fire_cooldown: 0,
            tick_count: 0,
            score: 0,
            target_score,
            status: GameStatus::Playing,
        };
        game.reset();
        game
    }

    fn init_bunkers(&mut self) {
        self.bunkers = [[false; ARENA_W as usize]; 2];
        for center in [12usize, 28, 44, 60] {
            for dx in 0..7 {
                let x = center - 3 + dx;
                self.bunkers[0][x] = true;
                if dx != 3 {
                    self.bunkers[1][x] = true;
                }
            }
        }
    }

    fn spawn_wave(&mut self) {
        self.aliens.clear();
        self.alien_dir = 1;
        self.player_bullets.clear();
        self.alien_bullets.clear();

        let top_offset = ((self.wave.saturating_sub(1)) as i32).min(2);
        for row in 0..4 {
            for col in 0..8 {
                self.aliens.push(Alien {
                    x: 8 + col * 6,
                    y: 1 + top_offset + row,
                    row_type: row as u8,
                    alive: true,
                });
            }
        }
    }

    fn hit_bunker(&mut self, x: i32, y: i32) -> bool {
        if !(0..ARENA_W).contains(&x) {
            return false;
        }
        if y == BUNKER_Y || y == BUNKER_Y + 1 {
            let row = (y - BUNKER_Y) as usize;
            let col = x as usize;
            if self.bunkers[row][col] {
                self.bunkers[row][col] = false;
                return true;
            }
        }
        false
    }

    fn alien_move_interval(&self) -> u32 {
        let alive = self.aliens.iter().filter(|a| a.alive).count() as u32;
        let base: u32 = match self.difficulty {
            Difficulty::Easy => 9,
            Difficulty::Normal => 7,
            Difficulty::Hard => 5,
        };
        let wave_bonus = self.wave.saturating_sub(1).min(3);
        let speed_scale: u32 = match alive {
            0..=4 => 2,
            5..=10 => 3,
            11..=18 => 4,
            _ => base,
        };
        speed_scale.saturating_sub(wave_bonus).max(2)
    }

    fn step_aliens(&mut self) {
        self.alien_frame = !self.alien_frame;
        let hit_edge = self.aliens.iter().any(|a| {
            a.alive
                && ((self.alien_dir > 0 && a.x + 3 >= ARENA_W - 1)
                    || (self.alien_dir < 0 && a.x <= 1))
        });

        if hit_edge {
            self.alien_dir = -self.alien_dir;
            for alien in &mut self.aliens {
                if alien.alive {
                    alien.y += 1;
                    // Erode bunkers if aliens descend into them
                    if alien.y == BUNKER_Y || alien.y == BUNKER_Y + 1 {
                        let row = (alien.y - BUNKER_Y) as usize;
                        for dx in 0..3 {
                            let bx = (alien.x + dx) as usize;
                            if bx < ARENA_W as usize {
                                self.bunkers[row][bx] = false;
                            }
                        }
                    }
                    if alien.y >= PLAYER_Y - 1 {
                        self.status = GameStatus::GameOver;
                    }
                }
            }
        } else {
            for alien in &mut self.aliens {
                if alien.alive {
                    alien.x += self.alien_dir * 2;
                }
            }
        }
    }

    fn maybe_fire_alien_bullet(&mut self) {
        let max_shots = match self.difficulty {
            Difficulty::Easy => 2,
            Difficulty::Normal => 3,
            Difficulty::Hard => 4,
        };
        if self.alien_bullets.len() >= max_shots {
            return;
        }
        let fire_chance = match self.difficulty {
            Difficulty::Easy => 12,
            Difficulty::Normal => 18,
            Difficulty::Hard => 26,
        };
        let mut rng = rand::thread_rng();
        if rng.gen_range(0..100) >= fire_chance {
            return;
        }
        let shooters: Vec<(i32, i32)> = self
            .aliens
            .iter()
            .filter(|a| a.alive)
            .map(|a| (a.x + 1, a.y + 1))
            .collect();
        if !shooters.is_empty() {
            let (sx, sy) = shooters[rng.gen_range(0..shooters.len())];
            self.alien_bullets.push(Bullet { x: sx, y: sy });
        }
    }
}

fn alien_glyph(row_type: u8, frame: bool) -> (&'static str, Color, u32) {
    match row_type {
        0 => (if frame { "/M\\" } else { "\\M/" }, Color::Magenta, 30),
        1 => (if frame { "{W}" } else { "{w}" }, Color::Cyan, 20),
        _ => (if frame { "<o>" } else { ">o<" }, Color::Green, 10),
    }
}

impl Game for InvadersGame {
    fn kind(&self) -> GameKind {
        GameKind::Invaders
    }

    fn controls_hint(&self) -> &'static str {
        "A/D/Arrows:Move | Space:Fire"
    }

    fn objective(&self) -> String {
        format!(
            "Reach {} pts defending the perimeter to clear verification.",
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
        75
    }

    fn handle_input(&mut self, input: GameInput) {
        if self.status != GameStatus::Playing {
            return;
        }
        match input {
            GameInput::Left => {
                self.player_x = (self.player_x - 3).max(2);
            }
            GameInput::Right => {
                self.player_x = (self.player_x + 3).min(ARENA_W - 3);
            }
            GameInput::Action | GameInput::Up => {
                if self.fire_cooldown == 0 && self.player_bullets.len() < 2 {
                    self.player_bullets.push(Bullet {
                        x: self.player_x,
                        y: PLAYER_Y - 1,
                    });
                    self.fire_cooldown = 2;
                }
            }
            GameInput::Restart => self.reset(),
            GameInput::Down | GameInput::Secondary => {}
        }
    }

    fn tick(&mut self) {
        if self.status != GameStatus::Playing {
            return;
        }
        self.tick_count += 1;
        self.fire_cooldown = self.fire_cooldown.saturating_sub(1);

        // Move player bullets upward
        let mut next_pbullets = Vec::with_capacity(self.player_bullets.len());
        for mut b in std::mem::take(&mut self.player_bullets) {
            if self.hit_bunker(b.x, b.y) {
                continue;
            }
            // Check UFO hit
            if let Some(ufo) = self.ufo
                && b.y == 0
                && b.x >= ufo.x
                && b.x < ufo.x + 5
            {
                self.score += 100;
                self.ufo = None;
                continue;
            }
            // Check alien hit
            let mut hit = false;
            for alien in &mut self.aliens {
                if alien.alive && b.y == alien.y && b.x >= alien.x && b.x < alien.x + 3 {
                    alien.alive = false;
                    let (_, _, pts) = alien_glyph(alien.row_type, false);
                    self.score += pts;
                    hit = true;
                    break;
                }
            }
            if hit {
                continue;
            }
            b.y -= 1;
            if b.y >= 0 {
                next_pbullets.push(b);
            }
        }
        self.player_bullets = next_pbullets;

        // Move alien bullets downward (every 2 ticks)
        if self.tick_count.is_multiple_of(2) {
            let mut next_abullets = Vec::with_capacity(self.alien_bullets.len());
            for mut b in std::mem::take(&mut self.alien_bullets) {
                if self.hit_bunker(b.x, b.y) {
                    continue;
                }
                if b.y == PLAYER_Y && (b.x - self.player_x).abs() <= 2 {
                    self.lives = self.lives.saturating_sub(1);
                    if self.lives == 0 {
                        self.status = GameStatus::GameOver;
                        return;
                    }
                    continue;
                }
                b.y += 1;
                if b.y < ARENA_H {
                    next_abullets.push(b);
                }
            }
            self.alien_bullets = next_abullets;
        }

        // Move or spawn bonus UFO
        if self.tick_count.is_multiple_of(2) {
            if let Some(mut ufo) = self.ufo {
                ufo.x += ufo.dir * 2;
                if ufo.x < -5 || ufo.x >= ARENA_W {
                    self.ufo = None;
                } else {
                    self.ufo = Some(ufo);
                }
            } else if self.tick_count.is_multiple_of(70) {
                let mut rng = rand::thread_rng();
                if rng.gen_bool(0.5) {
                    self.ufo = Some(Ufo { x: 0, dir: 1 });
                } else {
                    self.ufo = Some(Ufo {
                        x: ARENA_W - 5,
                        dir: -1,
                    });
                }
            }
        }

        // March aliens & fire back
        if self.tick_count.is_multiple_of(self.alien_move_interval()) {
            self.step_aliens();
            if self.status != GameStatus::Playing {
                return;
            }
            self.maybe_fire_alien_bullet();
        }

        // Check wave cleared
        if self.aliens.iter().all(|a| !a.alive) {
            self.score += 150;
            self.wave += 1;
            self.spawn_wave();
        }

        if self.score >= self.target_score {
            self.status = GameStatus::Won;
        }
    }

    fn reset(&mut self) {
        self.player_x = ARENA_W / 2;
        self.lives = 3;
        self.wave = 1;
        self.score = 0;
        self.ufo = None;
        self.fire_cooldown = 0;
        self.tick_count = 0;
        self.status = GameStatus::Playing;
        self.init_bunkers();
        self.spawn_wave();
    }

    fn render(&self, canvas: &mut Canvas) {
        canvas.clear();
        canvas.draw_box(1, 0, (ARENA_W as usize) + 2, (ARENA_H as usize) + 2, Color::DarkGrey);

        let ox = 2usize;
        let oy = 1usize;

        // UFO
        if let Some(ufo) = self.ufo {
            for (i, ch) in "<===>".chars().enumerate() {
                let ux = ufo.x + i as i32;
                if (0..ARENA_W).contains(&ux) {
                    canvas.set(ox + ux as usize, oy, ch, Color::Yellow, true);
                }
            }
        }

        // Aliens
        for alien in &self.aliens {
            if !alien.alive || alien.y < 0 || alien.y >= ARENA_H {
                continue;
            }
            let (glyph, fg, _) = alien_glyph(alien.row_type, self.alien_frame);
            for (i, ch) in glyph.chars().enumerate() {
                let ax = alien.x + i as i32;
                if (0..ARENA_W).contains(&ax) {
                    canvas.set(ox + ax as usize, oy + alien.y as usize, ch, fg, true);
                }
            }
        }

        // Bunkers
        for (row, bunker_row) in self.bunkers.iter().enumerate() {
            for (col, &intact) in bunker_row.iter().enumerate() {
                if intact {
                    canvas.set(ox + col, oy + (BUNKER_Y as usize) + row, '#', Color::Green, false);
                }
            }
        }

        // Bullets
        for b in &self.player_bullets {
            if b.x >= 0 && b.x < ARENA_W && b.y >= 0 && b.y < ARENA_H {
                canvas.set(ox + b.x as usize, oy + b.y as usize, '|', Color::White, true);
            }
        }
        for b in &self.alien_bullets {
            if b.x >= 0 && b.x < ARENA_W && b.y >= 0 && b.y < ARENA_H {
                canvas.set(ox + b.x as usize, oy + b.y as usize, '!', Color::Red, true);
            }
        }

        // Player cannon: /_^_\
        let px = (self.player_x - 2).max(0) as usize;
        canvas.put_str(ox + px, oy + PLAYER_Y as usize, "/_^_\\", Color::Cyan, true);
    }

    fn extra_status(&self) -> String {
        format!("HP:{} W:{}", self.lives, self.wave)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_shot_destroys_alien_and_scores() {
        let mut game = InvadersGame::new(Difficulty::Easy);
        let target = game.aliens[0].clone();
        game.player_bullets.push(Bullet {
            x: target.x + 1,
            y: target.y,
        });
        game.tick();
        assert!(!game.aliens[0].alive);
        assert!(game.score() >= 30);
    }

    #[test]
    fn alien_bullet_reduces_lives_to_game_over() {
        let mut game = InvadersGame::new(Difficulty::Normal);
        game.lives = 1;
        game.tick_count = 1; // next tick is even -> alien bullets move
        game.alien_bullets.push(Bullet {
            x: game.player_x,
            y: PLAYER_Y,
        });
        game.tick();
        assert_eq!(game.status(), GameStatus::GameOver);
    }
}
