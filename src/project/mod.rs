//! Selecting and reading the project files to pack.

mod patterns;
mod reader;

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path};

use anyhow::{Context, Result};
use ignore::{Walk, WalkBuilder};
use same_file::Handle;

use crate::document;
use patterns::PatternSet;
use reader::Contents;

const DEFAULT_IGNORE: &str = include_str!("defaults.gitignore");
const IGNORE_FILE: &str = ".combicodeignore";

pub struct Selection<'a> {
    pub root: &'a Path,
    pub include: &'a [String],
    pub exclude: &'a [String],
    pub omit_content: &'a [String],
    pub gitignore: bool,
    /// The file being written, which must not pack itself.
    pub output: Option<Handle>,
}

pub struct SourceFile {
    /// Path relative to the root, with `/` separators.
    pub path: String,
    /// `None` when the content is omitted on request.
    pub content: Option<String>,
    pub bytes: usize,
}

/// Why a selected file was not packed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SkipReason {
    Binary,
    NotUtf8,
    Unreadable,
    PreviousOutput,
}

impl fmt::Display for SkipReason {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::Binary => "binary",
            Self::NotUtf8 => "not UTF-8",
            Self::Unreadable => "unreadable",
            Self::PreviousOutput => "previous Combicode output",
        })
    }
}

#[derive(Default)]
pub struct Collection {
    /// Files in map order.
    pub files: Vec<SourceFile>,
    /// Number of files skipped for each reason.
    pub skipped: BTreeMap<SkipReason, usize>,
    pub warnings: Vec<String>,
}

impl Collection {
    fn skip(&mut self, reason: SkipReason) {
        *self.skipped.entry(reason).or_default() += 1;
    }

    fn skip_with_warning(&mut self, reason: SkipReason, warning: String) {
        self.skip(reason);
        self.warnings.push(warning);
    }

    /// Read the file `full` and add it as `path`, or record why it is skipped.
    fn add(&mut self, full: &Path, path: String, omit_content: bool) {
        let file = if omit_content {
            reader::text_size(full).map(|size| match size {
                Some(bytes) => Ok((None, bytes)),
                None => Err(SkipReason::Binary),
            })
        } else {
            reader::read(full).map(|contents| match contents {
                Contents::Text(text) if document::is_document(&text) => {
                    Err(SkipReason::PreviousOutput)
                }
                Contents::Text(text) => {
                    let bytes = text.len();
                    Ok((Some(text), bytes))
                }
                Contents::Binary => Err(SkipReason::Binary),
                Contents::NotUtf8 => Err(SkipReason::NotUtf8),
            })
        };
        match file {
            Ok(Ok((content, bytes))) => self.files.push(SourceFile {
                path,
                content,
                bytes,
            }),
            Ok(Err(reason @ SkipReason::NotUtf8)) => {
                self.skip_with_warning(reason, format!("skipping {path}: not valid UTF-8"));
            }
            Ok(Err(reason)) => self.skip(reason),
            Err(error) => {
                self.skip_with_warning(SkipReason::Unreadable, format!("skipping {path}: {error}"));
            }
        }
    }
}

/// Walk `selection.root` and read every selected file.
pub fn collect(selection: &Selection) -> Result<Collection> {
    let root = selection.root;
    let include = (!selection.include.is_empty())
        .then(|| PatternSet::new("--include", selection.include))
        .transpose()?;
    let omit_content = PatternSet::new("--omit-content", selection.omit_content)?;

    let mut collection = Collection::default();
    for entry in walk(selection)? {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                collection.skip_with_warning(SkipReason::Unreadable, error.to_string());
                continue;
            }
        };
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let full = entry.path();
        let relative = full.strip_prefix(root).unwrap_or(full);
        if include.as_ref().is_some_and(|i| !i.matches_file(relative))
            || is_same_file(full, selection.output.as_ref())
        {
            continue;
        }
        match portable_path(relative) {
            Some(path) => collection.add(full, path, omit_content.matches_file(relative)),
            None => collection.skip_with_warning(
                SkipReason::Unreadable,
                format!(
                    "skipping {}: file name is not valid UTF-8",
                    relative.display()
                ),
            ),
        }
    }
    collection
        .files
        .sort_by(|a, b| a.path.split('/').cmp(b.path.split('/')));
    Ok(collection)
}

/// Walk the project without entering excluded directories.
fn walk(selection: &Selection) -> Result<Walk> {
    let root = selection.root.to_path_buf();
    // One set, so that later patterns can re-include what earlier ones exclude.
    let submodules = submodule_patterns(&root)?;
    let patterns = DEFAULT_IGNORE
        .lines()
        .chain(submodules.iter().map(String::as_str))
        .chain(selection.exclude.iter().map(String::as_str));
    let excluded = PatternSet::new("--exclude", patterns)?;
    let walk = WalkBuilder::new(&root)
        .hidden(false)
        .follow_links(false)
        .require_git(false)
        .parents(selection.gitignore)
        .git_ignore(selection.gitignore)
        .git_global(selection.gitignore)
        .git_exclude(selection.gitignore)
        .ignore(selection.gitignore)
        .add_custom_ignore_filename(IGNORE_FILE)
        .filter_entry(move |entry| {
            let is_dir = entry.file_type().is_some_and(|t| t.is_dir());
            let relative = entry.path().strip_prefix(&root).unwrap_or(entry.path());
            relative.as_os_str().is_empty() || !excluded.matches_entry(relative, is_dir)
        })
        .build();
    Ok(walk)
}

fn is_same_file(path: &Path, output: Option<&Handle>) -> bool {
    output.is_some_and(|output| Handle::from_path(path).is_ok_and(|handle| handle == *output))
}

fn portable_path(relative: &Path) -> Option<String> {
    let parts = relative
        .components()
        .map(|component| match component {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some(parts.join("/"))
}

/// Paths of git submodules declared in `.gitmodules`, as anchored patterns.
fn submodule_patterns(root: &Path) -> Result<Vec<String>> {
    let path = root.join(".gitmodules");
    let content = match fs::read_to_string(&path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error).with_context(|| format!("cannot read {}", path.display())),
    };
    Ok(content
        .lines()
        .filter_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == "path").then(|| format!("/{}", value.trim().trim_matches('/')))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_patterns() {
        let defaults = PatternSet::new("default", DEFAULT_IGNORE.lines()).unwrap();
        for (path, is_dir) in [("node_modules", true), ("a/.env.local", false)] {
            assert!(defaults.matches_entry(Path::new(path), is_dir), "{path}");
        }
        for path in [".env.example", "src/main.rs"] {
            assert!(!defaults.matches_entry(Path::new(path), false), "{path}");
        }
    }
}
