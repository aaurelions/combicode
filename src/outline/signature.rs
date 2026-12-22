//! Parameter lists of declarations, which may span several lines.

/// Declarations with longer parameter lists are not recognized.
const MAX_LINES: usize = 64;

/// A 0-based line and the byte column within it.
#[derive(Debug, Clone, Copy)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

/// Parameter list collected from a declaration, plus the text following its `)`.
#[derive(Debug, Default)]
pub struct Signature {
    pub params: String,
    pub after: String,
    /// Position just after the closing `)`.
    pub close: Option<Position>,
}

impl Signature {
    /// Collect the balanced parameter list whose opening `(` is just before `open`.
    pub fn collect(lines: &[&str], open: Position) -> Option<Self> {
        let mut depth = 1usize;
        let mut params = String::new();
        let mut in_string = false;
        for (offset, text) in lines[open.line..].iter().take(MAX_LINES).enumerate() {
            let start = if offset == 0 { open.column } else { 0 };
            let segment = text.get(start..)?;
            for (index, ch) in segment.char_indices() {
                match ch {
                    '"' => in_string = !in_string,
                    '(' if !in_string => depth += 1,
                    ')' if !in_string => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(Self {
                                params: tidy_params(&params),
                                after: segment[index + 1..].to_string(),
                                close: Some(Position {
                                    line: open.line + offset,
                                    column: start + index + 1,
                                }),
                            });
                        }
                    }
                    _ => {}
                }
                params.push(ch);
            }
            params.push(' ');
        }
        None
    }
}

/// Join a parameter list onto one line, without a trailing comma.
fn tidy_params(params: &str) -> String {
    let joined = params.split_whitespace().collect::<Vec<_>>().join(" ");
    let joined = joined.replace("( ", "(").replace(" )", ")");
    joined.trim_end_matches(',').to_string()
}
