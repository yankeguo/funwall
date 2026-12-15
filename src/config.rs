use std::env;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::bypass::BypassSpec;
use crate::cli::{Cli, Difficulty, NonTtyPolicy};
use crate::games::GameKind;
use crate::shell;

pub const SYSTEM_CONFIG_PATH: &str = "/etc/funwall.toml";

/// Raw TOML configuration schema (all fields optional so files can override subsets).
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileConfig {
    pub shell: Option<PathBuf>,
    pub bypass_key: Option<String>,
    /// Single game name ("random", "2048") or comma-separated pool ("2048,minesweeper").
    pub game: Option<String>,
    /// Explicit list of games in the pool (takes precedence over `game` within the same file).
    pub games: Option<Vec<String>>,
    pub difficulty: Option<Difficulty>,
    pub stages: Option<u32>,
    pub endless: Option<bool>,
    pub non_tty: Option<NonTtyPolicy>,
    pub allow_non_tty_commands: Option<Vec<String>>,
    pub banner: Option<String>,
    pub log_file: Option<PathBuf>,
    /// When set in `/etc/funwall.toml`, ignores `~/.config/funwall/config.toml`.
    pub ignore_user_config: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct LoadedConfigSource {
    pub path: PathBuf,
    pub world_readable: bool,
    pub defines_bypass_key: bool,
}

#[derive(Debug, Clone)]
pub struct EffectiveConfig {
    pub shell: Option<PathBuf>,
    pub bypass_key: String,
    pub games: Vec<GameKind>,
    pub difficulty: Difficulty,
    pub stages: u32,
    pub endless: bool,
    pub non_tty: NonTtyPolicy,
    pub allow_non_tty_commands: Vec<String>,
    pub banner: String,
    pub log_file: Option<PathBuf>,
    pub sources: Vec<LoadedConfigSource>,
    pub ignored_user_config: bool,
}

impl EffectiveConfig {
    pub fn is_endless(&self) -> bool {
        self.endless || self.stages == 0
    }

    pub fn load(cli: &Cli) -> Result<Self, String> {
        let mut cfg = Self::defaults();

        if let Some(explicit_path) = cli.config.as_deref() {
            let (file_cfg, source) = read_config_file(explicit_path)?;
            cfg.apply_file(file_cfg)?;
            cfg.sources.push(source);
        } else {
            let mut ignore_user = false;
            let sys_path = Path::new(SYSTEM_CONFIG_PATH);
            if sys_path.exists() {
                let (file_cfg, source) = read_config_file(sys_path)?;
                ignore_user = file_cfg.ignore_user_config.unwrap_or(false);
                cfg.apply_file(file_cfg)?;
                cfg.sources.push(source);
            }

            if let Some(user_path) = default_user_config_path()
                && user_path.exists()
            {
                if ignore_user {
                    cfg.ignored_user_config = true;
                } else {
                    let (file_cfg, source) = read_config_file(&user_path)?;
                    cfg.apply_file(file_cfg)?;
                    cfg.sources.push(source);
                }
            }
        }

        cfg.apply_cli(cli)?;
        Ok(cfg)
    }

    fn defaults() -> Self {
        Self {
            shell: None,
            bypass_key: "q".to_string(),
            games: GameKind::ALL.to_vec(),
            difficulty: Difficulty::Normal,
            stages: 1,
            endless: false,
            non_tty: NonTtyPolicy::Deny,
            allow_non_tty_commands: Vec::new(),
            banner: "AUTH GATEWAY".to_string(),
            log_file: None,
            sources: Vec::new(),
            ignored_user_config: false,
        }
    }

    fn apply_file(&mut self, file: FileConfig) -> Result<(), String> {
        if let Some(shell) = file.shell {
            self.shell = Some(shell);
        }
        if let Some(bypass_key) = file.bypass_key {
            self.bypass_key = bypass_key;
        }
        if let Some(games_list) = file.games {
            self.games = parse_game_list(&games_list)?;
        } else if let Some(game_spec) = file.game {
            self.games = parse_game_spec(&game_spec)?;
        }
        if let Some(difficulty) = file.difficulty {
            self.difficulty = difficulty;
        }
        if let Some(stages) = file.stages {
            self.stages = stages;
        }
        if let Some(endless) = file.endless {
            self.endless = endless;
        }
        if let Some(non_tty) = file.non_tty {
            self.non_tty = non_tty;
        }
        if let Some(allow) = file.allow_non_tty_commands {
            self.allow_non_tty_commands = allow
                .into_iter()
                .filter(|s| !s.trim().is_empty())
                .collect();
        }
        if let Some(banner) = file.banner
            && !banner.trim().is_empty()
        {
            self.banner = banner;
        }
        if let Some(log_file) = file.log_file {
            self.log_file = Some(log_file);
        }
        Ok(())
    }

    fn apply_cli(&mut self, cli: &Cli) -> Result<(), String> {
        if let Some(ref shell) = cli.shell {
            self.shell = Some(shell.clone());
        }
        if let Some(ref bypass_key) = cli.bypass_key {
            self.bypass_key = bypass_key.clone();
        }
        if let Some(ref game_spec) = cli.game {
            self.games = parse_game_spec(game_spec)?;
        }
        if let Some(difficulty) = cli.difficulty {
            self.difficulty = difficulty;
        }
        if let Some(stages) = cli.stages {
            self.stages = stages;
        }
        if let Some(endless) = cli.endless {
            self.endless = endless;
        }
        if let Some(non_tty) = cli.non_tty {
            self.non_tty = non_tty;
        }
        if let Some(ref allow) = cli.allow_non_tty_commands {
            self.allow_non_tty_commands = allow
                .iter()
                .filter(|s| !s.trim().is_empty())
                .cloned()
                .collect();
        }
        if let Some(ref banner) = cli.banner
            && !banner.trim().is_empty()
        {
            self.banner = banner.clone();
        }
        if let Some(ref log_file) = cli.log_file {
            self.log_file = Some(log_file.clone());
        }
        Ok(())
    }
}

pub fn default_user_config_path() -> Option<PathBuf> {
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        return Some(PathBuf::from(xdg).join("funwall").join("config.toml"));
    }
    let home = env::var("HOME").ok()?;
    if home.trim().is_empty() {
        return None;
    }
    Some(
        PathBuf::from(home)
            .join(".config")
            .join("funwall")
            .join("config.toml"),
    )
}

fn read_config_file(path: &Path) -> Result<(FileConfig, LoadedConfigSource), String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("failed to read config '{}': {e}", path.display()))?;
    let parsed: FileConfig = toml::from_str(&raw)
        .map_err(|e| format!("invalid TOML in config '{}': {e}", path.display()))?;
    let source = LoadedConfigSource {
        path: path.to_path_buf(),
        world_readable: is_world_readable(path),
        defines_bypass_key: parsed.bypass_key.is_some(),
    };
    Ok((parsed, source))
}

#[cfg(unix)]
fn is_world_readable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path)
        .map(|m| (m.permissions().mode() & 0o004) != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_world_readable(_path: &Path) -> bool {
    false
}

pub fn parse_game_spec(spec: &str) -> Result<Vec<GameKind>, String> {
    let items: Vec<String> = spec
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if items.is_empty() {
        return Err("game selection cannot be empty".to_string());
    }
    parse_game_list(&items)
}

pub fn parse_game_list(items: &[String]) -> Result<Vec<GameKind>, String> {
    if items.is_empty() {
        return Err("games list cannot be empty".to_string());
    }
    let mut out = Vec::new();
    for item in items {
        let lower = item.trim().to_ascii_lowercase();
        if lower == "random" || lower == "all" {
            return Ok(GameKind::ALL.to_vec());
        }
        let kind = GameKind::from_slug(&lower).ok_or_else(|| {
            let valid: Vec<&str> = GameKind::ALL.iter().map(GameKind::slug).collect();
            format!(
                "unknown game '{item}' (expected 'random' or one of: {})",
                valid.join(", ")
            )
        })?;
        if !out.contains(&kind) {
            out.push(kind);
        }
    }
    if out.is_empty() {
        return Err("games list cannot be empty".to_string());
    }
    Ok(out)
}

/// Safely check if a non-TTY command matches any admin-configured whitelist prefix.
/// Rejects shell chaining / command substitution metacharacters to prevent smuggling
/// (e.g. `scp -f /etc/passwd; id` or `scp $(whoami)`).
pub fn is_non_tty_command_allowed(command: &str, allowed_prefixes: &[String]) -> bool {
    if allowed_prefixes.is_empty() {
        return false;
    }
    let cmd = command.trim_start();
    if cmd.is_empty() {
        return false;
    }
    if contains_shell_metacharacters(cmd) {
        return false;
    }

    for raw_prefix in allowed_prefixes {
        if raw_prefix.trim().is_empty() {
            continue;
        }
        if raw_prefix.ends_with(' ') {
            if cmd.starts_with(raw_prefix.as_str()) {
                return true;
            }
        } else if cmd == raw_prefix.as_str()
            || cmd
                .strip_prefix(raw_prefix.as_str())
                .is_some_and(|rest| rest.starts_with(char::is_whitespace))
        {
            return true;
        }
    }
    false
}

fn contains_shell_metacharacters(cmd: &str) -> bool {
    cmd.contains("$(")
        || cmd.chars().any(|c| {
            matches!(
                c,
                ';' | '|' | '&' | '`' | '\n' | '\r' | '>' | '<' | '\0'
            )
        })
}

pub fn sample_config_toml() -> &'static str {
    r#"# funwall configuration file
#
# Discovery order (highest priority wins):
#   1. CLI flags (-k, -g, -d, -e, --non-tty, ...)
#   2. FUNWALL_* environment variables
#   3. Explicit --config <PATH> (-C)
#   4. ~/.config/funwall/config.toml (chmod 600 recommended)
#   5. /etc/funwall.toml
#
# Tip: Keeping bypass_key in a chmod 600 config file prevents it from showing up
# in `ps aux` or `/etc/ssh/sshd_config`.

# Human bypass key, chord, or secret word/sequence:
#   Single key : "q", "esc", "f12"
#   Chord      : "ctrl+q", "alt+x"
#   Sequence   : "qqq", "iddqd"
bypass_key = "q"

# Endless tarpit mode: reaching the target score loads another verification game
# instead of unlocking the shell. Only the bypass key unlocks access.
endless = true

# Number of stages required when endless = false (0 is equivalent to endless = true).
stages = 1

# Challenge difficulty: "easy", "normal", or "hard"
difficulty = "normal"

# Pool of ASCII mini-games to pick from randomly.
# Valid slugs: "snake", "2048", "tetris", "minesweeper", "invaders", "breakout"
# Tip: For high-latency SSH or turn-based LLM traps, try ["2048", "minesweeper"].
games = ["snake", "2048", "tetris", "minesweeper", "invaders", "breakout"]

# Non-TTY policy when stdin/stdout is not a terminal:
#   "deny" (default) - block headless commands & prompt caller to reconnect with `ssh -tt`
#   "pass"           - pass non-interactive commands straight to the shell
non_tty = "deny"

# Optional command prefixes allowed through even when non_tty = "deny".
# Shell chaining/substitution characters (;, |, &, `, $(), <, >) are always rejected.
# Example for SFTP/SCP:
#   allow_non_tty_commands = ["/usr/lib/openssh/sftp-server", "/usr/libexec/sftp-server", "scp "]
allow_non_tty_commands = []

# Generic gateway label shown in the top banner (avoid words like "honeypot" or "game").
banner = "AUTH GATEWAY"

# Optional real shell override (auto-detected if omitted, avoiding self-exec loops).
# shell = "/bin/bash"

# Optional structured audit log file (ensure the SSH user has append permissions).
# log_file = "/var/log/funwall.log"

# System config (/etc/funwall.toml) only: set true to prevent ~/.config/funwall/config.toml
# from overriding system-wide policy.
# ignore_user_config = false
"#
}

pub fn print_check_config(cli: &Cli) -> Result<(), String> {
    let cfg = EffectiveConfig::load(cli)?;
    let bypass_spec = BypassSpec::parse(&cfg.bypass_key)
        .map_err(|e| format!("invalid bypass_key: {e}"))?;

    println!("funwall configuration check");
    println!("===========================");

    if cfg.sources.is_empty() {
        println!("config files    : (none loaded; using defaults / env / CLI)");
    } else {
        for (i, src) in cfg.sources.iter().enumerate() {
            let label = if i == 0 { "config files    :" } else { "                 " };
            println!("{label} {}", src.path.display());
        }
    }
    if cfg.ignored_user_config {
        println!("note            : user config ignored due to ignore_user_config = true in {SYSTEM_CONFIG_PATH}");
    }

    let bypass_summary = if cfg.bypass_key == "q" {
        "q (default)".to_string()
    } else {
        format!("*** (custom, {})", bypass_spec.describe_redacted())
    };
    let game_slugs: Vec<&str> = cfg.games.iter().map(GameKind::slug).collect();

    println!("bypass_key      : {bypass_summary}");
    println!("games           : {}", game_slugs.join(", "));
    println!("difficulty      : {}", cfg.difficulty.as_str());
    println!(
        "stages          : {}",
        if cfg.is_endless() {
            "endless (tarpit)".to_string()
        } else {
            cfg.stages.to_string()
        }
    );
    println!("non_tty         : {}", cfg.non_tty.as_str());
    println!(
        "non_tty allow   : {}",
        if cfg.allow_non_tty_commands.is_empty() {
            "(none)".to_string()
        } else {
            cfg.allow_non_tty_commands.join(", ")
        }
    );
    println!("banner          : {}", cfg.banner);

    let mut had_error = false;

    match shell::resolve_shell(cfg.shell.as_deref()) {
        Ok(resolved) => println!("resolved shell  : {} [OK]", resolved.display()),
        Err(err) => {
            println!("resolved shell  : ERROR ({err})");
            had_error = true;
        }
    }

    if let Some(ref log_path) = cfg.log_file {
        match check_log_writable(log_path) {
            Ok(()) => println!("log_file        : {} [OK]", log_path.display()),
            Err(err) => {
                println!("log_file        : {} [WARNING: {err}]", log_path.display());
            }
        }
    } else {
        println!("log_file        : (disabled)");
    }

    for src in &cfg.sources {
        if src.defines_bypass_key && src.world_readable && cfg.bypass_key != "q" {
            println!(
                "warning         : '{}' defines a custom bypass_key and is world-readable; consider `chmod 600` or `chmod 640`",
                src.path.display()
            );
        }
    }

    if had_error {
        Err("configuration check found fatal errors".to_string())
    } else {
        println!("\nStatus: OK");
        Ok(())
    }
}

fn check_log_writable(path: &Path) -> Result<(), String> {
    if path.exists() {
        OpenOptions::new()
            .append(true)
            .open(path)
            .map(|_| ())
            .map_err(|e| format!("cannot open for append: {e}"))
    } else if let Some(parent) = path.parent() {
        let dir = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        if !dir.is_dir() {
            return Err(format!("parent directory '{}' does not exist", dir.display()));
        }
        Ok(())
    } else {
        Ok(())
    }
}

pub fn print_ssh_snippets() {
    let exe = env::current_exe()
        .ok()
        .and_then(|p| fs::canonicalize(p).ok())
        .unwrap_or_else(|| PathBuf::from("/usr/local/bin/funwall"));
    let exe_str = exe.display();

    println!(
        "\
# ==============================================================================
# funwall OpenSSH Deployment Snippets
# Binary: {exe_str}
# ==============================================================================
#
# Recommended workflow (avoids CLI quoting issues and hides bypass_key from ps):
#   1. Generate config:
#        {exe_str} --init-config | sudo tee /etc/funwall.toml
#        # or per-user:
#        mkdir -p ~/.config/funwall && {exe_str} --init-config > ~/.config/funwall/config.toml
#        chmod 600 ~/.config/funwall/config.toml
#   2. Validate before touching sshd_config:
#        {exe_str} --check-config
#   3. Keep an active root/SSH session open while testing changes!
#
# ------------------------------------------------------------------------------
# Option A: sshd_config ForceCommand (public Internet trapped, trusted LAN/VPN direct)
# ------------------------------------------------------------------------------
# Add to /etc/ssh/sshd_config, then run: sudo sshd -t && sudo systemctl reload sshd
#
Match User ops Address *,!10.0.0.0/8,!100.64.0.0/10,!192.168.0.0/16
    ForceCommand {exe_str}

# ------------------------------------------------------------------------------
# Option B: Per-key authorized_keys wrapper (no root required)
# ------------------------------------------------------------------------------
# Prefix a specific public key in ~/.ssh/authorized_keys (keep an unwrapped admin key if desired):
#
command=\"{exe_str}\" ssh-ed25519 AAAA...

# ------------------------------------------------------------------------------
# Option C: Login shell in /etc/passwd (reads /etc/funwall.toml or ~/.config/funwall/config.toml)
# ------------------------------------------------------------------------------
#   echo {exe_str} | sudo tee -a /etc/shells
#   sudo chsh -s {exe_str} ops
"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_toml(content: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = env::temp_dir().join(format!("funwall-test-{nanos}.toml"));
        fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn loads_toml_and_allows_cli_override() {
        let path = temp_toml(
            r#"
            bypass_key = "iddqd"
            endless = true
            difficulty = "hard"
            games = ["2048", "minesweeper"]
            non_tty = "pass"
            banner = "CORP GATE"
            allow_non_tty_commands = ["/usr/lib/openssh/sftp-server", "scp "]
            "#,
        );

        let cli = Cli::parse_from([
            "funwall",
            "-C",
            path.to_str().unwrap(),
            "-d",
            "easy",
            "--endless=false",
        ]);
        let cfg = EffectiveConfig::load(&cli).unwrap();
        let _ = fs::remove_file(&path);

        assert_eq!(cfg.bypass_key, "iddqd");
        assert!(!cfg.endless);
        assert_eq!(cfg.difficulty, Difficulty::Easy);
        assert_eq!(cfg.games, vec![GameKind::Game2048, GameKind::Minesweeper]);
        assert_eq!(cfg.non_tty, NonTtyPolicy::Pass);
        assert_eq!(cfg.banner, "CORP GATE");
        assert_eq!(cfg.allow_non_tty_commands.len(), 2);
    }

    #[test]
    fn rejects_unknown_toml_fields() {
        let path = temp_toml("unknown_typo = true\n");
        let cli = Cli::parse_from(["funwall", "-C", path.to_str().unwrap()]);
        let err = EffectiveConfig::load(&cli).unwrap_err();
        let _ = fs::remove_file(&path);
        assert!(err.contains("unknown field"));
    }

    #[test]
    fn non_tty_whitelist_blocks_shell_injection() {
        let allow = vec![
            "/usr/lib/openssh/sftp-server".to_string(),
            "scp ".to_string(),
        ];
        assert!(is_non_tty_command_allowed(
            "/usr/lib/openssh/sftp-server",
            &allow
        ));
        assert!(is_non_tty_command_allowed("scp -t /tmp/file.txt", &allow));

        // Must block chaining, pipes, command substitution, and prefix spoofing
        assert!(!is_non_tty_command_allowed("scp -f /etc/passwd; id", &allow));
        assert!(!is_non_tty_command_allowed("scp $(whoami) /tmp", &allow));
        assert!(!is_non_tty_command_allowed("scp a | cat", &allow));
        assert!(!is_non_tty_command_allowed(
            "/usr/lib/openssh/sftp-server-evil",
            &allow
        ));
        assert!(!is_non_tty_command_allowed("id", &allow));
    }

    #[test]
    fn sample_config_parses_cleanly() {
        let parsed: FileConfig = toml::from_str(sample_config_toml()).unwrap();
        assert_eq!(parsed.bypass_key.as_deref(), Some("q"));
        assert_eq!(parsed.endless, Some(true));
        assert_eq!(parsed.non_tty, Some(NonTtyPolicy::Deny));
    }
}
