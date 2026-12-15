use std::collections::VecDeque;

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BypassSpec {
    SingleKey {
        code: KeyCode,
        modifiers: KeyModifiers,
    },
    Sequence(Vec<char>),
}

impl BypassSpec {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("bypass key specification cannot be empty".to_string());
        }

        // Check for modifier+key syntax: ctrl+q, ctrl-q, alt+x, alt-x
        if let Some((mod_part, key_part)) = split_modifier(trimmed) {
            let modifiers = match mod_part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "c" => KeyModifiers::CONTROL,
                "alt" | "meta" | "m" => KeyModifiers::ALT,
                other => return Err(format!("unsupported modifier '{other}' in bypass key '{raw}'")),
            };

            let code = parse_named_key(key_part)
                .or_else(|| {
                    let mut chars = key_part.chars();
                    let ch = chars.next()?;
                    if chars.next().is_none() {
                        Some(KeyCode::Char(ch.to_ascii_lowercase()))
                    } else {
                        None
                    }
                })
                .ok_or_else(|| format!("invalid key '{key_part}' in bypass key '{raw}'"))?;

            return Ok(Self::SingleKey { code, modifiers });
        }

        // Named special key without modifiers (e.g., esc, tab, f12)
        if let Some(code) = parse_named_key(trimmed) {
            return Ok(Self::SingleKey {
                code,
                modifiers: KeyModifiers::NONE,
            });
        }

        let chars: Vec<char> = trimmed.chars().collect();
        if chars.len() == 1 {
            return Ok(Self::SingleKey {
                code: KeyCode::Char(chars[0]),
                modifiers: KeyModifiers::NONE,
            });
        }

        Ok(Self::Sequence(chars))
    }

    pub fn describe_redacted(&self) -> String {
        match self {
            Self::SingleKey { modifiers, code } => {
                if modifiers.contains(KeyModifiers::CONTROL) {
                    "Ctrl chord".to_string()
                } else if modifiers.contains(KeyModifiers::ALT) {
                    "Alt chord".to_string()
                } else if matches!(code, KeyCode::Char(_)) {
                    "single key".to_string()
                } else {
                    "special key".to_string()
                }
            }
            Self::Sequence(seq) => format!("{}-char sequence", seq.len()),
        }
    }
}

fn split_modifier(s: &str) -> Option<(&str, &str)> {
    // Support '+' or '-' separator when prefix is a recognized modifier word.
    for sep in ['+', '-'] {
        if let Some((left, right)) = s.split_once(sep)
            && !left.is_empty()
            && !right.is_empty()
        {
            let lower = left.to_ascii_lowercase();
            if matches!(lower.as_str(), "ctrl" | "control" | "c" | "alt" | "meta" | "m") {
                return Some((left, right));
            }
        }
    }
    None
}

fn parse_named_key(s: &str) -> Option<KeyCode> {
    let lower = s.to_ascii_lowercase();
    match lower.as_str() {
        "esc" | "escape" => Some(KeyCode::Esc),
        "tab" => Some(KeyCode::Tab),
        "enter" | "return" => Some(KeyCode::Enter),
        "space" => Some(KeyCode::Char(' ')),
        "backspace" | "bs" => Some(KeyCode::Backspace),
        "delete" | "del" => Some(KeyCode::Delete),
        "insert" | "ins" => Some(KeyCode::Insert),
        "home" => Some(KeyCode::Home),
        "end" => Some(KeyCode::End),
        _ => {
            if let Some(num) = lower.strip_prefix('f')
                && let Ok(n) = num.parse::<u8>()
                && (1..=12).contains(&n)
            {
                return Some(KeyCode::F(n));
            }
            None
        }
    }
}

pub struct BypassDetector {
    spec: BypassSpec,
    history: VecDeque<char>,
}

impl BypassDetector {
    pub fn new(spec: BypassSpec) -> Self {
        let cap = match &spec {
            BypassSpec::Sequence(seq) => seq.len(),
            BypassSpec::SingleKey { .. } => 0,
        };
        Self {
            spec,
            history: VecDeque::with_capacity(cap),
        }
    }

    pub fn feed(&mut self, event: KeyEvent) -> bool {
        if event.kind != KeyEventKind::Press {
            return false;
        }

        match &self.spec {
            BypassSpec::SingleKey { code, modifiers } => {
                let relevant_mods = event.modifiers & (KeyModifiers::CONTROL | KeyModifiers::ALT);
                if relevant_mods != *modifiers {
                    return false;
                }
                match (code, event.code) {
                    (KeyCode::Char(expected), KeyCode::Char(actual)) => {
                        if !modifiers.is_empty() {
                            actual.eq_ignore_ascii_case(expected)
                        } else {
                            actual == *expected
                        }
                    }
                    (expected, actual) => actual == *expected,
                }
            }
            BypassSpec::Sequence(target) => {
                let relevant_mods = event.modifiers & (KeyModifiers::CONTROL | KeyModifiers::ALT);
                if !relevant_mods.is_empty() {
                    self.history.clear();
                    return false;
                }
                if let KeyCode::Char(ch) = event.code {
                    if self.history.len() == target.len() {
                        self.history.pop_front();
                    }
                    self.history.push_back(ch);
                    self.history.len() == target.len()
                        && self.history.iter().eq(target.iter())
                } else {
                    self.history.clear();
                    false
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    #[test]
    fn parses_default_q() {
        let spec = BypassSpec::parse("q").unwrap();
        let mut det = BypassDetector::new(spec);
        assert!(!det.feed(press(KeyCode::Char('a'), KeyModifiers::NONE)));
        assert!(!det.feed(press(KeyCode::Char('Q'), KeyModifiers::SHIFT)));
        assert!(!det.feed(press(KeyCode::Char('q'), KeyModifiers::CONTROL)));
        assert!(det.feed(press(KeyCode::Char('q'), KeyModifiers::NONE)));
    }

    #[test]
    fn parses_ctrl_combo() {
        let spec = BypassSpec::parse("Ctrl+Q").unwrap();
        let mut det = BypassDetector::new(spec);
        assert!(!det.feed(press(KeyCode::Char('q'), KeyModifiers::NONE)));
        assert!(det.feed(press(KeyCode::Char('q'), KeyModifiers::CONTROL)));
    }

    #[test]
    fn parses_special_keys() {
        let spec = BypassSpec::parse("F12").unwrap();
        let mut det = BypassDetector::new(spec);
        assert!(!det.feed(press(KeyCode::F(11), KeyModifiers::NONE)));
        assert!(det.feed(press(KeyCode::F(12), KeyModifiers::NONE)));

        let esc = BypassSpec::parse("esc").unwrap();
        let mut det_esc = BypassDetector::new(esc);
        assert!(det_esc.feed(press(KeyCode::Esc, KeyModifiers::NONE)));
    }

    #[test]
    fn matches_overlapping_sequence() {
        let spec = BypassSpec::parse("aab").unwrap();
        let mut det = BypassDetector::new(spec);
        assert!(!det.feed(press(KeyCode::Char('a'), KeyModifiers::NONE)));
        assert!(!det.feed(press(KeyCode::Char('a'), KeyModifiers::NONE)));
        assert!(!det.feed(press(KeyCode::Char('a'), KeyModifiers::NONE)));
        assert!(det.feed(press(KeyCode::Char('b'), KeyModifiers::NONE)));
    }

    #[test]
    fn rejects_empty_spec() {
        assert!(BypassSpec::parse("   ").is_err());
    }
}
