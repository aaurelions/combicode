//! Finding the last line of a block whose first line is known.

use std::sync::LazyLock;

use regex::Regex;

use super::lexer::{State, Syntax, lex_line, words};
use super::signature::Position;

/// How the extent of a symbol is determined once its first line is known.
#[derive(Debug, Clone, Copy)]
pub enum Block {
    /// `{ ... }`, skipping comments and strings.
    Braces,
    /// Python-style indentation.
    Indent,
    /// `... end` keywords (Ruby).
    Ruby,
    /// `... end` / `until` keywords (Lua).
    Lua,
    /// `do ... done` (shell loops).
    Shell,
    /// The symbol occupies only its first line.
    Line,
}

/// A Ruby endless method: `def name(args) = expression`.
static RUBY_ENDLESS_DEF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^def\s+[\w.]+[?!]?(?:\s*\(.*?\)\s*|\s+)=(?:[^=~>]|$)").expect("valid regex")
});

/// End line of a `{ ... }` block whose declaration starts at `from`.
///
/// A declaration that reaches `;` or a line that cannot continue it before any `{` is
/// treated as having no body and ends on that line.
pub fn brace_end(lines: &[&str], from: Position, syntax: &Syntax) -> usize {
    let mut depth = 0usize;
    let mut opened = false;
    let mut parens = 0isize;
    let mut state = State::Code;
    for i in from.line..lines.len() {
        let line = if i == from.line {
            lines[i].get(from.column..).unwrap_or("")
        } else {
            lines[i]
        };
        let mut closed = false;
        let mut last = None;
        state = lex_line(line, state, syntax, |ch| {
            if closed {
                return;
            }
            match ch {
                b'{' => {
                    depth += 1;
                    opened = true;
                }
                b'}' if opened => {
                    depth -= 1;
                    closed = depth == 0;
                }
                b'(' => parens += 1,
                b')' => parens -= 1,
                _ => {}
            }
            if !ch.is_ascii_whitespace() {
                last = Some(ch);
            }
        });
        if closed {
            return i;
        }
        let unfinished = opened || parens > 0 || state != State::Code;
        if !unfinished && (last == Some(b';') || !declaration_continues(lines, i)) {
            return i;
        }
    }
    lines.len() - 1
}

fn declaration_continues(lines: &[&str], i: usize) -> bool {
    const TAILS: &[&str] = &[",", "(", "=", "=>", "->", ":", "|", "&", "+", "where"];
    const HEADS: &[&str] = &[
        "{",
        "where",
        "->",
        "=>",
        ":",
        "throws",
        ".",
        "extends",
        "implements",
        ")",
        "&",
        "|",
        "+",
    ];
    let tail = lines[i].trim_end();
    if tail.is_empty() || TAILS.iter().any(|t| tail.ends_with(t)) {
        return true;
    }
    lines[i + 1..]
        .iter()
        .map(|line| line.trim())
        .find(|line| !line.is_empty())
        .is_some_and(|next| HEADS.iter().any(|h| next.starts_with(h)))
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// End line of an indentation block (Python). Comments at or below the block's own
/// indentation do not extend it.
pub fn indent_end(lines: &[&str], start: usize, statements: &[bool]) -> usize {
    let base = indent(lines[start]);
    let mut last = start;
    for i in start + 1..lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() {
            continue;
        }
        if statements[i] && indent(lines[i]) <= base {
            if trimmed.starts_with('#') {
                continue;
            }
            break;
        }
        last = i;
    }
    last
}

/// End line of a Ruby block opened at `start`.
pub fn ruby_end(lines: &[&str], start: usize) -> usize {
    if RUBY_ENDLESS_DEF.is_match(lines[start].trim()) {
        return start;
    }
    let mut depth = 0isize;
    for (i, line) in lines.iter().enumerate().skip(start) {
        let mut loop_line = false;
        let endless_def = RUBY_ENDLESS_DEF.is_match(line.trim());
        for word in words(line, "#") {
            if word.before == Some(b'.') || word.before == Some(b':') || word.after == Some(b':') {
                continue;
            }
            let statement_start = word.first
                || matches!(
                    word.before,
                    Some(b'=' | b'(' | b';' | b'|' | b'&' | b',' | b'[')
                );
            match word.text {
                "def" if endless_def => {}
                "class" | "module" | "def" | "begin" | "case" => depth += 1,
                "do" if !loop_line => depth += 1,
                "while" | "until" | "for" if statement_start => {
                    depth += 1;
                    loop_line = true;
                }
                "if" | "unless" if statement_start => depth += 1,
                "end" => {
                    depth -= 1;
                    if depth <= 0 {
                        return i;
                    }
                }
                _ => {}
            }
        }
    }
    lines.len() - 1
}

/// End line of a Lua block opened at `start`.
pub fn lua_end(lines: &[&str], start: usize) -> usize {
    let mut depth = 0isize;
    for (i, line) in lines.iter().enumerate().skip(start) {
        for word in words(line, "--") {
            if word.before == Some(b'.') || word.before == Some(b':') {
                continue;
            }
            match word.text {
                "function" | "if" | "do" | "repeat" => depth += 1,
                "end" | "until" => {
                    depth -= 1;
                    if depth <= 0 {
                        return i;
                    }
                }
                _ => {}
            }
        }
    }
    lines.len() - 1
}

/// End line of a shell `for`/`while`/`until` loop opened at `start`.
pub fn shell_loop_end(lines: &[&str], start: usize) -> usize {
    let mut depth = 0isize;
    for (i, line) in lines.iter().enumerate().skip(start) {
        for word in words(line, "#") {
            match word.text {
                "do" => depth += 1,
                "done" => {
                    depth -= 1;
                    if depth <= 0 {
                        return i;
                    }
                }
                _ => {}
            }
        }
    }
    lines.len() - 1
}
