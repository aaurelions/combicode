//! Line-oriented lexers that tell code apart from comments and string literals.

/// Comment and string syntax of a language.
#[derive(Debug, Clone, Copy)]
pub struct Syntax {
    pub line_comments: &'static [&'static str],
    /// `/* ... */` comments.
    pub block_comments: bool,
    /// Backtick strings may span multiple lines (JavaScript templates, Go raw strings).
    pub multiline_backticks: bool,
    /// `/.../` regular expression literals (JavaScript).
    pub regex_literals: bool,
    /// Double-quoted strings may span lines, and `r#"..."#` raw strings exist (Rust).
    pub rust_strings: bool,
}

impl Syntax {
    /// Languages with only `marker` line comments and single-line strings.
    pub const fn line_comments(markers: &'static [&'static str]) -> Self {
        Self {
            line_comments: markers,
            block_comments: false,
            multiline_backticks: false,
            regex_literals: false,
            rust_strings: false,
        }
    }

    /// Languages with `//` and `/* ... */` comments.
    pub const C_LIKE: Self = Self {
        block_comments: true,
        ..Self::line_comments(&["//"])
    };

    /// Languages with `#` comments.
    pub const HASH: Self = Self::line_comments(&["#"]);
}

/// What the lexer is inside of.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum State {
    Code,
    BlockComment,
    Quoted(u8),
    /// Inside a Rust raw string closed by `"` and this many `#`.
    Raw(usize),
}

/// Scan one line, calling `visit(byte)` for every byte that is code (outside comments and
/// strings). Returns the state at the end of the line.
pub fn lex_line(line: &str, mut state: State, syntax: &Syntax, mut visit: impl FnMut(u8)) -> State {
    let bytes = line.as_bytes();
    let mut previous: Option<u8> = None;
    let mut j = 0;
    while j < bytes.len() {
        let ch = bytes[j];
        match state {
            State::BlockComment => {
                if bytes[j..].starts_with(b"*/") {
                    state = State::Code;
                    j += 1;
                }
            }
            State::Raw(hashes) => {
                if ch == b'"' && bytes[j + 1..].iter().take_while(|&&b| b == b'#').count() >= hashes
                {
                    state = State::Code;
                    j += hashes;
                }
            }
            State::Quoted(quote) => {
                if ch == b'\\' {
                    j += 1;
                } else if ch == quote {
                    state = State::Code;
                }
            }
            State::Code => {
                if syntax.block_comments && bytes[j..].starts_with(b"/*") {
                    state = State::BlockComment;
                    j += 1;
                } else if starts_line_comment(bytes, j, syntax) {
                    break;
                } else if let Some(hashes) = raw_string_start(bytes, j, syntax) {
                    state = State::Raw(hashes);
                    j += hashes + 1;
                } else if let Some(end) = regex_literal_end(bytes, j, previous, syntax) {
                    j = end;
                    previous = Some(b'/');
                } else if ch == b'"'
                    || (ch == b'`' && syntax.multiline_backticks)
                    || (ch == b'\'' && bytes[j + 1..].contains(&b'\''))
                {
                    state = State::Quoted(ch);
                    previous = Some(ch);
                } else {
                    if !ch.is_ascii_whitespace() {
                        previous = Some(ch);
                    }
                    visit(ch);
                }
            }
        }
        j += 1;
    }
    match state {
        State::Quoted(b'"') if syntax.rust_strings => state,
        State::Quoted(b'`') if syntax.multiline_backticks => state,
        State::Quoted(_) => State::Code,
        State::Code | State::BlockComment | State::Raw(_) => state,
    }
}

/// If a Rust raw string (`r"`, `r#"`, `br#"`) starts at `j`, the number of `#` marks.
fn raw_string_start(bytes: &[u8], j: usize, syntax: &Syntax) -> Option<usize> {
    if !syntax.rust_strings || bytes[j] != b'r' {
        return None;
    }
    let standalone = match j {
        0 => true,
        _ if bytes[j - 1] == b'b' => j < 2 || !is_identifier(bytes[j - 2]),
        _ => !is_identifier(bytes[j - 1]),
    };
    let hashes = bytes[j + 1..].iter().take_while(|&&b| b == b'#').count();
    (standalone && bytes.get(j + 1 + hashes) == Some(&b'"')).then_some(hashes)
}

/// If a JavaScript regular expression literal starts at `j`, the index of its closing `/`.
fn regex_literal_end(
    bytes: &[u8],
    j: usize,
    previous: Option<u8>,
    syntax: &Syntax,
) -> Option<usize> {
    let starts_operand = previous.is_none_or(|p| b"(,=:[!&|?{};~+-*%<>^".contains(&p));
    if !syntax.regex_literals || bytes[j] != b'/' || !starts_operand {
        return None;
    }
    let mut in_class = false;
    let mut k = j + 1;
    while k < bytes.len() {
        match bytes[k] {
            b'\\' => k += 1,
            b'[' => in_class = true,
            b']' => in_class = false,
            b'/' if !in_class => return Some(k),
            _ => {}
        }
        k += 1;
    }
    None
}

fn starts_line_comment(bytes: &[u8], j: usize, syntax: &Syntax) -> bool {
    syntax.line_comments.iter().any(|marker| {
        bytes[j..].starts_with(marker.as_bytes())
            && (*marker != "#" || j == 0 || bytes[j - 1].is_ascii_whitespace())
    })
}

/// For each line, whether it starts outside block comments and multi-line strings.
pub fn code_line_starts(lines: &[&str], syntax: &Syntax) -> Vec<bool> {
    let mut state = State::Code;
    lines
        .iter()
        .map(|line| {
            let starts_in_code = state == State::Code;
            state = lex_line(line, state, syntax, |_| {});
            starts_in_code
        })
        .collect()
}

/// For each line, whether it starts a Python statement (not inside brackets, a
/// triple-quoted string, or after a backslash continuation).
pub fn python_statement_starts(lines: &[&str]) -> Vec<bool> {
    let mut depth = 0usize;
    let mut triple: Option<u8> = None;
    let mut continued = false;
    let mut starts = Vec::with_capacity(lines.len());
    for line in lines {
        starts.push(triple.is_none() && depth == 0 && !continued);
        continued = false;
        let bytes = line.as_bytes();
        let mut j = 0;
        while j < bytes.len() {
            let ch = bytes[j];
            if let Some(quote) = triple {
                if bytes[j..].starts_with(&[quote; 3]) {
                    triple = None;
                    j += 3;
                    continue;
                }
                if ch == b'\\' {
                    j += 1;
                }
                j += 1;
                continue;
            }
            match ch {
                b'#' => break,
                b'"' | b'\'' if bytes[j..].starts_with(&[ch; 3]) => {
                    triple = Some(ch);
                    j += 3;
                    continue;
                }
                b'"' | b'\'' => {
                    j += 1;
                    while j < bytes.len() && bytes[j] != ch {
                        if bytes[j] == b'\\' {
                            j += 1;
                        }
                        j += 1;
                    }
                }
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                b'\\' if j + 1 == bytes.len() => continued = true,
                _ => {}
            }
            j += 1;
        }
    }
    starts
}

/// A word in a line of code, with the nearest non-space byte before it and the byte after.
pub struct Word<'a> {
    pub text: &'a str,
    pub before: Option<u8>,
    pub after: Option<u8>,
    /// Whether nothing but whitespace precedes the word.
    pub first: bool,
}

/// Words outside string literals and comments, for keyword-based block languages.
pub fn words<'a>(line: &'a str, comment: &str) -> Vec<Word<'a>> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut j = 0;
    let mut before = None;
    while j < bytes.len() {
        let ch = bytes[j];
        if bytes[j..].starts_with(comment.as_bytes()) {
            break;
        }
        if ch == b'"' || ch == b'\'' {
            j += 1;
            while j < bytes.len() && bytes[j] != ch {
                if bytes[j] == b'\\' {
                    j += 1;
                }
                j += 1;
            }
            before = Some(ch);
            j += 1;
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == b'_' {
            let start = j;
            while j < bytes.len() && is_identifier(bytes[j]) {
                j += 1;
            }
            if j < bytes.len() && matches!(bytes[j], b'?' | b'!') {
                j += 1;
            }
            out.push(Word {
                text: &line[start..j],
                before,
                after: bytes.get(j).copied(),
                first: out.is_empty() && before.is_none(),
            });
            before = Some(b'a');
            continue;
        }
        if !ch.is_ascii_whitespace() {
            before = Some(ch);
        }
        j += 1;
    }
    out
}

fn is_identifier(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}
