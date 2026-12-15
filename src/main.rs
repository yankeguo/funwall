mod audit;
mod bypass;
mod cli;
mod config;
mod games;
mod shell;
mod ui;

use std::io::{self, IsTerminal};
use std::process;
use std::time::{Duration, Instant};

use clap::Parser;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::audit::{AuditRecord, SessionOutcome};
use crate::bypass::{BypassDetector, BypassSpec};
use crate::cli::{Cli, NonTtyPolicy};
use crate::config::EffectiveConfig;
use crate::games::{CANVAS_HEIGHT, CANVAS_WIDTH, Canvas, GameInput, GameKind, GameStatus};
use crate::ui::{FrameMeta, Overlay, Renderer, TerminalGuard};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChallengeResult {
    Bypassed,
    Verified,
    Aborted,
}

struct SessionStats {
    final_game: GameKind,
    stages_cleared: u32,
    best_score: u32,
    inputs: u64,
}

fn main() {
    let cli = Cli::parse();

    if cli.list_games {
        print_games();
        return;
    }

    if cli.init_config {
        print!("{}", config::sample_config_toml());
        return;
    }

    if cli.ssh_config {
        config::print_ssh_snippets();
        return;
    }

    if cli.check_config {
        if let Err(err) = config::print_check_config(&cli) {
            eprintln!("funwall: {err}");
            process::exit(2);
        }
        return;
    }

    let cfg = match EffectiveConfig::load(&cli) {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("funwall: {err}");
            process::exit(2);
        }
    };

    let bypass_spec = match BypassSpec::parse(&cfg.bypass_key) {
        Ok(spec) => spec,
        Err(err) => {
            eprintln!("funwall: invalid bypass_key: {err}");
            process::exit(2);
        }
    };

    let session_id = audit::generate_session_id();
    let started_at = Instant::now();
    let effective_cmd = shell::effective_command(cli.command.as_deref());
    let is_tty = io::stdin().is_terminal() && io::stdout().is_terminal();

    if !is_tty {
        if cli.demo {
            eprintln!("funwall: --demo requires an interactive TTY.");
            process::exit(1);
        }
        match cfg.non_tty {
            NonTtyPolicy::Pass => {
                audit::write_audit_log(
                    cfg.log_file.as_deref(),
                    &AuditRecord {
                        session_id: &session_id,
                        outcome: SessionOutcome::NonTtyPass,
                        game: "none",
                        stages_cleared: 0,
                        best_score: 0,
                        inputs: 0,
                        duration: started_at.elapsed(),
                    },
                );
                handoff_to_shell(&cfg, effective_cmd.as_deref());
            }
            NonTtyPolicy::Deny => {
                if let Some(cmd) = effective_cmd.as_deref()
                    && config::is_non_tty_command_allowed(cmd, &cfg.allow_non_tty_commands)
                {
                    audit::write_audit_log(
                        cfg.log_file.as_deref(),
                        &AuditRecord {
                            session_id: &session_id,
                            outcome: SessionOutcome::NonTtyAllowed,
                            game: "none",
                            stages_cleared: 0,
                            best_score: 0,
                            inputs: 0,
                            duration: started_at.elapsed(),
                        },
                    );
                    handoff_to_shell(&cfg, Some(cmd));
                }

                audit::write_audit_log(
                    cfg.log_file.as_deref(),
                    &AuditRecord {
                        session_id: &session_id,
                        outcome: SessionOutcome::NonTtyDeny,
                        game: "none",
                        stages_cleared: 0,
                        best_score: 0,
                        inputs: 0,
                        duration: started_at.elapsed(),
                    },
                );
                eprintln!(
                    "\
========================================================================
[{}] ACCESS DENIED - INTERACTIVE TTY REQUIRED (ERR_NO_PTY)
Session ID: {} | Policy: Behavioral Proof-of-Play v2.4
========================================================================
Non-interactive execution is blocked by host security policy until human
operator attestation is completed over an interactive terminal (PTY).

Piped or headless sessions cannot render the mandatory cognitive-motor
verification challenge required to unlock shell access.

To authenticate, reconnect with a pseudo-terminal allocated (e.g.
`ssh -tt <host>`) and achieve the required challenge score.
========================================================================",
                    cfg.banner, session_id
                );
                process::exit(1);
            }
        }
    }

    let (result, stats) = match run_challenge(&cfg, bypass_spec, &session_id, started_at) {
        Ok(res) => res,
        Err(err) => {
            eprintln!("funwall: terminal error: {err}");
            process::exit(1);
        }
    };

    let outcome = match result {
        ChallengeResult::Bypassed => SessionOutcome::Bypassed,
        ChallengeResult::Verified => SessionOutcome::Verified,
        ChallengeResult::Aborted => SessionOutcome::Aborted,
    };

    audit::write_audit_log(
        cfg.log_file.as_deref(),
        &AuditRecord {
            session_id: &session_id,
            outcome,
            game: stats.final_game.slug(),
            stages_cleared: stats.stages_cleared,
            best_score: stats.best_score,
            inputs: stats.inputs,
            duration: started_at.elapsed(),
        },
    );

    match result {
        ChallengeResult::Aborted => {
            eprintln!(
                "[{}] Verification aborted before completion. Access denied.",
                cfg.banner
            );
            process::exit(130);
        }
        ChallengeResult::Bypassed | ChallengeResult::Verified => {
            if cli.demo {
                println!(
                    "funwall demo: {} after {:.2}s (game={}, stages={}, best_score={}, inputs={})",
                    outcome.as_str(),
                    started_at.elapsed().as_secs_f64(),
                    stats.final_game.slug(),
                    stats.stages_cleared,
                    stats.best_score,
                    stats.inputs,
                );
                return;
            }
            handoff_to_shell(&cfg, effective_cmd.as_deref());
        }
    }
}

fn handoff_to_shell(cfg: &EffectiveConfig, command: Option<&str>) -> ! {
    let real_shell = match shell::resolve_shell(cfg.shell.as_deref()) {
        Ok(path) => path,
        Err(err) => {
            eprintln!("funwall: failed to locate real shell: {err}");
            process::exit(126);
        }
    };

    let err = shell::exec_shell(&real_shell, command);
    eprintln!(
        "funwall: failed to execute shell '{}': {err}",
        real_shell.display()
    );
    process::exit(126);
}

fn run_challenge(
    cfg: &EffectiveConfig,
    bypass_spec: BypassSpec,
    session_id: &str,
    started_at: Instant,
) -> io::Result<(ChallengeResult, SessionStats)> {
    let mut term = TerminalGuard::enter()?;
    let mut bypass = BypassDetector::new(bypass_spec);
    let mut renderer = Renderer::new();
    let mut canvas = Canvas::new(CANVAS_WIDTH, CANVAS_HEIGHT);

    let endless = cfg.is_endless();
    let total_stages = if endless { None } else { Some(cfg.stages) };
    let can_switch = cfg.games.len() > 1;

    let mut current_kind = games::pick_from_pool(&cfg.games, None);
    let mut game = games::create_game(current_kind, cfg.difficulty);
    let mut stage = 1u32;
    let mut stages_cleared = 0u32;
    let mut best_score = 0u32;
    let mut inputs = 0u64;

    let mut stage_clear_pending = false;
    let mut verified_pending = false;
    let mut last_tick = Instant::now();

    let result = loop {
        let overlay = if verified_pending {
            Overlay::Verified {
                score: game.score(),
            }
        } else if stage_clear_pending {
            Overlay::StageCleared {
                stage,
                score: game.score(),
            }
        } else if game.status() == GameStatus::GameOver {
            Overlay::GameOver {
                score: game.score(),
                target: game.target_score(),
            }
        } else {
            Overlay::None
        };

        game.render(&mut canvas);
        let objective = game.objective();
        let extra = game.extra_status();
        let meta = FrameMeta {
            banner: &cfg.banner,
            session_id,
            codename: game.kind().codename(),
            score: game.score(),
            target_score: game.target_score(),
            stage,
            total_stages,
            elapsed_secs: started_at.elapsed().as_secs(),
            extra_status: &extra,
            objective: &objective,
            controls: game.controls_hint(),
            can_switch,
            overlay,
        };
        renderer.draw(&canvas, &meta)?;

        let tick_dur = Duration::from_millis(game.tick_interval_ms());
        let elapsed_since_tick = last_tick.elapsed();
        let wait = tick_dur
            .saturating_sub(elapsed_since_tick)
            .min(Duration::from_millis(50));

        if event::poll(wait)? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    inputs += 1;

                    // 1. Check silent human bypass trigger first
                    if bypass.feed(key) {
                        break ChallengeResult::Bypassed;
                    }

                    // 2. Abort on Ctrl+C / Ctrl+D / Ctrl+\ (never drops to shell)
                    if is_abort_key(key) {
                        break ChallengeResult::Aborted;
                    }

                    // 3. Handle overlay / gameplay inputs
                    if verified_pending {
                        if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
                            break ChallengeResult::Verified;
                        }
                    } else if stage_clear_pending {
                        if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
                            stage += 1;
                            current_kind = games::pick_from_pool(&cfg.games, Some(current_kind));
                            game = games::create_game(current_kind, cfg.difficulty);
                            stage_clear_pending = false;
                            last_tick = Instant::now();
                        }
                    } else if game.status() == GameStatus::GameOver {
                        match key.code {
                            KeyCode::Char('r' | 'R') | KeyCode::Enter | KeyCode::Char(' ') => {
                                game.reset();
                                last_tick = Instant::now();
                            }
                            KeyCode::Char('n' | 'N') if can_switch => {
                                current_kind =
                                    games::pick_from_pool(&cfg.games, Some(current_kind));
                                game = games::create_game(current_kind, cfg.difficulty);
                                last_tick = Instant::now();
                            }
                            _ => {}
                        }
                    } else if can_switch && matches!(key.code, KeyCode::Char('n' | 'N')) {
                        current_kind = games::pick_from_pool(&cfg.games, Some(current_kind));
                        game = games::create_game(current_kind, cfg.difficulty);
                        last_tick = Instant::now();
                    } else if let Some(input) = map_game_input(key) {
                        game.handle_input(input);
                    }
                }
                Event::Resize(_, _) => {}
                _ => {}
            }
        }

        if last_tick.elapsed() >= tick_dur {
            if !stage_clear_pending && !verified_pending && game.status() == GameStatus::Playing {
                game.tick();
            }
            last_tick = Instant::now();
        }

        best_score = best_score.max(game.score());

        if game.status() == GameStatus::Won && !stage_clear_pending && !verified_pending {
            stages_cleared += 1;
            if endless || stage < cfg.stages {
                stage_clear_pending = true;
            } else {
                verified_pending = true;
            }
        }
    };

    // Explicitly restore terminal before returning so exec() never inherits raw mode.
    term.restore();

    Ok((
        result,
        SessionStats {
            final_game: game.kind(),
            stages_cleared,
            best_score,
            inputs,
        },
    ))
}

fn is_abort_key(key: KeyEvent) -> bool {
    key.modifiers.contains(KeyModifiers::CONTROL)
        && matches!(key.code, KeyCode::Char('c' | 'C' | 'd' | 'D' | '\\'))
}

fn map_game_input(key: KeyEvent) -> Option<GameInput> {
    if key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) {
        return None;
    }
    match key.code {
        KeyCode::Up | KeyCode::Char('w' | 'W' | 'k' | 'K') => Some(GameInput::Up),
        KeyCode::Down | KeyCode::Char('s' | 'S' | 'j' | 'J') => Some(GameInput::Down),
        KeyCode::Left | KeyCode::Char('a' | 'A' | 'h' | 'H') => Some(GameInput::Left),
        KeyCode::Right | KeyCode::Char('d' | 'D' | 'l' | 'L') => Some(GameInput::Right),
        KeyCode::Char(' ') | KeyCode::Enter => Some(GameInput::Action),
        KeyCode::Char('f' | 'F' | 'z' | 'Z') => Some(GameInput::Secondary),
        KeyCode::Char('r' | 'R') => Some(GameInput::Restart),
        _ => None,
    }
}

fn print_games() {
    println!("Available funwall ASCII mini-games:");
    println!();
    for kind in GameKind::ALL {
        println!(
            "  {:<13} [{:<15}]  {}",
            kind.slug(),
            kind.codename(),
            kind.description()
        );
    }
}
