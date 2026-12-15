use std::io::{self, Write};

use crossterm::{
    cursor::{Hide, MoveTo, Show},
    queue,
    style::{Attribute, Color as TermColor, ResetColor, SetAttribute, SetForegroundColor},
    terminal::{
        self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode,
        enable_raw_mode,
    },
};

use crate::games::{CANVAS_HEIGHT, CANVAS_WIDTH, Canvas, Cell, Color};

pub const FRAME_WIDTH: usize = 80;
pub const FRAME_HEIGHT: usize = 24;

pub struct TerminalGuard {
    restored: bool,
}

impl TerminalGuard {
    pub fn enter() -> io::Result<Self> {
        enable_raw_mode()?;
        let mut out = io::stdout();
        if let Err(err) = queue!(out, EnterAlternateScreen, Hide, Clear(ClearType::All))
            .and_then(|()| out.flush())
        {
            let _ = queue!(out, ResetColor, Show, LeaveAlternateScreen);
            let _ = out.flush();
            let _ = disable_raw_mode();
            return Err(err);
        }
        Ok(Self { restored: false })
    }

    pub fn restore(&mut self) {
        if self.restored {
            return;
        }
        self.restored = true;
        let mut out = io::stdout();
        let _ = queue!(out, ResetColor, Show, LeaveAlternateScreen);
        let _ = out.flush();
        let _ = disable_raw_mode();
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        self.restore();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    None,
    GameOver { score: u32, target: u32 },
    StageCleared { stage: u32, score: u32 },
    Verified { score: u32 },
}

pub struct FrameMeta<'a> {
    pub banner: &'a str,
    pub session_id: &'a str,
    pub codename: &'a str,
    pub score: u32,
    pub target_score: u32,
    pub stage: u32,
    pub total_stages: Option<u32>,
    pub elapsed_secs: u64,
    pub extra_status: &'a str,
    pub objective: &'a str,
    pub controls: &'a str,
    pub can_switch: bool,
    pub overlay: Overlay,
}

pub struct Renderer {
    frame: Canvas,
    prev_frame: Canvas,
    has_prev: bool,
    last_term_size: (u16, u16),
    buffer: Vec<u8>,
}

impl Renderer {
    pub fn new() -> Self {
        Self {
            frame: Canvas::new(FRAME_WIDTH, FRAME_HEIGHT),
            prev_frame: Canvas::new(FRAME_WIDTH, FRAME_HEIGHT),
            has_prev: false,
            last_term_size: (0, 0),
            buffer: Vec::with_capacity(8192),
        }
    }

    pub fn draw(&mut self, game_canvas: &Canvas, meta: &FrameMeta<'_>) -> io::Result<()> {
        let (term_w, term_h) = terminal::size().unwrap_or((80, 24));
        self.compose_frame(game_canvas, meta);
        self.encode_frame(term_w, term_h)?;

        if !self.buffer.is_empty() {
            let mut out = io::stdout();
            out.write_all(&self.buffer)?;
            out.flush()?;
        }
        Ok(())
    }

    fn encode_frame(&mut self, term_w: u16, term_h: u16) -> io::Result<()> {
        let resized = (term_w, term_h) != self.last_term_size;
        self.last_term_size = (term_w, term_h);

        self.buffer.clear();

        let tw = term_w as usize;
        let th = term_h as usize;

        if tw < 40 || th < 14 {
            self.has_prev = false;
            queue!(
                self.buffer,
                Clear(ClearType::All),
                MoveTo(0, 0),
                SetForegroundColor(TermColor::Yellow)
            )?;
            write!(
                self.buffer,
                "Terminal too small ({tw}x{th}). Resize to at least 80x24."
            )?;
            queue!(self.buffer, ResetColor)?;
            return Ok(());
        }

        let full_redraw = resized || !self.has_prev;
        if full_redraw {
            queue!(self.buffer, Clear(ClearType::All))?;
        }

        let offset_x = tw.saturating_sub(FRAME_WIDTH) / 2;
        let offset_y = th.saturating_sub(FRAME_HEIGHT) / 2;
        let visible_w = FRAME_WIDTH.min(tw);
        let visible_h = FRAME_HEIGHT.min(th);

        let mut cur_fg = Color::Default;
        let mut cur_bold = false;
        let mut wrote_any = false;

        for y in 0..visible_h {
            let mut cursor_x: Option<usize> = None;
            for x in 0..visible_w {
                let cell = self.frame.get(x, y).unwrap_or_default();
                if !full_redraw && self.prev_frame.get(x, y) == Some(cell) {
                    continue;
                }

                if !wrote_any {
                    queue!(self.buffer, ResetColor)?;
                    wrote_any = true;
                }

                if cursor_x != Some(x) {
                    queue!(
                        self.buffer,
                        MoveTo((offset_x + x) as u16, (offset_y + y) as u16)
                    )?;
                }

                if cell.bold != cur_bold {
                    if cell.bold {
                        queue!(self.buffer, SetAttribute(Attribute::Bold))?;
                    } else {
                        queue!(self.buffer, SetAttribute(Attribute::NormalIntensity))?;
                    }
                    cur_bold = cell.bold;
                }
                if cell.fg != cur_fg {
                    queue!(self.buffer, SetForegroundColor(to_term_color(cell.fg)))?;
                    cur_fg = cell.fg;
                }

                let mut utf8 = [0u8; 4];
                let s = cell.ch.encode_utf8(&mut utf8);
                self.buffer.extend_from_slice(s.as_bytes());
                cursor_x = Some(x + 1);
            }
        }

        if wrote_any {
            queue!(self.buffer, ResetColor)?;
        }

        self.prev_frame.copy_from(&self.frame);
        self.has_prev = true;
        Ok(())
    }

    fn compose_frame(&mut self, game_canvas: &Canvas, meta: &FrameMeta<'_>) {
        self.frame.clear();

        // Outer borders (80x24 pure ASCII)
        let double_line = format!("+{}+", "=".repeat(FRAME_WIDTH - 2));
        let single_line = format!("+{}+", "-".repeat(FRAME_WIDTH - 2));

        self.frame.put_str(0, 0, &double_line, Color::Cyan, true);
        self.frame
            .put_str(0, 3, &single_line, Color::DarkGrey, false);
        self.frame
            .put_str(0, 20, &single_line, Color::DarkGrey, false);
        self.frame.put_str(0, 23, &double_line, Color::Cyan, true);

        for y in 1..23 {
            if y == 3 || y == 20 {
                continue;
            }
            let border_color = if (3..=20).contains(&y) {
                Color::DarkGrey
            } else {
                Color::Cyan
            };
            self.frame.set(0, y, '|', border_color, false);
            self.frame.set(FRAME_WIDTH - 1, y, '|', border_color, false);
        }

        // Row 1: Security Gateway header
        let header_left = format!(" [{}] HUMAN VERIFICATION REQUIRED", meta.banner);
        let header_right = format!("SESSION: {} ", meta.session_id);
        self.frame
            .put_str(1, 1, &truncate(&header_left, 52), Color::Yellow, true);
        let rx = FRAME_WIDTH
            .saturating_sub(1)
            .saturating_sub(header_right.len());
        self.frame
            .put_str(rx, 1, &header_right, Color::DarkGrey, false);

        // Row 2: Telemetry bar (Module, Score/Target, Stage, Elapsed, Extra)
        let stage_str = match meta.total_stages {
            Some(total) => format!("{}/{}", meta.stage, total),
            None => format!("{}/INF", meta.stage),
        };
        let mins = meta.elapsed_secs / 60;
        let secs = meta.elapsed_secs % 60;
        let extra = if meta.extra_status.is_empty() {
            String::new()
        } else {
            format!(" | {}", meta.extra_status)
        };
        let status_line = format!(
            " MOD: {} | SCORE: {:>4}/{:<4} | STG: {} | {:02}:{:02}{}",
            meta.codename, meta.score, meta.target_score, stage_str, mins, secs, extra
        );
        self.frame.put_str(
            1,
            2,
            &truncate(&status_line, FRAME_WIDTH - 2),
            Color::White,
            false,
        );

        // Highlight score if target reached
        if meta.score >= meta.target_score && meta.target_score > 0 {
            let score_badge = format!("{:>4}/{:<4}", meta.score, meta.target_score);
            if let Some(pos) = status_line.find(&score_badge)
                && 1 + pos + score_badge.len() < FRAME_WIDTH
            {
                self.frame
                    .put_str(1 + pos, 2, &score_badge, Color::Green, true);
            }
        }

        // Rows 4..20: Game viewport (76x16 placed at x=2, y=4)
        debug_assert_eq!(game_canvas.width, CANVAS_WIDTH);
        debug_assert_eq!(game_canvas.height, CANVAS_HEIGHT);
        self.frame.blit(2, 4, game_canvas);

        // Overlays centered inside game viewport
        match meta.overlay {
            Overlay::None => {}
            Overlay::GameOver { score, target } => {
                let prompt = if meta.can_switch {
                    "[R / Enter] Retry Challenge   [N] Switch Module"
                } else {
                    "[R / Enter] Retry Challenge"
                };
                self.draw_modal(
                    Color::Red,
                    "VERIFICATION ATTEMPT FAILED",
                    &[
                        format!("Score: {score} / {target} (Threshold NOT met)"),
                        "Shell access remains LOCKED by security policy.".to_string(),
                        String::new(),
                        prompt.to_string(),
                    ],
                );
            }
            Overlay::StageCleared { stage, score } => {
                self.draw_modal(
                    Color::Yellow,
                    &format!("STAGE {stage} PASSED - MORE ENTROPY REQUIRED"),
                    &[
                        format!("Score achieved: {score}"),
                        "Policy requires an additional verification module.".to_string(),
                        String::new(),
                        "[Enter / Space] Launch Next Challenge".to_string(),
                    ],
                );
            }
            Overlay::Verified { score } => {
                self.draw_modal(
                    Color::Green,
                    "HUMAN OPERATOR VERIFIED",
                    &[
                        format!("Final score: {score} (Policy threshold satisfied)"),
                        "Unlocking interactive shell session...".to_string(),
                        String::new(),
                        "[Press Enter / Space to enter shell]".to_string(),
                    ],
                );
            }
        }

        // Row 21: Objective warning
        let obj_line = format!(" POLICY: {}", meta.objective);
        self.frame.put_str(
            1,
            21,
            &truncate(&obj_line, FRAME_WIDTH - 2),
            Color::Yellow,
            false,
        );

        // Row 22: Game controls (intentionally omits bypass key!)
        let ctrl_line = if meta.can_switch {
            format!(" CONTROLS: {} | R:Retry | N:Next Module", meta.controls)
        } else {
            format!(" CONTROLS: {} | R:Retry", meta.controls)
        };
        self.frame.put_str(
            1,
            22,
            &truncate(&ctrl_line, FRAME_WIDTH - 2),
            Color::DarkGrey,
            false,
        );
    }

    fn draw_modal(&mut self, border_color: Color, title: &str, lines: &[String]) {
        let box_w = 56usize;
        let box_h = 9usize;
        let bx = (FRAME_WIDTH - box_w) / 2;
        let by = 4 + (CANVAS_HEIGHT.saturating_sub(box_h)) / 2;

        self.frame.fill_rect(bx, by, box_w, box_h, Cell::default());
        self.frame.draw_box(bx, by, box_w, box_h, border_color);

        let title_trimmed = truncate(title, box_w - 4);
        let title_x = bx + box_w.saturating_sub(title_trimmed.chars().count()) / 2;
        self.frame
            .put_str(title_x, by + 1, &title_trimmed, border_color, true);

        for cx in (bx + 1)..(bx + box_w - 1) {
            self.frame.set(cx, by + 2, '-', Color::DarkGrey, false);
        }

        for (i, line) in lines.iter().take(4).enumerate() {
            let trimmed = truncate(line, box_w - 4);
            let lx = bx + box_w.saturating_sub(trimmed.chars().count()) / 2;
            let color = if i == 3 { Color::Cyan } else { Color::White };
            self.frame.put_str(lx, by + 3 + i, &trimmed, color, i == 3);
        }
    }
}

fn truncate(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else if max_chars > 3 {
        let mut out: String = s.chars().take(max_chars - 3).collect();
        out.push_str("...");
        out
    } else {
        s.chars().take(max_chars).collect()
    }
}

fn to_term_color(c: Color) -> TermColor {
    match c {
        Color::Default => TermColor::Reset,
        Color::Red => TermColor::Red,
        Color::Green => TermColor::Green,
        Color::Yellow => TermColor::Yellow,
        Color::Blue => TermColor::Blue,
        Color::Magenta => TermColor::Magenta,
        Color::Cyan => TermColor::Cyan,
        Color::White => TermColor::White,
        Color::DarkGrey => TermColor::DarkGrey,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Difficulty;
    use crate::games::{GameKind, create_game};

    #[test]
    fn all_games_fit_80x24_without_truncation() {
        let mut renderer = Renderer::new();
        let mut canvas = Canvas::new(CANVAS_WIDTH, CANVAS_HEIGHT);

        for &kind in GameKind::ALL {
            for diff in [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard] {
                let game = create_game(kind, diff);
                game.render(&mut canvas);

                let objective = game.objective();
                let extra = game.extra_status();
                let meta = FrameMeta {
                    banner: "AUTH GATEWAY",
                    session_id: "FW-1234-5678",
                    codename: game.kind().codename(),
                    score: game.score(),
                    target_score: game.target_score(),
                    stage: 1,
                    total_stages: Some(1),
                    elapsed_secs: 42,
                    extra_status: &extra,
                    objective: &objective,
                    controls: game.controls_hint(),
                    can_switch: true,
                    overlay: Overlay::None,
                };
                renderer.compose_frame(&canvas, &meta);

                for row in [1usize, 2, 21, 22] {
                    let line: String = (0..FRAME_WIDTH)
                        .map(|x| renderer.frame.get(x, row).unwrap().ch)
                        .collect();
                    assert!(
                        !line.contains("..."),
                        "truncated line for {kind:?}/{diff:?} row {row}: {line}"
                    );
                }
            }
        }
    }

    #[test]
    fn differential_renderer_skips_unchanged_frames_and_minimizes_tick_bytes() {
        let mut renderer = Renderer::new();
        let mut canvas = Canvas::new(CANVAS_WIDTH, CANVAS_HEIGHT);
        let game = create_game(GameKind::Sudoku, Difficulty::Normal);
        game.render(&mut canvas);

        let objective = game.objective();
        let extra = game.extra_status();
        let mut meta = FrameMeta {
            banner: "AUTH GATEWAY",
            session_id: "FW-1234-5678",
            codename: game.kind().codename(),
            score: game.score(),
            target_score: game.target_score(),
            stage: 1,
            total_stages: Some(1),
            elapsed_secs: 5,
            extra_status: &extra,
            objective: &objective,
            controls: game.controls_hint(),
            can_switch: true,
            overlay: Overlay::None,
        };

        // 1. Initial frame is a full redraw
        renderer.compose_frame(&canvas, &meta);
        renderer.encode_frame(80, 24).unwrap();
        let full_bytes = renderer.buffer.len();
        assert!(
            full_bytes > 1500,
            "expected full redraw bytes, got {full_bytes}"
        );

        // 2. Identical frame emits zero bytes
        renderer.compose_frame(&canvas, &meta);
        renderer.encode_frame(80, 24).unwrap();
        assert_eq!(renderer.buffer.len(), 0);

        // 3. 1-second clock tick emits only a tiny diff
        meta.elapsed_secs = 6;
        renderer.compose_frame(&canvas, &meta);
        renderer.encode_frame(80, 24).unwrap();
        let tick_bytes = renderer.buffer.len();
        assert!(
            tick_bytes > 0 && tick_bytes < 100,
            "expected tiny tick diff, got {tick_bytes}"
        );

        // 4. Resize triggers full redraw again
        renderer.compose_frame(&canvas, &meta);
        renderer.encode_frame(100, 30).unwrap();
        assert!(renderer.buffer.len() > 1500);

        // 5. Small terminal notice resets diff baseline so resizing back redraws fully
        renderer.compose_frame(&canvas, &meta);
        renderer.encode_frame(30, 10).unwrap();
        assert!(!renderer.has_prev);
        renderer.compose_frame(&canvas, &meta);
        renderer.encode_frame(80, 24).unwrap();
        assert!(renderer.buffer.len() > 1500);
    }

    #[test]
    fn frame_borders_remain_intact_across_overlays_and_extreme_values() {
        let mut renderer = Renderer::new();
        let mut canvas = Canvas::new(CANVAS_WIDTH, CANVAS_HEIGHT);
        let game = create_game(GameKind::Game2048, Difficulty::Hard);
        game.render(&mut canvas);

        let objective = game.objective();
        let overlays = [
            Overlay::None,
            Overlay::GameOver {
                score: 12_000,
                target: 12_000,
            },
            Overlay::StageCleared {
                stage: 99_999,
                score: 12_000,
            },
            Overlay::Verified { score: 12_000 },
        ];

        for overlay in overlays {
            let meta = FrameMeta {
                banner: "EXTREMELY LONG SECURITY GATEWAY BANNER NAME FOR STRESS TESTING",
                session_id: "FW-FFFF-FFFF",
                codename: GameKind::Othello.codename(),
                score: 12_000,
                target_score: 12_000,
                stage: 99,
                total_stages: None,
                elapsed_secs: 5_999,
                extra_status: "YOU:64 CPU:64",
                objective: &objective,
                controls: game.controls_hint(),
                can_switch: true,
                overlay,
            };
            renderer.compose_frame(&canvas, &meta);

            for y in 0..FRAME_HEIGHT {
                let left = renderer.frame.get(0, y).unwrap().ch;
                let right = renderer.frame.get(FRAME_WIDTH - 1, y).unwrap().ch;
                if matches!(y, 0 | 3 | 20 | 23) {
                    assert_eq!(left, '+');
                    assert_eq!(right, '+');
                } else {
                    assert_eq!(left, '|');
                    assert_eq!(right, '|');
                }
            }
        }
    }
}
