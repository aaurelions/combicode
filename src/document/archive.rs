//! The `<code>` section format: writing file records and parsing them back.
//!
//! ```text
//! <code>
//! <file path="src/main.rs" bytes="42">
//! ...exactly 42 bytes of content...
//! </file>
//!
//! <file path="assets/large.json" omitted="true" />
//! </code>
//! ```
//!
//! `bytes` is the exact UTF-8 length of the content, so content may contain anything,
//! including text that looks like a record. A newline is added before `</file>` only when
//! the content does not already end with one.

use std::collections::HashSet;
use std::sync::LazyLock;

use anyhow::{Context, Result, bail, ensure};
use regex::bytes::Regex;

use super::attribute::{escape, unescape};
use super::map;
use super::path::PortablePath;
use crate::project::SourceFile;

pub const OPEN: &str = "<code>";
pub const CLOSE: &str = "</code>";
const FILE_CLOSE: &str = "</file>";
/// Invalid headers are quoted in error messages up to this length.
const MAX_QUOTED_BYTES: usize = 200;

static HEADER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^<file path="([^"]*)"(?: bytes="(\d+)">| omitted="true" />)$"#)
        .expect("valid regex")
});

/// A rendered `<code>` section.
pub struct CodeSection {
    pub text: String,
    /// For each file, the line on which its content starts. 1-based within the section.
    pub content_starts: Vec<usize>,
}

impl CodeSection {
    pub fn render(files: &[SourceFile]) -> Self {
        let mut text = format!("{OPEN}\n");
        let mut line = 1;
        let mut content_starts = Vec::with_capacity(files.len());
        for (index, file) in files.iter().enumerate() {
            if index > 0 {
                text.push('\n');
                line += 1;
            }
            content_starts.push(line + 2);
            line += write_record(&mut text, &file.path, file.content.as_deref());
        }
        text.push_str(CLOSE);
        text.push('\n');
        Self {
            text,
            content_starts,
        }
    }
}

/// Append a file record to `out` and return the number of lines written.
fn write_record(out: &mut String, path: &str, content: Option<&str>) -> usize {
    let path = escape(path);
    let Some(content) = content else {
        out.push_str(&format!("<file path=\"{path}\" omitted=\"true\" />\n"));
        return 1;
    };
    let bytes = content.len();
    out.push_str(&format!("<file path=\"{path}\" bytes=\"{bytes}\">\n"));
    out.push_str(content);
    if !content.is_empty() && !content.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(FILE_CLOSE);
    out.push('\n');
    content_lines(content) + 2
}

/// Number of lines a file's content occupies in the document.
pub fn content_lines(content: &str) -> usize {
    content.split_inclusive('\n').count()
}

/// A file record read from a document. `content` is `None` for omitted files.
#[derive(Debug, PartialEq, Eq)]
pub struct Record {
    pub path: PortablePath,
    pub content: Option<Vec<u8>>,
}

/// Parse every file record in a Combicode document.
pub fn parse(document: &[u8]) -> Result<Vec<Record>> {
    let mut records = Vec::new();
    let mut parser = Parser::at_code_section(document)?;
    while let Some(record) = parser.next_record()? {
        records.push(record);
    }
    ensure!(!records.is_empty(), "the document contains no files");
    reject_conflicts(&records)?;
    Ok(records)
}

/// Every path must be unique, and no file may also be used as a directory.
fn reject_conflicts(records: &[Record]) -> Result<()> {
    let mut paths = HashSet::new();
    for Record { path, .. } in records {
        ensure!(
            paths.insert(path.as_str()),
            "duplicate file path {:?}",
            path.as_str()
        );
    }
    for Record { path, .. } in records {
        if let Some(parent) = path.ancestors().find(|parent| paths.contains(parent)) {
            bail!("{:?} conflicts with the file {parent:?}", path.as_str());
        }
    }
    Ok(())
}

struct Parser<'a> {
    rest: &'a [u8],
}

impl<'a> Parser<'a> {
    /// Skip the prompt, the map and the opening tag.
    fn at_code_section(document: &'a [u8]) -> Result<Self> {
        let mut parser = Self { rest: document };
        // Only a map before the code counts: file contents may include its tags too.
        let section = parser.skip_past(&[map::OPEN, OPEN]);
        if section == Some(map::OPEN) {
            parser
                .skip_past(&[map::CLOSE])
                .context("the <code_map> section is not closed")?;
        }
        if section != Some(OPEN) {
            parser
                .skip_past(&[OPEN])
                .context("no <code> section found; regenerate the document with code included")?;
        }
        Ok(parser)
    }

    /// Skip up to and including the first line that equals one of `lines`.
    fn skip_past(&mut self, lines: &[&'static str]) -> Option<&'static str> {
        while !self.rest.is_empty() {
            let current = self.take_line();
            if let Some(line) = lines.iter().find(|line| line.as_bytes() == current) {
                return Some(line);
            }
        }
        None
    }

    /// The next record, or `None` at the end of the section.
    fn next_record(&mut self) -> Result<Option<Record>> {
        while let Some(rest) = self.rest.strip_prefix(b"\n") {
            self.rest = rest;
        }
        ensure!(!self.rest.is_empty(), "the <code> section is not closed");
        let header = self.take_line();
        if header == CLOSE.as_bytes() {
            return Ok(None);
        }
        let captures = HEADER.captures(header).with_context(|| {
            let quoted = &header[..header.len().min(MAX_QUOTED_BYTES)];
            format!(
                "invalid file record header: {}",
                String::from_utf8_lossy(quoted)
            )
        })?;
        let path = str::from_utf8(&captures[1]).context("file path is not UTF-8")?;
        let path = PortablePath::new(unescape(path)?)?;
        let content = match captures.get(2) {
            None => None,
            Some(bytes) => {
                let bytes = str::from_utf8(bytes.as_bytes())?
                    .parse()
                    .context("invalid byte count")?;
                Some(self.take_content(bytes, &path)?.to_vec())
            }
        };
        Ok(Some(Record { path, content }))
    }

    /// Consume a line and its terminator.
    fn take_line(&mut self) -> &'a [u8] {
        let end = self.rest.iter().position(|&b| b == b'\n');
        let line = &self.rest[..end.unwrap_or(self.rest.len())];
        self.rest = end.map_or(&[], |end| &self.rest[end + 1..]);
        line
    }

    /// Consume `bytes` bytes of content and the closing tag.
    fn take_content(&mut self, bytes: usize, path: &PortablePath) -> Result<&'a [u8]> {
        let path = path.as_str();
        let (content, rest) = self
            .rest
            .split_at_checked(bytes)
            .with_context(|| format!("content of {path:?} is truncated"))?;
        self.rest = rest;
        if !content.is_empty() && !content.ends_with(b"\n") {
            self.rest = rest
                .strip_prefix(b"\n")
                .with_context(|| format!("content of {path:?} has the wrong byte count"))?;
        }
        ensure!(
            self.take_line() == FILE_CLOSE.as_bytes(),
            "content of {path:?} does not match its byte count (was the document edited or its line endings converted?)"
        );
        Ok(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(files: &[(&str, Option<&str>)]) -> String {
        let mut out = String::from("<code_map>\nfake <code>\n</code_map>\n\n<code>\n");
        for (i, (path, content)) in files.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            write_record(&mut out, path, *content);
        }
        out.push_str("</code>\n");
        out
    }

    #[test]
    fn round_trips_tricky_content_and_paths() {
        let files: Vec<(&str, Option<&str>)> = vec![
            ("empty.txt", Some("")),
            ("no-newline.txt", Some("last line")),
            ("newlines.txt", Some("one\n\n\n")),
            ("windows.txt", Some("alpha\r\nbeta\r\n")),
            (
                "unicode.txt",
                Some("\u{feff}Привіт 🌍\nline\u{2028}separator\n"),
            ),
            (
                "fences.md",
                Some("<file path=\"x\" bytes=\"1\">\n</file>\n</code>\n"),
            ),
            ("nested/a space [%] & \"q\" <ü>.txt", Some("some content\n")),
            ("big.bin", None),
        ];
        let parsed = parse(document(&files).as_bytes()).unwrap();
        let expected: Vec<Record> = files
            .iter()
            .map(|(path, content)| Record {
                path: PortablePath::new(path.to_string()).unwrap(),
                content: content.map(|c| c.as_bytes().to_vec()),
            })
            .collect();
        assert_eq!(parsed, expected);
    }

    #[test]
    fn content_may_contain_map_tags() {
        let mut doc = String::from("<code>\n");
        write_record(&mut doc, "a.md", Some("<code_map>\n"));
        doc.push_str("</code>\n");
        assert_eq!(parse(doc.as_bytes()).unwrap().len(), 1);
    }

    #[test]
    fn content_line_counts() {
        assert_eq!(content_lines(""), 0);
        assert_eq!(content_lines("a"), 1);
        assert_eq!(content_lines("a\n"), 1);
        assert_eq!(content_lines("a\n\n"), 2);
        assert_eq!(content_lines("a\r\nb"), 2);
    }

    #[test]
    fn rejects_wrong_byte_counts_and_paths() {
        let mut doc = document(&[("a.txt", Some("hello\n"))]);
        doc = doc.replace("bytes=\"6\"", "bytes=\"4\"");
        assert!(parse(doc.as_bytes()).is_err());
        let doc = document(&[("../x", Some("x"))]);
        assert!(parse(doc.as_bytes()).is_err());
        let doc = document(&[("a", Some("x")), ("a/b", Some("y"))]);
        assert!(parse(doc.as_bytes()).is_err());
        let doc = document(&[("a", Some("x")), ("a", Some("y"))]);
        assert!(parse(doc.as_bytes()).is_err());
    }

    #[test]
    fn missing_code_section_is_an_error() {
        assert!(parse(b"<code_map>\nproject/\n</code_map>\n").is_err());
        assert!(parse(b"<code>\n</code>\n").is_err());
        assert!(parse(b"<code>\n<file path=\"a\" bytes=\"0\">\n</file>\n").is_err());
    }
}
