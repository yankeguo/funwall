use std::env;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rand::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionOutcome {
    Bypassed,
    Verified,
    Aborted,
    Disconnected,
    NonTtyPass,
    NonTtyAllowed,
    NonTtyDeny,
}

impl SessionOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bypassed => "bypassed",
            Self::Verified => "verified",
            Self::Aborted => "aborted",
            Self::Disconnected => "disconnected",
            Self::NonTtyPass => "non_tty_pass",
            Self::NonTtyAllowed => "non_tty_allowed",
            Self::NonTtyDeny => "non_tty_deny",
        }
    }
}

pub struct AuditRecord<'a> {
    pub session_id: &'a str,
    pub outcome: SessionOutcome,
    pub game: &'a str,
    pub stages_cleared: u32,
    pub best_score: u32,
    pub inputs: u64,
    pub duration: Duration,
}

pub fn generate_session_id() -> String {
    let mut rng = rand::thread_rng();
    let a: u16 = rng.r#gen();
    let b: u16 = rng.r#gen();
    format!("FW-{a:04X}-{b:04X}")
}

pub fn write_audit_log(path: Option<&Path>, record: &AuditRecord<'_>) {
    let Some(path) = path else {
        return;
    };

    let ts = utc_iso8601_now();
    let raw_user = env::var("USER")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| env::var("LOGNAME").ok().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| "unknown".to_string());
    let user = sanitize_field(&raw_user);
    let peer = sanitize_field(&detect_peer_ip());

    let line = format!(
        "{ts} session={} user={user} peer={peer} outcome={} game={} stages_cleared={} best_score={} inputs={} duration_ms={}\n",
        record.session_id,
        record.outcome.as_str(),
        record.game,
        record.stages_cleared,
        record.best_score,
        record.inputs,
        record.duration.as_millis(),
    );

    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}

fn detect_peer_ip() -> String {
    if let Ok(conn) = env::var("SSH_CONNECTION").or_else(|_| env::var("SSH_CLIENT"))
        && let Some(ip) = conn.split_whitespace().next()
        && !ip.is_empty()
    {
        return ip.to_string();
    }
    "local".to_string()
}

fn sanitize_field(s: &str) -> String {
    let sanitized: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() && !matches!(c, '=' | '"' | '\'') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if sanitized.is_empty() {
        "unknown".to_string()
    } else {
        sanitized
    }
}

fn utc_iso8601_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format_unix_utc(secs)
}

/// Convert UNIX epoch seconds to UTC ISO-8601 string using Howard Hinnant's
/// civil-from-days algorithm.
pub fn format_unix_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_known_timestamps() {
        assert_eq!(format_unix_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_unix_utc(1_709_164_800), "2024-02-29T00:00:00Z");
        assert_eq!(format_unix_utc(1_735_689_599), "2024-12-31T23:59:59Z");
    }

    #[test]
    fn sanitizes_audit_fields_against_injection() {
        assert_eq!(sanitize_field("ops=root \"bad\"\n"), "ops_root__bad__");
        assert_eq!(sanitize_field("2001:db8::1"), "2001:db8::1");
        assert_eq!(sanitize_field(""), "unknown");
        assert_eq!(SessionOutcome::Disconnected.as_str(), "disconnected");
    }
}
