use rand::Rng;

use crate::cli::Difficulty;
use crate::games::{Canvas, Color, Game, GameInput, GameKind, GameStatus};

#[derive(Debug, Clone)]
struct GuessRow {
    guess: Vec<u8>,
    exact: usize,
    near: usize,
}

pub struct MastermindGame {
    code_len: usize,
    max_digit: u8,
    max_attempts: usize,
    rounds_required: u32,
    points_per_round: u32,
    round: u32,
    secret: Vec<u8>,
    current: Vec<u8>,
    history: Vec<GuessRow>,
    status_msg: String,
    score: u32,
    target_score: u32,
    status: GameStatus,
}

impl MastermindGame {
    pub fn new(difficulty: Difficulty) -> Self {
        let (code_len, max_digit, max_attempts, rounds_required, points_per_round) =
            match difficulty {
                Difficulty::Easy => (4, 6, 10, 2, 100),
                Difficulty::Normal => (4, 6, 10, 3, 100),
                Difficulty::Hard => (5, 8, 12, 3, 150),
            };
        let mut game = Self {
            code_len,
            max_digit,
            max_attempts,
            rounds_required,
            points_per_round,
            round: 1,
            secret: Vec::new(),
            current: Vec::new(),
            history: Vec::new(),
            status_msg: String::new(),
            score: 0,
            target_score: rounds_required * points_per_round,
            status: GameStatus::Playing,
        };
        game.reset();
        game
    }

    fn start_round(&mut self) {
        let mut rng = rand::thread_rng();
        self.secret = (0..self.code_len)
            .map(|_| rng.gen_range(1..=self.max_digit))
            .collect();
        self.current.clear();
        self.history.clear();
        self.status_msg = format!(
            "Enter {} digits (1-{}), then press Enter.",
            self.code_len, self.max_digit
        );
    }

    fn submit(&mut self) {
        if self.current.len() < self.code_len {
            self.status_msg = format!(
                "Need {} digits before submitting (have {}).",
                self.code_len,
                self.current.len()
            );
            return;
        }
        let guess = std::mem::take(&mut self.current);
        let (exact, near) = evaluate_guess(&self.secret, &guess);
        self.history.push(GuessRow { guess, exact, near });

        if exact == self.code_len {
            self.score += self.points_per_round;
            if self.round >= self.rounds_required {
                self.status = GameStatus::Won;
            } else {
                self.round += 1;
                self.start_round();
                self.status_msg = format!(
                    "Cipher cracked! Now cracking Round {}/{}.",
                    self.round, self.rounds_required
                );
            }
        } else if self.history.len() >= self.max_attempts {
            self.status = GameStatus::GameOver;
            let code_str: String = self.secret.iter().map(|d| char::from(b'0' + *d)).collect();
            self.status_msg = format!("Out of attempts. Secret code was [{code_str}].");
        } else {
            self.status_msg = format!(
                "Result: {exact} EXACT, {near} NEAR. {} tries left.",
                self.max_attempts - self.history.len()
            );
        }
    }
}

fn evaluate_guess(secret: &[u8], guess: &[u8]) -> (usize, usize) {
    let mut exact = 0usize;
    let mut sec_counts = [0usize; 10];
    let mut gue_counts = [0usize; 10];

    for (&s, &g) in secret.iter().zip(guess.iter()) {
        if s == g {
            exact += 1;
        } else {
            sec_counts[s as usize] += 1;
            gue_counts[g as usize] += 1;
        }
    }

    let near: usize = sec_counts
        .iter()
        .zip(gue_counts.iter())
        .map(|(a, b)| (*a).min(*b))
        .sum();
    (exact, near)
}

impl Game for MastermindGame {
    fn kind(&self) -> GameKind {
        GameKind::Mastermind
    }

    fn controls_hint(&self) -> &'static str {
        if self.max_digit <= 6 {
            "1-6:Digit | BS:Del | Enter:Submit"
        } else {
            "1-8:Digit | BS:Del | Enter:Submit"
        }
    }

    fn objective(&self) -> String {
        format!(
            "Crack {} hidden {}-digit ciphers (digits 1-{}, repeats allowed).",
            self.rounds_required, self.code_len, self.max_digit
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
            GameInput::Digit(d) if d >= 1 && d <= self.max_digit => {
                if self.current.len() < self.code_len {
                    self.current.push(d);
                }
            }
            GameInput::Digit(d) => {
                self.status_msg = format!("Invalid digit {d}: use digits 1-{}.", self.max_digit);
            }
            GameInput::Backspace | GameInput::Undo => {
                self.current.pop();
            }
            GameInput::Action => self.submit(),
            GameInput::Restart => self.reset(),
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.round = 1;
        self.score = 0;
        self.status = GameStatus::Playing;
        self.start_round();
    }

    fn render(&self, canvas: &mut Canvas) {
        canvas.clear();

        // Left guess log box: x=1, y=0, w=45, h=16
        let lx = 1usize;
        let ly = 0usize;
        canvas.draw_box(lx, ly, 45, 16, Color::Cyan);
        canvas.put_str(
            lx + 2,
            ly,
            &format!(
                "[ CIPHER LOG - ROUND {}/{} ]",
                self.round, self.rounds_required
            ),
            Color::Cyan,
            true,
        );

        // Render up to 12 previous attempts
        for (i, row) in self.history.iter().enumerate().take(12) {
            let y = ly + 1 + i;
            let mut digits = String::with_capacity(row.guess.len() * 2);
            for &d in &row.guess {
                digits.push(char::from(b'0' + d));
                digits.push(' ');
            }
            canvas.put_str(
                lx + 2,
                y,
                &format!("#{:02}  [ {digits}]", i + 1),
                Color::White,
                false,
            );
            let feedback_x = lx + 22;
            canvas.put_str(
                feedback_x,
                y,
                &format!("| EXACT:{}", row.exact),
                if row.exact > 0 {
                    Color::Green
                } else {
                    Color::DarkGrey
                },
                row.exact > 0,
            );
            canvas.put_str(
                feedback_x + 11,
                y,
                &format!("NEAR:{}", row.near),
                if row.near > 0 {
                    Color::Yellow
                } else {
                    Color::DarkGrey
                },
                row.near > 0,
            );
        }

        // Current input line at row 13
        let mut slots = String::with_capacity(self.code_len * 2);
        for idx in 0..self.code_len {
            if let Some(&d) = self.current.get(idx) {
                slots.push(char::from(b'0' + d));
            } else {
                slots.push('_');
            }
            slots.push(' ');
        }
        canvas.put_str(
            lx + 2,
            13,
            &format!(">>   [ {slots}]  <Enter>"),
            Color::Yellow,
            true,
        );
        canvas.put_str_clipped(lx + 2, 14, 41, &self.status_msg, Color::DarkGrey, false);

        // Right protocol box: x=47, y=0, w=28, h=16
        let rx = 47usize;
        let ry = 0usize;
        canvas.draw_box(rx, ry, 28, 16, Color::DarkGrey);
        canvas.put_str(rx + 2, ry, "[ DECRYPTION SPEC ]", Color::White, true);

        let left = self.max_attempts.saturating_sub(self.history.len());
        let rounds_cracked = if self.status == GameStatus::Won {
            self.rounds_required
        } else {
            self.round.saturating_sub(1)
        };
        canvas.put_str(
            rx + 2,
            2,
            &format!("CODE LEN : {} digits", self.code_len),
            Color::White,
            false,
        );
        canvas.put_str(
            rx + 2,
            3,
            &format!("DIGITS   : 1 .. {}", self.max_digit),
            Color::Cyan,
            true,
        );
        canvas.put_str(rx + 2, 4, "REPEATS  : Allowed", Color::White, false);
        canvas.put_str(
            rx + 2,
            5,
            &format!("ATTEMPTS : {left:>2} / {:<2} left", self.max_attempts),
            if left <= 3 { Color::Red } else { Color::Green },
            true,
        );
        canvas.put_str(
            rx + 2,
            6,
            &format!(
                "ROUNDS   : {rounds_cracked} / {} cracked",
                self.rounds_required
            ),
            Color::Yellow,
            false,
        );

        canvas.put_str(rx + 2, 8, "----- CLUE GUIDE -----", Color::DarkGrey, false);
        canvas.put_str(rx + 2, 9, "EXACT : right digit &", Color::Green, true);
        canvas.put_str(rx + 2, 10, "        right position", Color::Green, false);
        canvas.put_str(rx + 2, 11, "NEAR  : right digit,", Color::Yellow, true);
        canvas.put_str(rx + 2, 12, "        wrong position", Color::Yellow, false);
        canvas.put_str(rx + 2, 14, "Type digits + Enter", Color::DarkGrey, false);
    }

    fn extra_status(&self) -> String {
        format!(
            "RND:{}/{} TRY:{}",
            self.round,
            self.rounds_required,
            self.max_attempts.saturating_sub(self.history.len())
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_exact_and_near_with_duplicates() {
        assert_eq!(evaluate_guess(&[1, 1, 2, 3], &[1, 2, 1, 1]), (1, 2));
        assert_eq!(evaluate_guess(&[1, 2, 3, 4], &[1, 2, 3, 4]), (4, 0));
        assert_eq!(evaluate_guess(&[1, 2, 3, 4], &[4, 3, 2, 1]), (0, 4));
        assert_eq!(evaluate_guess(&[1, 1, 1, 1], &[1, 2, 2, 2]), (1, 0));
    }

    #[test]
    fn cracking_all_rounds_wins() {
        let mut game = MastermindGame::new(Difficulty::Easy);
        for _ in 0..game.rounds_required {
            let secret = game.secret.clone();
            for d in secret {
                game.handle_input(GameInput::Digit(d));
            }
            game.handle_input(GameInput::Action);
        }
        assert_eq!(game.status(), GameStatus::Won);
        assert_eq!(game.score(), game.target_score());

        let mut canvas = Canvas::new(crate::games::CANVAS_WIDTH, crate::games::CANVAS_HEIGHT);
        game.render(&mut canvas);
        let row6: String = (0..canvas.width)
            .map(|x| canvas.get(x, 6).unwrap().ch)
            .collect();
        assert!(row6.contains("ROUNDS   : 2 / 2 cracked"));
    }

    #[test]
    fn out_of_range_digit_reports_valid_range_and_controls_match_difficulty() {
        let mut normal = MastermindGame::new(Difficulty::Normal);
        assert!(normal.controls_hint().starts_with("1-6:"));
        normal.handle_input(GameInput::Digit(8));
        assert_eq!(normal.current, Vec::<u8>::new());
        assert!(normal.status_msg.contains("1-6"));

        let hard = MastermindGame::new(Difficulty::Hard);
        assert!(hard.controls_hint().starts_with("1-8:"));
    }
}
