//! Shell outline rules.

use std::sync::LazyLock;

use super::{Language, MIN_LOOP_LINES, Rule, group, loop_label};
use crate::outline::blocks::Block;
use crate::outline::lexer::Syntax;

pub static LANGUAGE: LazyLock<Language> = LazyLock::new(|| Language {
    syntax: Syntax::HASH,
    statements_only: false,
    rules: vec![
        Rule::new(
            r"^(?:function\s+([\w.:-]+)(?:\s*\(\s*\))?|([\w.:-]+)\s*\(\s*\))",
            Block::Braces,
            |c, _| Some(format!("fn {}{}", group(c, 1), group(c, 2))),
        ),
        Rule::new(
            r"^(for|while|until)\s+(.+?)(?:\s*;\s*do)?\s*$",
            Block::Shell,
            |c, _| Some(loop_label(group(c, 1), group(c, 2))),
        )
        .min_lines(MIN_LOOP_LINES),
    ],
});
