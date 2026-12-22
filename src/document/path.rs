//! Paths that are safe to restore on every platform.

use std::fmt;

use anyhow::{Result, ensure};

/// A relative, `/`-separated path that stays inside its root directory and is valid on
/// Linux, macOS and Windows.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PortablePath(String);

impl PortablePath {
    pub fn new(path: String) -> Result<Self> {
        let safe = !path.contains(|c: char| c.is_control() || matches!(c, '\\' | ':'))
            && path.split('/').all(is_portable_name);
        ensure!(safe, "unsafe file path {path:?}");
        Ok(Self(path))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn components(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
    }

    /// Paths of the directories that contain this path, innermost first.
    pub fn ancestors(&self) -> impl Iterator<Item = &str> {
        self.0.rmatch_indices('/').map(|(end, _)| &self.0[..end])
    }
}

impl fmt::Display for PortablePath {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Windows strips trailing dots and spaces; this also rules out `.` and `..`.
fn is_portable_name(name: &str) -> bool {
    !name.is_empty() && !name.ends_with(['.', ' ']) && !is_windows_device(name)
}

/// Names such as `NUL` or `com1.txt` refer to devices on Windows, with any extension.
fn is_windows_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    match stem.as_str() {
        "CON" | "PRN" | "AUX" | "NUL" => true,
        _ => stem
            .strip_prefix("COM")
            .or_else(|| stem.strip_prefix("LPT"))
            .is_some_and(|port| matches!(port.as_bytes(), [b'1'..=b'9'])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_portable_paths() {
        for path in [
            "", "..", "../x", "/abs", "a//b", "a/", "a\\b", "c:x", "nul.txt", "COM1", "dir/x.",
            "a ", "./a", "a\nb",
        ] {
            assert!(
                PortablePath::new(path.to_string()).is_err(),
                "{path:?} should be rejected"
            );
        }
        for path in ["a/b.txt", ".env.example", "COM0", "console.log", "con-tact"] {
            assert!(
                PortablePath::new(path.to_string()).is_ok(),
                "{path:?} should be accepted"
            );
        }
    }

    #[test]
    fn ancestors_are_listed_innermost_first() {
        let path = PortablePath::new("a/b/c.txt".to_string()).unwrap();
        assert_eq!(path.ancestors().collect::<Vec<_>>(), ["a/b", "a"]);
    }
}
