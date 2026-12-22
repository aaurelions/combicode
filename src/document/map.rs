//! The `<code_map>` section: the directory tree with an outline of each file.

use std::collections::BTreeMap;

use super::archive::content_lines;
use crate::outline::{self, Symbol};
use crate::project::SourceFile;
use crate::terminal::units::format_size;

pub const OPEN: &str = "<code_map>";
pub const CLOSE: &str = "</code_map>";

/// What the map shows.
#[derive(Debug, Clone, Copy)]
pub struct MapStyle {
    /// List classes, functions and other symbols under each file.
    pub outline: bool,
    pub sizes: bool,
    /// Wrap the map in `<code_map>` tags.
    pub tags: bool,
}

/// A map whose lines are known, but not yet the document lines they refer to.
pub struct CodeMap {
    style: MapStyle,
    rows: Vec<Row>,
}

struct Row {
    /// The tree branches and the name of the entry.
    text: String,
    details: Details,
}

enum Details {
    Directory,
    EmptyFile,
    OmittedFile {
        bytes: usize,
    },
    /// Lines `start..=end` (1-based) of the file with this index.
    Lines {
        file: usize,
        start: usize,
        end: usize,
        bytes: usize,
    },
}

impl CodeMap {
    pub fn new(project: &str, files: &[SourceFile], style: MapStyle) -> Self {
        let mut builder = Builder {
            files,
            style,
            rows: vec![Row {
                text: directory_name(project),
                details: Details::Directory,
            }],
        };
        builder.directory(&Directory::from_files(files), "");
        Self {
            style,
            rows: builder.rows,
        }
    }

    /// Number of lines `render` produces.
    pub fn line_count(&self) -> usize {
        self.rows.len() + if self.style.tags { 2 } else { 0 }
    }

    /// Render the map. `content_starts` holds the document line on which each file's
    /// content starts, or is `None` when the document does not include the code.
    pub fn render(&self, content_starts: Option<&[usize]>) -> String {
        let mut out = String::new();
        if self.style.tags {
            out.push_str(OPEN);
            out.push('\n');
        }
        for row in &self.rows {
            out.push_str(&row.text);
            if let Some(details) = self.describe(&row.details, content_starts) {
                out.push_str(&format!(" [{details}]"));
            }
            out.push('\n');
        }
        if self.style.tags {
            out.push_str(CLOSE);
            out.push('\n');
        }
        out
    }

    fn describe(&self, details: &Details, content_starts: Option<&[usize]>) -> Option<String> {
        let (mut parts, bytes) = match *details {
            Details::Directory => return None,
            Details::EmptyFile => return Some("empty".to_string()),
            Details::OmittedFile { bytes } => (vec!["content omitted".to_string()], bytes),
            Details::Lines {
                file,
                start,
                end,
                bytes,
            } => {
                let mut parts = vec![format!("OL: {start}-{end}")];
                if let Some(content_starts) = content_starts {
                    let offset = content_starts[file] - 1;
                    parts.push(format!("ML: {}-{}", offset + start, offset + end));
                }
                (parts, bytes)
            }
        };
        if self.style.sizes {
            parts.push(format_size(bytes));
        }
        Some(parts.join(" | "))
    }
}

#[derive(Default)]
struct Directory<'a> {
    entries: BTreeMap<&'a str, Node<'a>>,
}

enum Node<'a> {
    Directory(Directory<'a>),
    /// Index of the file.
    File(usize),
}

impl<'a> Directory<'a> {
    fn from_files(files: &'a [SourceFile]) -> Self {
        let mut root = Self::default();
        for (index, file) in files.iter().enumerate() {
            root.insert(&file.path, index);
        }
        root
    }

    fn insert(&mut self, path: &'a str, file: usize) {
        let Some((name, rest)) = path.split_once('/') else {
            self.entries.insert(path, Node::File(file));
            return;
        };
        let node = self
            .entries
            .entry(name)
            .or_insert_with(|| Node::Directory(Self::default()));
        match node {
            Node::Directory(directory) => directory.insert(rest, file),
            Node::File(_) => unreachable!("a path cannot be both a file and a directory"),
        }
    }
}

struct Builder<'a> {
    files: &'a [SourceFile],
    style: MapStyle,
    rows: Vec<Row>,
}

impl Builder<'_> {
    fn directory(&mut self, directory: &Directory, prefix: &str) {
        for (position, (name, node)) in directory.entries.iter().enumerate() {
            let (branch, child_prefix) = branches(prefix, position + 1 == directory.entries.len());
            match node {
                Node::Directory(child) => {
                    self.rows.push(Row {
                        text: branch + &directory_name(name),
                        details: Details::Directory,
                    });
                    self.directory(child, &child_prefix);
                }
                Node::File(index) => self.file(*index, branch + &display_name(name), &child_prefix),
            }
        }
    }

    fn file(&mut self, index: usize, text: String, child_prefix: &str) {
        let file = &self.files[index];
        let details = match file.content.as_deref() {
            None => Details::OmittedFile { bytes: file.bytes },
            Some("") => Details::EmptyFile,
            Some(content) => Details::Lines {
                file: index,
                start: 1,
                end: content_lines(content),
                bytes: file.bytes,
            },
        };
        self.rows.push(Row { text, details });
        if let (Some(content), true) = (&file.content, self.style.outline) {
            self.symbols(index, &outline::outline(&file.path, content), child_prefix);
        }
    }

    fn symbols(&mut self, file: usize, symbols: &[Symbol], prefix: &str) {
        for (position, symbol) in symbols.iter().enumerate() {
            let (branch, child_prefix) = branches(prefix, position + 1 == symbols.len());
            self.rows.push(Row {
                text: branch + &symbol.label,
                details: Details::Lines {
                    file,
                    start: symbol.start,
                    end: symbol.end,
                    bytes: symbol.bytes,
                },
            });
            self.symbols(file, &symbol.children, &child_prefix);
        }
    }
}

/// What precedes an entry's name, and the prefix of the entries below it.
fn branches(prefix: &str, last: bool) -> (String, String) {
    if last {
        (format!("{prefix}└── "), format!("{prefix}    "))
    } else {
        (format!("{prefix}├── "), format!("{prefix}│   "))
    }
}

fn directory_name(name: &str) -> String {
    display_name(name) + "/"
}

/// Map entries are single lines, so control characters in names are escaped.
fn display_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        if ch.is_control() {
            out.extend(ch.escape_default());
        } else {
            out.push(ch);
        }
    }
    out
}
