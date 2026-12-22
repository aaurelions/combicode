//! Escaping of attribute values in file records.

use anyhow::{Context, Result};

/// Escape markup and control characters, so that a value stays on one line.
pub fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c if c.is_control() => out.push_str(&format!("&#x{:X};", c as u32)),
            c => out.push(c),
        }
    }
    out
}

pub fn unescape(value: &str) -> Result<String> {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let tail = &rest[amp..];
        let end = tail
            .find(';')
            .context("invalid character reference in path")?;
        let entity = &tail[1..end];
        let ch = match entity {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            _ => entity
                .strip_prefix("#x")
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .and_then(char::from_u32)
                .with_context(|| format!("invalid character reference &{entity}; in path"))?,
        };
        out.push(ch);
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_special_characters() {
        for value in ["plain", "a & b", "<\"q\">", "tab\tline\n", "&amp;", "ü🌍"] {
            let escaped = escape(value);
            assert!(!escaped.contains(['<', '>', '"', '\n']), "{escaped}");
            assert_eq!(unescape(&escaped).unwrap(), value);
        }
    }

    #[test]
    fn rejects_invalid_references() {
        for value in ["&amp", "&nope;", "&#xD800;", "&#xZZ;"] {
            assert!(unescape(value).is_err(), "{value} should be rejected");
        }
    }
}
