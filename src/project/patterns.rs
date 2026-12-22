//! Sets of gitignore-style patterns.

use std::path::Path;

use anyhow::{Context, Result};
use ignore::gitignore::{Gitignore, GitignoreBuilder};

/// Patterns relative to the project root.
pub struct PatternSet(Gitignore);

impl PatternSet {
    /// Compile `patterns`; `origin` tells the user where an invalid pattern comes from.
    pub fn new<P: AsRef<str>>(origin: &str, patterns: impl IntoIterator<Item = P>) -> Result<Self> {
        // Paths are matched relative to the project, so the patterns need no root.
        let mut builder = GitignoreBuilder::new("");
        for pattern in patterns {
            let pattern = pattern.as_ref().trim();
            builder
                .add_line(None, pattern)
                .with_context(|| format!("invalid {origin} pattern {pattern:?}"))?;
        }
        let set = builder
            .build()
            .with_context(|| format!("invalid {origin} patterns"))?;
        Ok(Self(set))
    }

    /// Whether the entry itself matches. Use it while walking, when excluded directories
    /// are not entered.
    pub fn matches_entry(&self, relative: &Path, is_dir: bool) -> bool {
        self.0.matched(relative, is_dir).is_ignore()
    }

    /// Whether the file or a directory that contains it matches.
    pub fn matches_file(&self, relative: &Path) -> bool {
        self.0
            .matched_path_or_any_parents(relative, false)
            .is_ignore()
    }
}
