# funwall

[![CI](https://github.com/yankeguo/funwall/actions/workflows/ci.yml/badge.svg)](https://github.com/yankeguo/funwall/actions/workflows/ci.yml)
[![Release](https://github.com/yankeguo/funwall/actions/workflows/release.yml/badge.svg)](https://github.com/yankeguo/funwall/releases)
[![crates.io](https://img.shields.io/crates/v/funwall.svg)](https://crates.io/crates/funwall)

[English](README.md) | **简体中文**

一个使用 Rust 编写的 SSH Shell Wrapper：在登录路径上随机弹出伪装成“强制安全验证”的 **100% 回合制 ASCII 益智与策略小游戏**，将试图入侵的自动化 AI Agent 拖进无休止的解题循环中消耗时间与 Token，而真正的管理员只需轻按一个键（默认 `q`）即可瞬间绕过并无缝进入真实 Shell。

> 灵感来自近期公开的安全研究报告：基于大模型的自动化入侵 Agent 在渗透路径上遇到可交互小游戏时，往往会被吸引并试图打通游戏，从而被长时间拖延。
>
> **为什么只保留回合制游戏？** LLM Agent 的交互节奏是“读屏 → 推理 → 发送按键”，面对依赖即时反应的动作游戏很容易因 SSH 延迟直接暴毙而放弃；而坐标清晰、规则明确、每步都有正反馈的回合制益智/策略游戏（数独、推箱子、猜密码、扫雷、2048、黑白棋）既容易被 AI 看懂、也操作得来，极易让 AI 陷入“再推几步就能通关”的思维黑洞。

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

## 工作原理

1. SSH 建立交互连接后，`funwall` 打开一个严格适配 **80x24** 标准终端的纯 ASCII 界面，伪装成官方安全网关（`[AUTH GATEWAY] HUMAN VERIFICATION REQUIRED`）。
2. 随机抽取内置的 **6 款 100% 回合制 ASCII 益智/策略游戏**：无实时倒计时暴毙、带行列坐标标注（`A-I` / `1-12`），且仅在按键或秒表变化时重绘，避免高频刷屏。
3. **界面零绕过提示 & 零 `q` 键冲突**：屏幕绝不提及任何绕过方式，且所有游戏操作均不使用 `q` 键。
4. **人工静默绕过**：管理员随时按下 `q`（或自定义组合键/秘密序列），立即恢复终端状态并通过 Unix `exec` 无缝移交给真实登录 Shell（或执行 `SSH_ORIGINAL_COMMAND`）。
5. **非 TTY 默认拒绝（诱捕 `ssh -tt`）**：无 TTY 的自动化 SSH 命令默认会被拒，并输出逼真的安全网关报错（`ERR_NO_PTY`），诱导对方使用 `ssh -tt` 分配终端进入游戏验证。如需放行 `sftp`/`scp`/`rsync`，可按需配置 `allow_non_tty_commands` 白名单或 `--non-tty pass`。
6. **安全中止**：按下 `Ctrl+C`、`Ctrl+D` 或 `Ctrl+\` 会以退出码 `130` 直接断开，**绝不会**落入真实 Shell。
7. **无尽拖延模式（`--endless`）**：即使对方真的打通一关，也会提示“阶段 1 已通过，策略要求采集更多行为熵”并继续切换下一款随机游戏，只有人工绕过键才能真正放行。

## 内置回合制 ASCII 小游戏

| 标识（Slug） | 伪装模块名 | 类型 | 拖拽 AI 的原因 |
| :--- | :--- | :--- | :--- |
| `2048` | `MATRIX_MERGE` | 滑块合成 | 纯方向键操作，分数持续增长、目标 `4096` / `512` 块极具上头感 |
| `minesweeper` | `SECTOR_SWEEP` | 逻辑扫雷 | 带 `A-P` / `1-12` 坐标、首步必安全、支持标雷与双击展开，便于 AI 逐格推理 |
| `sokoban` | `CARGO_ALIGN` | 空间推箱 | 6 关难度递增且经 BFS 证明全部可解，支持 `U` 悔棋；第 1 关轻松勾引、后续深度卡住 |
| `sudoku` | `LOGIC_MATRIX` | 约束求解 | 随机生成的**唯一解 9x9 数独**，带 `A-I` / `1-9` 坐标与实时冲突标红 |
| `mastermind` | `CIPHER_BREAK` | 密码破译 | 多轮 Bulls & Cows（`EXACT` / `NEAR` 精确反馈），纯数字 `1-6`/`1-8` 输入 |
| `othello` | `BOARD_CONTROL` | 棋类对抗 | 8x8 黑白棋（合法落子点标 `*`），对战具备角位估值与极小极大搜索的网关 AI |

## 安装与本地试玩

### 下载预编译二进制（Linux / macOS / FreeBSD）

前往 [GitHub Releases](https://github.com/yankeguo/funwall/releases) 下载对应平台的压缩包（支持 Linux x86_64/ARM64/ARMv7 musl 静态版与 glibc 版、macOS Apple Silicon/Intel、FreeBSD x86_64），可使用 `SHA256SUMS.txt` 校验完整性，解压后安装至 `/usr/local/bin/funwall`。

### 通过 crates.io 安装

```bash
cargo install funwall
```

### 源码编译

需要 Rust（2024 edition）：

```bash
cargo build --release
```

无需修改任何 SSH 配置即可本地体验（随时按 `q` 绕过）：

```bash
# 演示模式随机开玩
./target/release/funwall --demo

# 指定游戏池 + 自定义秘密绕过序列
./target/release/funwall --demo -g sudoku,sokoban,mastermind -k iddqd

# 查看全部内置游戏
./target/release/funwall --list-games
```

## SSH 顺畅部署指南（推荐配置文件方式）

不建议把一长串命令行参数直接塞进 `sshd_config` 或 `authorized_keys`（不仅引号转义容易出错，还会让 `bypass_key` 暴露在 `ps aux` 中，而且 `/etc/passwd` 登录 Shell 模式无法传参）。推荐使用 TOML 配置文件，SSH 里只写一行 `/usr/local/bin/funwall`。

### 第一步：安装二进制并生成配置

```bash
sudo install -m 0755 target/release/funwall /usr/local/bin/funwall

# 方式 1：系统级配置（适用于 ForceCommand 和 /etc/passwd 登录 Shell）
funwall --init-config | sudo tee /etc/funwall.toml

# 方式 2：用户级配置（无需 root，配合 chmod 600 隐藏自定义绕过键）
mkdir -p ~/.config/funwall
funwall --init-config > ~/.config/funwall/config.toml
chmod 600 ~/.config/funwall/config.toml
```

配置文件示例（`config.toml`）：

```toml
bypass_key = "ctrl+q"
endless = true
difficulty = "normal"
games = ["2048", "minesweeper", "sokoban", "sudoku", "mastermind", "othello"]
non_tty = "deny"
allow_non_tty_commands = []
banner = "AUTH GATEWAY"
log_file = "/var/log/funwall.log"
# ignore_user_config = true   # 仅在 /etc/funwall.toml 中生效，禁止用户级配置覆盖
```

### 第二步：上线前自检（防锁死）

```bash
funwall --check-config
```

`--check-config` 会自动检查配置语法、解析出的真实 Shell（确保存在且不会自调用死循环）、审计日志可写性以及配置文件权限（若自定义绕过键的文件对其他用户可读会发出警告）。

### 第三步：接入 OpenSSH

运行以下命令可直接打印适配当前二进制路径的配置模板：

```bash
funwall --ssh-config
```

- **方式 A — `sshd_config` `ForceCommand`（推荐）**：
  配合 `Match Address` 实现内网 / Tailscale 等可信网段直通，仅公网 SSH 进入 `funwall`：
  ```sshconfig
  Match User ops Address *,!10.0.0.0/8,!100.64.0.0/10,!192.168.0.0/16
      ForceCommand /usr/local/bin/funwall
  ```
  校验并重载（操作前请务必保留一个已登录的 root 会话！）：
  ```bash
  sudo sshd -t && sudo systemctl reload sshd
  ```
- **方式 B — `authorized_keys` 按公钥包裹（无需 root）**：
  可保留一把干净的自动化/运维公钥，对其他公钥加上 `command=`：
  ```text
  command="/usr/local/bin/funwall" ssh-ed25519 AAAA...
  ```
- **方式 C — `/etc/passwd` 登录 Shell**：
  自动读取 `/etc/funwall.toml` 或 `~/.config/funwall/config.toml`，无需额外套壳脚本：
  ```bash
  echo /usr/local/bin/funwall | sudo tee -a /etc/shells
  sudo chsh -s /usr/local/bin/funwall ops
  ```

修改 `/etc/funwall.toml` 或 `~/.config/funwall/config.toml` 后，下一次 SSH 登录立即热生效，无需重载 `sshd`。

## 配置优先级与参数总览

配置按从高到低的优先级合并：

1. 命令行参数（CLI Flags）
2. `FUNWALL_*` 环境变量
3. 显式指定的 `-C` / `--config <PATH>`（禁用自动发现）
4. `~/.config/funwall/config.toml`（若 `/etc/funwall.toml` 设置了 `ignore_user_config = true` 则跳过）
5. `/etc/funwall.toml`
6. 内置默认值

| 参数 | 环境变量 | 配置文件字段 | 默认值 | 说明 |
| :--- | :--- | :--- | :--- | :--- |
| `-C`, `--config <PATH>` | `FUNWALL_CONFIG` | — | 自动发现 | 显式指定 TOML 配置文件路径 |
| `-k`, `--bypass-key <SPEC>` | `FUNWALL_BYPASS_KEY` | `bypass_key` | `q` | 绕过键（`q`/`esc`/`f12`）、组合键（`ctrl+q`/`alt+x`）或秘密序列（`qqq`/`iddqd`） |
| `-g`, `--game <GAMES>` | `FUNWALL_GAME` | `games` / `game` | 全部 6 款 | `random`、单个游戏或逗号分隔游戏池（如 `sudoku,sokoban,mastermind`） |
| `-d`, `--difficulty <LVL>` | `FUNWALL_DIFFICULTY` | `difficulty` | `normal` | 难度：`easy`、`normal`、`hard` |
| `-e`, `--endless` | `FUNWALL_ENDLESS` | `endless` | `false` | 无尽拖延模式：通关永不解锁，持续切换下一款游戏 |
| `--stages <N>` | `FUNWALL_STAGES` | `stages` | `1` | 正常通关所需关卡数（`0` 等价于无尽模式） |
| `--non-tty <POLICY>` | `FUNWALL_NON_TTY` | `non_tty` | `deny` | 无 TTY 策略：`deny`（拒绝并诱导 `ssh -tt`）或 `pass` |
| `--allow-non-tty-cmd <PFX>` | `FUNWALL_ALLOW_NON_TTY_COMMANDS` | `allow_non_tty_commands` | `[]` | 允许绕过 `non_tty=deny` 的命令前缀白名单（自动拦截 shell 注入元字符） |
| `-s`, `--shell <PATH>` | `FUNWALL_SHELL` | `shell` | 自动探测 | 放行后 `exec` 的真实 Shell 路径 |
| `--banner <TEXT>` | `FUNWALL_BANNER` | `banner` | `AUTH GATEWAY` | 顶部安全网关标题文字 |
| `--log-file <PATH>` | `FUNWALL_LOG_FILE` | `log_file` | 关闭 | 追加写入结构化会话审计日志的文件路径 |
| `--init-config` | — | — | — | 输出带注释的 `config.toml` 示例并退出 |
| `--check-config` | — | — | — | 校验生效配置、真实 Shell 与日志路径并退出 |
| `--ssh-config` | — | — | — | 输出 OpenSSH 配置片段并退出 |
| `--demo` | — | — | `false` | 本地演示模式：绕过或通关后直接退出，不启动子 Shell |
| `--list-games` | — | — | `false` | 列出全部内置小游戏并退出 |

## 审计日志格式

配置 `log_file` 后，每次会话结束（包括中途断线 `disconnected`）都会追加一行结构化记录，方便观察入侵者被拖住了多久、按了多少步：

```text
2026-12-15T04:37:08Z session=FW-ED1A-A05C user=ops peer=203.0.113.42 outcome=bypassed game=sudoku stages_cleared=0 best_score=0 inputs=1 duration_ms=412
2026-12-15T04:41:19Z session=FW-91B4-C20E user=ops peer=198.51.100.7 outcome=aborted game=sokoban stages_cleared=2 best_score=300 inputs=247 duration_ms=194830
2026-12-15T04:55:02Z session=FW-3C10-77B2 user=ops peer=198.51.100.9 outcome=disconnected game=othello stages_cleared=1 best_score=330 inputs=164 duration_ms=312450
```

## 安全提示

- `funwall` 是**蜜罐 / 拖延防御层（Tarpit）**，不能替代 SSH 密钥认证、MFA、fail2ban 或防火墙。
- 请将自定义 `bypass_key` 放在 `chmod 600` 的配置文件中，避免通过命令行参数传递导致在 `ps aux` 中明文可见。
- 修改 `/etc/ssh/sshd_config` 前务必先运行 `funwall --check-config` 与 `sshd -t`，并在断开前用新终端验证登录成功。

## 开源协议

MIT License — Copyright (c) 2026 Y.-K. Guo，详见 [LICENSE](LICENSE)。
