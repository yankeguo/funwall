use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Determine the effective command requested by SSH or `-c`.
pub fn effective_command(cli_command: Option<&str>) -> Option<String> {
    if let Some(cmd) = cli_command {
        return Some(cmd.to_string());
    }
    env::var("SSH_ORIGINAL_COMMAND")
        .ok()
        .filter(|s| !s.is_empty())
}

/// Resolve the real shell executable, carefully avoiding infinite self-exec
/// when `funwall` itself is configured as the user's login shell.
pub fn resolve_shell(explicit: Option<&Path>) -> io::Result<PathBuf> {
    let self_exe = env::current_exe().ok().and_then(|p| fs::canonicalize(p).ok());

    let is_valid_shell = |candidate: &Path| -> bool {
        if !candidate.is_file() {
            return false;
        }
        if let Some(ref me) = self_exe
            && let Ok(canon) = fs::canonicalize(candidate)
            && &canon == me
        {
            return false;
        }
        true
    };

    if let Some(path) = explicit {
        if is_valid_shell(path) {
            return Ok(path.to_path_buf());
        }
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "configured shell '{}' does not exist or points to funwall itself",
                path.display()
            ),
        ));
    }

    if let Ok(env_shell) = env::var("SHELL") {
        let p = PathBuf::from(&env_shell);
        if is_valid_shell(&p) {
            return Ok(p);
        }
    }

    if let Some(passwd_shell) = lookup_passwd_shell()
        && is_valid_shell(&passwd_shell)
    {
        return Ok(passwd_shell);
    }

    #[cfg(target_os = "macos")]
    let fallbacks = ["/bin/zsh", "/bin/bash", "/bin/sh"];
    #[cfg(not(target_os = "macos"))]
    let fallbacks = [
        "/bin/bash",
        "/bin/zsh",
        "/usr/bin/bash",
        "/usr/bin/zsh",
        "/bin/sh",
    ];

    for fb in fallbacks {
        let p = PathBuf::from(fb);
        if is_valid_shell(&p) {
            return Ok(p);
        }
    }

    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "could not locate a fallback shell executable",
    ))
}

fn lookup_passwd_shell() -> Option<PathBuf> {
    let username = env::var("USER")
        .or_else(|_| env::var("LOGNAME"))
        .ok()?;
    let content = fs::read_to_string("/etc/passwd").ok()?;
    for line in content.lines() {
        let mut fields = line.split(':');
        let user = fields.next()?;
        if user == username {
            let shell = fields.nth(5)?;
            if !shell.is_empty() {
                return Some(PathBuf::from(shell));
            }
        }
    }
    None
}

/// Replace the current process with the target shell (or run `shell -c <cmd>`).
/// Only returns on failure to exec.
#[cfg(unix)]
pub fn exec_shell(shell: &Path, command: Option<&str>) -> io::Error {
    use std::os::unix::process::CommandExt;

    let mut proc = Command::new(shell);

    // Ensure $SHELL inside the child session reflects the real shell, not funwall.
    proc.env("SHELL", shell);

    if let Some(cmd) = command {
        proc.arg("-c").arg(cmd);
    } else {
        // Standard UNIX login shell convention: argv[0] starts with '-'.
        let basename = shell
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("sh");
        proc.arg0(format!("-{basename}"));
    }

    proc.exec()
}

#[cfg(not(unix))]
pub fn exec_shell(shell: &Path, command: Option<&str>) -> io::Error {
    let mut proc = Command::new(shell);
    if let Some(cmd) = command {
        proc.arg("-c").arg(cmd);
    }
    match proc.status() {
        Ok(status) => std::process::exit(status.code().unwrap_or(0)),
        Err(err) => err,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_fallback_or_env_shell() {
        let shell = resolve_shell(None).expect("should find a shell on unix");
        assert!(shell.is_file());
    }

    #[test]
    fn rejects_nonexistent_explicit_shell() {
        let err = resolve_shell(Some(Path::new("/definitely/not/a/shell")));
        assert!(err.is_err());
    }
}
