//! Perl outline rules.

use std::sync::LazyLock;

use super::{Language, Rule, group};
use crate::outline::blocks::Block;
use crate::outline::lexer::Syntax;

pub static LANGUAGE: LazyLock<Language> = LazyLock::new(|| Language {
    syntax: Syntax::HASH,
    statements_only: false,
    rules: vec![
        Rule::new(r"^package\s+([\w:]+)", Block::Line, |c, _| {
            Some(format!("package {}", group(c, 1)))
        }),
        Rule::new(r"^sub\s+(\w+)", Block::Braces, |c, _| {
            Some(format!("fn {}", group(c, 1)))
        }),
    ],
});
