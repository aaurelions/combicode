//! Lua outline rules.

use std::sync::LazyLock;

use super::{Language, MIN_LOOP_LINES, Rule, function, group, loop_label};
use crate::outline::blocks::Block;
use crate::outline::lexer::Syntax;

pub static LANGUAGE: LazyLock<Language> = LazyLock::new(|| Language {
    syntax: Syntax::line_comments(&["--"]),
    statements_only: false,
    rules: vec![
        Rule::new(
            r"^(?:local\s+)?function\s+([\w.:]+)\s*\(",
            Block::Lua,
            |c, s| Some(function(group(c, 1), false, &s.params)),
        )
        .with_params(),
        Rule::new(
            r"^(?:local\s+)?([\w.:]+)\s*=\s*function\s*\(",
            Block::Lua,
            |c, s| Some(function(group(c, 1), false, &s.params)),
        )
        .with_params(),
        Rule::new(r"^(for|while)\s+(.+?)\s+do\b", Block::Lua, |c, _| {
            Some(loop_label(group(c, 1), group(c, 2)))
        })
        .min_lines(MIN_LOOP_LINES),
    ],
});
