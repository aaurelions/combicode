//! Go outline rules.

use std::sync::LazyLock;

use super::{Language, MIN_LOOP_LINES, Rule, group, loop_label};
use crate::outline::blocks::Block;
use crate::outline::lexer::Syntax;

pub static LANGUAGE: LazyLock<Language> = LazyLock::new(|| Language {
    syntax: Syntax {
        multiline_backticks: true,
        ..Syntax::C_LIKE
    },
    statements_only: false,
    rules: vec![
        Rule::new(
            r"^type\s+(\w+)(?:\[[^\]]*\])?\s+(struct|interface)\b",
            Block::Braces,
            |c, _| Some(format!("{} {}", group(c, 2), group(c, 1))),
        ),
        Rule::new(
            r"^func\s+(?:(\([^)]*\))\s*)?(\w+)\s*(?:\[[^\]]*\])?\s*\(",
            Block::Braces,
            |c, s| {
                let receiver = c
                    .get(1)
                    .map(|m| format!("{} ", m.as_str()))
                    .unwrap_or_default();
                Some(format!("fn {receiver}{}({})", group(c, 2), s.params))
            },
        )
        .with_params(),
        Rule::new(r"^for\b(.*)\{\s*$", Block::Braces, |c, _| {
            Some(loop_label("for", group(c, 1)))
        })
        .min_lines(MIN_LOOP_LINES),
    ],
});
