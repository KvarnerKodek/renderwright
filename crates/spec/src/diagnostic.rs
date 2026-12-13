use std::fmt;
use std::path::PathBuf;

use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub file: PathBuf,
    pub path: String,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            write!(f, "{}: {}", self.file.display(), self.message)
        } else {
            write!(f, "{}:{}: {}", self.file.display(), self.path, self.message)
        }
    }
}

pub(crate) fn expected(expected: impl fmt::Display, found: impl fmt::Display) -> String {
    format!("expected {expected}, found {found}")
}

pub(crate) fn join(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_owned()
    } else {
        format!("{path}.{key}")
    }
}

pub(crate) fn describe(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(b) => format!("boolean `{b}`"),
        Value::Number(n) => format!("number `{n}`"),
        Value::String(s) => format!("string `{s}`"),
        Value::Array(_) => "an array".to_owned(),
        Value::Object(_) => "an object".to_owned(),
    }
}

/// Rewrites serde's `invalid type: X, expected Y` family into `expected Y, found X`.
pub(crate) fn from_serde(message: &str) -> String {
    let message = strip_location(message);
    let message = match message.split_once(": ") {
        Some((path, rest)) if !path.contains(char::is_whitespace) => rest,
        _ => message,
    };
    for prefix in ["invalid type: ", "invalid value: ", "invalid length "] {
        if let Some((found, want)) = message
            .strip_prefix(prefix)
            .and_then(|r| r.split_once(", expected "))
        {
            return expected(want, found);
        }
    }
    for prefix in ["unknown field ", "unknown variant "] {
        if let Some(rest) = message.strip_prefix(prefix) {
            let kind = prefix.trim_start_matches("unknown ").trim_end();
            return match rest.split_once(", expected ") {
                Some((name, want)) => expected(want, format!("{kind} {name}")),
                None => match rest.split_once(", there are no ") {
                    Some((name, _)) => expected(format!("no {kind}s"), format!("{kind} {name}")),
                    None => message.to_owned(),
                },
            };
        }
    }
    if let Some(field) = message.strip_prefix("missing field ") {
        return expected(format!("field {field}"), "none");
    }
    message.to_owned()
}

fn strip_location(message: &str) -> &str {
    match message.rfind(" at line ") {
        Some(i)
            if message[i + 9..]
                .split_once(" column ")
                .is_some_and(|(l, c)| is_digits(l) && is_digits(c)) =>
        {
            &message[..i]
        }
        _ => message,
    }
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}
