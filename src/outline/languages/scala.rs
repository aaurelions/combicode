//! Scala outline rules.

use std::sync::LazyLock;

use super::{Language, Rule, group, kind_and_name};
use crate::outline::blocks::Block;
use crate::outline::lexer::Syntax;

pub static LANGUAGE: LazyLock<Language> = LazyLock::new(|| Language {
    syntax: Syntax::C_LIKE,
    statements_only: false,
    rules: vec![
        Rule::new(
            concat!(
                r"^(?:(?:final|sealed|abstract|implicit|private",
                r"|protected|case|lazy)\s+)*(class|object|trait",
                r"|enum)\s+(\w+)"
            ),
            Block::Braces,
            kind_and_name,
        ),
        Rule::new(
            concat!(
                r"^(?:(?:override|private|protected|final|implicit",
                r"|inline)\s+)*def\s+(\w+)\s*(?:\[[^\]]*\])?",
                r"(\(.*?\))?"
            ),
            Block::Braces,
            |c, _| Some(format!("fn {}{}", group(c, 1), group(c, 2))),
        ),
    ],
});
