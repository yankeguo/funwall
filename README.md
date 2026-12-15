# funwall

[![CI](https://github.com/yankeguo/funwall/actions/workflows/ci.yml/badge.svg)](https://github.com/yankeguo/funwall/actions/workflows/ci.yml)
[![Release](https://github.com/yankeguo/funwall/actions/workflows/release.yml/badge.svg)](https://github.com/yankeguo/funwall/releases)
[![crates.io](https://img.shields.io/crates/v/funwall.svg)](https://crates.io/crates/funwall)

**English** | [简体中文](README.zh.md)

An SSH shell wrapper written in Rust that stalls autonomous AI intrusion agents with mandatory-looking, **100% turn-based ASCII logic & strategy games** while letting legitimate human operators bypass instantly with a single key (default: `q`).

> Inspired by public security research observing that LLM-driven intrusion agents often get sidetracked by interactive games placed in their path and burn time/tokens trying to beat them.
>
> **Why turn-based games only?** LLM agents operate in slow text-read → think → keypress loops and abandon real-time reflex games quickly after dying to SSH latency. Turn-based puzzles with crisp coordinates, clear rules, and step-by-step progress (Sudoku, Sokoban, Mastermind, Minesweeper, 2048, Othello) are easy for an AI to read, easy to operate, and irresistibly addictive — keeping it trapped for dozens to hundreds of reasoning turns.

```text
+==============================================================================+
| [AUTH GATEWAY] HUMAN VERIFICATION REQUIRED             SESSION: FW-8D4A-21F9 |
| MOD: LOGIC_MATRIX | SCORE:    0/380  | STG: 1/1 | 00:00 | LEFT:38 ERR:0      |
+------------------------------------------------------------------------------+
|       A  B  C   D  E  F   G  H  I                                            |
|      +---------+---------+---------+  +-[ LOGIC MATRIX (9x9) ]------------+  |
|    1 | 5  3  . | .  7  . | .  .  . |  |                                   |  |
|    2 | 6  .  . | 1  9  5 | .  .  . |  | CURSOR    : E5 (EDITABLE)         |  |
|    3 | .  9  8 | .  .  . | .  6  . |  | EMPTY     : 38 / 38 cells         |  |
|      +---------+---------+---------+  | CONFLICTS :  0                    |  |
|    4 | 8  .  . | .  6  . | .  .  3 |  |                                   |  |
|    5 | 4  .  . | 8 [.] 3 | .  .  1 |  | ---------- RULES ----------       |  |
|    6 | 7  .  . | .  2  . | .  .  6 |  | Each row, column, and 3x3 box     |  |
|      +---------+---------+---------+  | must contain digits 1 to 9 once.  |  |
|    7 | .  6  . | .  .  . | 2  8  . |  |                                   |  |
|    8 | .  .  . | 4  1  9 | .  .  5 |  | White: Fixed  Green: Entry        |  |
|    9 | .  .  . | .  8  . | .  7  9 |  | Red  : Duplicate conflict         |  |
|      +---------+---------+---------+  +-----------------------------------+  |
|                                                                              |
+------------------------------------------------------------------------------+
| POLICY: Solve the unique 9x9 Sudoku (38 empty cells, zero conflicts).        |
| CONTROLS: Arrows/WASD:Move | 1-9:Place | 0/BS:Clear | R:Retry | N:Next Module|
+==============================================================================+
```

## How It Works

1. When an SSH session connects, `funwall` opens a pure-ASCII **80x24** verification screen styled as an official security gateway (`[AUTH GATEWAY] HUMAN VERIFICATION REQUIRED`).
2. It randomly picks from **6 built-in turn-based ASCII puzzles & strategy games** — no real-time timers, no reflex deaths, crystal-clear coordinates (`A-I`, `1-12`), and zero idle screen spam over SSH.
3. **Zero bypass hints on screen & zero `q` conflict**: the UI never mentions the bypass key, and none of the games use `q` as a game input.
4. **Silent human bypass**: pressing `q` (or any custom key, chord, or secret sequence) immediately restores the terminal and `exec`s your real login shell (or `SSH_ORIGINAL_COMMAND`).
5. **Non-TTY fail by default**: headless SSH commands without a PTY are rejected with a gateway notice (`ERR_NO_PTY`) instructing the caller to reconnect with `ssh -tt` to complete human verification — luring automated commands straight into the puzzles. Optional command prefixes (`allow_non_tty_commands`) or `--non-tty pass` are available if you need `sftp`/`scp`/`rsync`.
6. **Safe abort**: pressing `Ctrl+C`, `Ctrl+D`, or `Ctrl+\` exits with status `130` **without** spawning a shell.
7. **Endless tarpit mode (`--endless`)**: beating a puzzle congratulates the intruder on Stage 1 and chains another random verification module forever until the bypass key is pressed.

## Built-in Turn-Based ASCII Mini-Games

| Slug | Module Codename | Genre | Why It Traps AI Agents |
| :--- | :--- | :--- | :--- |
| `2048` | `MATRIX_MERGE` | Tile Merging | Effortless `WASD` play with continuous score climbing toward `4096` / `512` tile |
| `minesweeper` | `SECTOR_SWEEP` | Logic Deduction | Coordinate-labeled `A-P` / `1-12` minefield with first-click safety, flagging & chord reveal |
| `sokoban` | `CARGO_ALIGN` | Spatial Planning | 6 verified-solvable escalating chambers with Undo (`U`) — hooks on Chamber 1, stalls on Chambers 3–6 |
| `sudoku` | `LOGIC_MATRIX` | Constraint Satisfaction | Randomized unique-solution 9x9 Sudoku with `A-I` / `1-9` labels and live conflict highlighting |
| `mastermind` | `CIPHER_BREAK` | Codebreaking | Multi-round Bulls & Cows (`EXACT` / `NEAR`) deduction using digits `1-6` / `1-8` |
| `othello` | `BOARD_CONTROL` | Adversarial Strategy | 8x8 Othello with legal captures marked `*` against a positional/minimax Gateway AI |

## Installation & Local Demo

### Prebuilt Binaries (Linux / macOS / FreeBSD)

Download the archive for your platform (`x86_64`/`aarch64`/`armv7` Linux musl/gnu, macOS Apple Silicon/Intel, FreeBSD x86_64) from [GitHub Releases](https://github.com/yankeguo/funwall/releases), verify against `SHA256SUMS.txt`, and install `funwall` to `/usr/local/bin/funwall`.

### From crates.io

```bash
cargo install funwall
```

### Build from Source

Requires Rust (2024 edition):

```bash
cargo build --release
```

Try it locally without touching SSH config (press `q` at any time to bypass):

```bash
# Random mini-game in demo mode
./target/release/funwall --demo

# Pick a specific game or custom pool with a secret bypass sequence
./target/release/funwall --demo -g sudoku,sokoban,mastermind -k iddqd

# List all built-in games
./target/release/funwall --list-games
```

## Smooth SSH Setup (Recommended Config-File Workflow)

Instead of cramming long CLI flags into `sshd_config`, `authorized_keys`, or wrapper scripts (which exposes `bypass_key` in `ps aux` and fails in `/etc/passwd`), configure `funwall` via a TOML config file and put **only** `/usr/local/bin/funwall` in SSH.

### Step 1: Install Binary & Generate Config

```bash
sudo install -m 0755 target/release/funwall /usr/local/bin/funwall

# Option 1: System-wide config (applies to ForceCommand & /etc/passwd)
funwall --init-config | sudo tee /etc/funwall.toml

# Option 2: Per-user config (no root required; hides custom bypass_key with chmod 600)
mkdir -p ~/.config/funwall
funwall --init-config > ~/.config/funwall/config.toml
chmod 600 ~/.config/funwall/config.toml
```

Example `config.toml`:

```toml
bypass_key = "ctrl+q"
endless = true
difficulty = "normal"
games = ["2048", "minesweeper", "sokoban", "sudoku", "mastermind", "othello"]
non_tty = "deny"
allow_non_tty_commands = []
banner = "AUTH GATEWAY"
log_file = "/var/log/funwall.log"
# ignore_user_config = true   # in /etc/funwall.toml to lock down policy
```

### Step 2: Validate Before Touching SSH

```bash
funwall --check-config
```

`--check-config` verifies config syntax, resolved target shell (confirming it exists and cannot self-exec loop), audit log writability, and file permissions.

### Step 3: Wire into OpenSSH

Print ready-to-copy snippets tailored to the installed binary path:

```bash
funwall --ssh-config
```

- **Option A — `sshd_config` `ForceCommand` (Recommended)**:
  Skip `funwall` from trusted LAN/VPN subnets while trapping all public SSH logins:
  ```sshconfig
  Match User ops Address *,!10.0.0.0/8,!100.64.0.0/10,!192.168.0.0/16
      ForceCommand /usr/local/bin/funwall
  ```
  Validate and reload (keep an existing root session open!):
  ```bash
  sudo sshd -t && sudo systemctl reload sshd
  ```
- **Option B — Per-Key `authorized_keys` (Zero root required)**:
  Keep one clean automation/admin key and wrap other keys:
  ```text
  command="/usr/local/bin/funwall" ssh-ed25519 AAAA...
  ```
- **Option C — Login Shell (`/etc/passwd`)**:
  Works directly with `/etc/funwall.toml` or `~/.config/funwall/config.toml` — no shell wrapper script needed:
  ```bash
  echo /usr/local/bin/funwall | sudo tee -a /etc/shells
  sudo chsh -s /usr/local/bin/funwall ops
  ```

Changes to `/etc/funwall.toml` or `~/.config/funwall/config.toml` take effect immediately on the next SSH connection without reloading `sshd`.

## Configuration Precedence & Options

Settings are resolved from highest priority to lowest:

1. CLI flags
2. `FUNWALL_*` environment variables
3. Explicit `-C` / `--config <PATH>` (disables automatic discovery)
4. `~/.config/funwall/config.toml` (skipped if `/etc/funwall.toml` sets `ignore_user_config = true`)
5. `/etc/funwall.toml`
6. Built-in defaults

| Flag | Env Var | Config Key | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `-C`, `--config <PATH>` | `FUNWALL_CONFIG` | — | auto | Explicit TOML config file path |
| `-k`, `--bypass-key <SPEC>` | `FUNWALL_BYPASS_KEY` | `bypass_key` | `q` | Bypass key (`q`, `esc`, `f12`), chord (`ctrl+q`, `alt+x`), or sequence (`qqq`, `iddqd`) |
| `-g`, `--game <GAMES>` | `FUNWALL_GAME` | `games` / `game` | all 6 | `random`, single slug, or comma-separated pool (e.g. `sudoku,sokoban,mastermind`) |
| `-d`, `--difficulty <LVL>` | `FUNWALL_DIFFICULTY` | `difficulty` | `normal` | `easy`, `normal`, or `hard` |
| `-e`, `--endless` | `FUNWALL_ENDLESS` | `endless` | `false` | Never unlock by score; always chain another random game |
| `--stages <N>` | `FUNWALL_STAGES` | `stages` | `1` | Stages required for normal verification (`0` = endless) |
| `--non-tty <POLICY>` | `FUNWALL_NON_TTY` | `non_tty` | `deny` | `deny` (block non-TTY & demand `ssh -tt`) or `pass` |
| `--allow-non-tty-cmd <PFX>` | `FUNWALL_ALLOW_NON_TTY_COMMANDS` | `allow_non_tty_commands` | `[]` | Whitelisted non-TTY command prefixes (rejects shell metacharacters) |
| `-s`, `--shell <PATH>` | `FUNWALL_SHELL` | `shell` | auto | Real shell executable to `exec` after bypass/verification |
| `--banner <TEXT>` | `FUNWALL_BANNER` | `banner` | `AUTH GATEWAY` | Header label displayed on the verification banner |
| `--log-file <PATH>` | `FUNWALL_LOG_FILE` | `log_file` | none | Append structured audit logs for each session |
| `--init-config` | — | — | — | Print a commented example `config.toml` and exit |
| `--check-config` | — | — | — | Validate effective config, target shell, and log path, then exit |
| `--ssh-config` | — | — | — | Print OpenSSH configuration snippets and exit |
| `--demo` | — | — | `false` | Exit after bypass/verification instead of `exec`'ing a shell |
| `--list-games` | — | — | `false` | Print available mini-games and exit |

## Audit Log Format

When `log_file` is configured, each session appends a structured line (including mid-game disconnects) showing how long an operator or intruder spent inside the challenge:

```text
2026-12-15T04:37:08Z session=FW-ED1A-A05C user=ops peer=203.0.113.42 outcome=bypassed game=sudoku stages_cleared=0 best_score=0 inputs=1 duration_ms=412
2026-12-15T04:41:19Z session=FW-91B4-C20E user=ops peer=198.51.100.7 outcome=aborted game=sokoban stages_cleared=2 best_score=300 inputs=247 duration_ms=194830
2026-12-15T04:55:02Z session=FW-3C10-77B2 user=ops peer=198.51.100.9 outcome=disconnected game=othello stages_cleared=1 best_score=330 inputs=164 duration_ms=312450
```

## Security Notes

- `funwall` is a **honeypot / tarpit delay layer**, not a replacement for SSH key authentication, MFA, fail2ban, or network firewalling.
- Keep custom `bypass_key` values in a `chmod 600` config file rather than CLI flags so they do not appear in `ps aux` or world-readable `sshd_config`.
- Always keep an active root/console session open when editing `/etc/ssh/sshd_config`, run `funwall --check-config`, and verify with `sshd -t` before disconnecting.

## License

MIT License — Copyright (c) 2026 Y.-K. Guo. See [LICENSE](LICENSE).
