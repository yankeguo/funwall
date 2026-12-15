use std::path::PathBuf;

use clap::{Parser, ValueEnum};
use serde::Deserialize;

/// An SSH shell wrapper that stalls AI intrusion agents with mandatory-looking
/// ASCII mini-games while allowing instant human bypass.
#[derive(Debug, Parser)]
#[command(name = "funwall", version, about)]
pub struct Cli {
    /// Command to execute after verification (login-shell compatibility; falls back to `SSH_ORIGINAL_COMMAND`).
    #[arg(short = 'c', value_name = "COMMAND", allow_hyphen_values = true)]
    pub command: Option<String>,

    /// Login shell flag accepted for compatibility when configured in /etc/passwd.
    #[arg(short = 'l', long = "login", hide = true)]
    pub login: bool,

    /// Path to a TOML configuration file (overrides automatic /etc/funwall.toml and ~/.config/funwall/config.toml discovery).
    #[arg(short = 'C', long, env = "FUNWALL_CONFIG", value_name = "PATH")]
    pub config: Option<PathBuf>,

    /// Real shell executable to launch after passing or bypassing the challenge.
    #[arg(short = 's', long, env = "FUNWALL_SHELL", value_name = "PATH")]
    pub shell: Option<PathBuf>,

    /// Human bypass key, chord (e.g. 'ctrl+q', 'alt+x', 'esc', 'f12'), or secret sequence (e.g. 'qqq'). [default: q]
    #[arg(short = 'k', long, env = "FUNWALL_BYPASS_KEY", value_name = "SPEC")]
    pub bypass_key: Option<String>,

    /// Mini-game or comma-separated game pool (e.g. 'random', 'sudoku', '2048,sokoban,mastermind'). [default: random]
    #[arg(short = 'g', long, env = "FUNWALL_GAME", value_name = "GAMES")]
    pub game: Option<String>,

    /// Challenge difficulty (controls target score and game parameters). [default: normal]
    #[arg(short = 'd', long, env = "FUNWALL_DIFFICULTY", value_enum)]
    pub difficulty: Option<Difficulty>,

    /// Number of game stages required to legitimately pass verification (0 = endless). [default: 1]
    #[arg(long, env = "FUNWALL_STAGES")]
    pub stages: Option<u32>,

    /// Endless tarpit mode: beating the target score always loads another random verification module.
    #[arg(
        short = 'e',
        long,
        env = "FUNWALL_ENDLESS",
        num_args = 0..=1,
        default_missing_value = "true"
    )]
    pub endless: Option<bool>,

    /// Behavior when stdin/stdout is not a TTY (deny = demand ssh -tt; pass = allow non-TTY commands). [default: deny]
    #[arg(long, env = "FUNWALL_NON_TTY", value_enum)]
    pub non_tty: Option<NonTtyPolicy>,

    /// Command prefixes allowed to bypass non-TTY denial (repeatable or comma-separated, e.g. '/usr/lib/openssh/sftp-server').
    #[arg(
        long = "allow-non-tty-cmd",
        env = "FUNWALL_ALLOW_NON_TTY_COMMANDS",
        value_delimiter = ',',
        value_name = "PREFIX"
    )]
    pub allow_non_tty_commands: Option<Vec<String>>,

    /// Gateway title displayed in the verification header (kept generic to avoid tipping off intruders). [default: AUTH GATEWAY]
    #[arg(long, env = "FUNWALL_BANNER")]
    pub banner: Option<String>,

    /// Optional path to append structured session audit logs.
    #[arg(long, env = "FUNWALL_LOG_FILE", value_name = "PATH")]
    pub log_file: Option<PathBuf>,

    /// Run in demo mode: exit cleanly after bypass/verification instead of exec'ing a shell.
    #[arg(long, default_value_t = false)]
    pub demo: bool,

    /// List all built-in ASCII mini-games and exit.
    #[arg(long, default_value_t = false)]
    pub list_games: bool,

    /// Print a commented example TOML configuration file to stdout and exit.
    #[arg(long, default_value_t = false)]
    pub init_config: bool,

    /// Validate effective configuration, target shell, and log path, then exit.
    #[arg(long, default_value_t = false)]
    pub check_config: bool,

    /// Print ready-to-use OpenSSH configuration snippets for this binary and exit.
    #[arg(long, default_value_t = false)]
    pub ssh_config: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
}

impl Difficulty {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Easy => "easy",
            Self::Normal => "normal",
            Self::Hard => "hard",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NonTtyPolicy {
    /// Pass non-interactive commands straight through to the shell (preserves scp/sftp/rsync).
    Pass,
    /// Reject non-interactive sessions and instruct the client to reconnect with a TTY (ssh -tt).
    Deny,
}

impl NonTtyPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Deny => "deny",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_short_flags_and_endless_flag() {
        let cli = Cli::parse_from([
            "funwall",
            "-k",
            "ctrl+q",
            "-g",
            "2048,minesweeper",
            "-d",
            "hard",
            "-e",
            "-s",
            "/bin/zsh",
            "-C",
            "/tmp/fw.toml",
        ]);
        assert_eq!(cli.bypass_key.as_deref(), Some("ctrl+q"));
        assert_eq!(cli.game.as_deref(), Some("2048,minesweeper"));
        assert_eq!(cli.difficulty, Some(Difficulty::Hard));
        assert_eq!(cli.endless, Some(true));
        assert_eq!(cli.shell, Some(PathBuf::from("/bin/zsh")));
        assert_eq!(cli.config, Some(PathBuf::from("/tmp/fw.toml")));
    }

    #[test]
    fn endless_can_be_explicitly_disabled_on_cli() {
        let cli = Cli::parse_from(["funwall", "--endless=false"]);
        assert_eq!(cli.endless, Some(false));
    }

    #[test]
    fn command_flag_accepts_leading_hyphen_values() {
        let cli = Cli::parse_from(["funwall", "-c", "-echo hello"]);
        assert_eq!(cli.command.as_deref(), Some("-echo hello"));
    }
}
