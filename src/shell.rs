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
    let self_id = env::current_exe().ok().map(|p| FileIdentity::from_path(&p));

    let is_valid_shell = |candidate: &Path, require_abs: bool| -> bool {
        if require_abs && !candidate.is_absolute() {
            return false;
        }
        if !is_executable_file(candidate) {
            return false;
        }
        if let Some(ref me) = self_id
            && me.matches_path(candidate)
        {
            return false;
        }
        true
    };

    if let Some(path) = explicit {
        if is_valid_shell(path, false) {
            return Ok(path.to_path_buf());
        }
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "configured shell '{}' does not exist, is not executable, or points to funwall itself",
                path.display()
            ),
        ));
    }

    if let Ok(env_shell) = env::var("SHELL") {
        let p = PathBuf::from(&env_shell);
        if is_valid_shell(&p, true) {
            return Ok(p);
        }
    }

    if let Some(passwd_shell) = lookup_passwd_shell()
        && is_valid_shell(&passwd_shell, true)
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
        "/usr/local/bin/bash",
        "/usr/local/bin/zsh",
        "/bin/sh",
    ];

    for fb in fallbacks {
        let p = PathBuf::from(fb);
        if is_valid_shell(&p, true) {
            return Ok(p);
        }
    }

    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "could not locate a fallback shell executable",
    ))
}

struct FileIdentity {
    canonical: Option<PathBuf>,
    #[cfg(unix)]
    dev_ino: Option<(u64, u64)>,
}

impl FileIdentity {
    fn from_path(path: &Path) -> Self {
        let canonical = fs::canonicalize(path).ok();
        #[cfg(unix)]
        let dev_ino = {
            use std::os::unix::fs::MetadataExt;
            fs::metadata(path).ok().map(|m| (m.dev(), m.ino()))
        };
        Self {
            canonical,
            #[cfg(unix)]
            dev_ino,
        }
    }

    fn matches_path(&self, other: &Path) -> bool {
        if let Some(ref canon) = self.canonical
            && let Ok(other_canon) = fs::canonicalize(other)
            && &other_canon == canon
        {
            return true;
        }
        #[cfg(unix)]
        if let Some(id) = self.dev_ino {
            use std::os::unix::fs::MetadataExt;
            if let Ok(meta) = fs::metadata(other)
                && (meta.dev(), meta.ino()) == id
            {
                return true;
            }
        }
        false
    }
}

#[cfg(unix)]
fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|m| m.is_file() && (m.permissions().mode() & 0o111) != 0)
}

#[cfg(not(unix))]
fn is_executable_file(path: &Path) -> bool {
    path.is_file()
}

fn lookup_passwd_shell() -> Option<PathBuf> {
    let username = env::var("USER")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| env::var("LOGNAME").ok().filter(|s| !s.trim().is_empty()))?;
    let content = fs::read_to_string("/etc/passwd").ok()?;
    parse_passwd_shell(&content, &username)
}

fn parse_passwd_shell(content: &str, username: &str) -> Option<PathBuf> {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut fields = trimmed.split(':');
        let Some(user) = fields.next() else {
            continue;
        };
        if user == username
            && let Some(shell) = fields.nth(5)
            && !shell.is_empty()
        {
            return Some(PathBuf::from(shell));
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
        let basename = shell.file_name().and_then(|n| n.to_str()).unwrap_or("sh");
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

    #[test]
    fn rejects_self_executable_as_shell() {
        let me = env::current_exe().unwrap();
        assert!(resolve_shell(Some(&me)).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_non_executable_file_as_shell() {
        use std::os::unix::fs::PermissionsExt;
        let path = env::temp_dir().join(format!("funwall-nonexec-{}", std::process::id()));
        fs::write(&path, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        let res = resolve_shell(Some(&path));
        let _ = fs::remove_file(&path);
        assert!(res.is_err());
    }

    #[test]
    fn parses_passwd_skipping_comments_and_malformed_lines() {
        let sample = "\
# comment line

broken_line_without_colons
ops:x:1000:1000:Operator:/home/ops:/bin/bash
";
        assert_eq!(
            parse_passwd_shell(sample, "ops"),
            Some(PathBuf::from("/bin/bash"))
        );
        assert_eq!(parse_passwd_shell(sample, "missing"), None);
    }
}
