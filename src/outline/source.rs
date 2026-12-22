//! File content split into lines.

/// File content split into lines. A trailing newline does not start an extra line.
pub struct Source<'a> {
    /// Lines without `\n`; a trailing `\r` is kept so byte sizes stay exact.
    raw: Vec<&'a str>,
    /// Lines without line terminators, with a leading byte order mark removed.
    pub text: Vec<&'a str>,
    trailing_newline: bool,
}

impl<'a> Source<'a> {
    pub fn new(content: &'a str) -> Self {
        let trailing_newline = content.ends_with('\n');
        let body = content.strip_suffix('\n').unwrap_or(content);
        let raw: Vec<&str> = if content.is_empty() {
            Vec::new()
        } else {
            body.split('\n').collect()
        };
        let text = raw
            .iter()
            .enumerate()
            .map(|(i, line)| {
                let line = line.strip_suffix('\r').unwrap_or(line);
                if i == 0 {
                    line.strip_prefix('\u{feff}').unwrap_or(line)
                } else {
                    line
                }
            })
            .collect();
        Self {
            raw,
            text,
            trailing_newline,
        }
    }

    pub fn len(&self) -> usize {
        self.raw.len()
    }

    /// UTF-8 size of lines `start..=end` (0-based), including their line terminators.
    pub fn bytes(&self, start: usize, end: usize) -> usize {
        (start..=end)
            .map(|i| {
                let newline = i + 1 < self.raw.len() || self.trailing_newline;
                self.raw[i].len() + usize::from(newline)
            })
            .sum()
    }
}
