//! Python outline rules.

use std::sync::LazyLock;

use super::{Language, MIN_LOOP_LINES, Rule, function, group, loop_label};
use crate::outline::blocks::Block;
use crate::outline::lexer::Syntax;

pub static LANGUAGE: LazyLock<Language> = LazyLock::new(|| Language {
    syntax: Syntax::HASH,
    statements_only: true,
    rules: vec![
        Rule::new(r"^class\s+(\w+)", Block::Indent, |c, _| {
            Some(format!("class {}", group(c, 1)))
        }),
        Rule::new(
            r"^(async\s+)?def\s+(\w+)\s*(?:\[[^\]]*\])?\s*\(",
            Block::Indent,
            |c, s| {
                let returns = s
                    .after
                    .trim()
                    .strip_prefix("->")
                    .and_then(|rest| rest.rsplit_once(':'))
                    .map(|(annotation, _)| format!(" -> {}", annotation.trim()))
                    .unwrap_or_default();
                Some(function(group(c, 2), c.get(1).is_some(), &s.params) + &returns)
            },
        )
        .with_params(),
        Rule::new(
            r"^(async\s+)?(for|while)\s+(.+?):\s*(?:#.*)?$",
            Block::Indent,
            |c, _| Some(loop_label(group(c, 2), group(c, 3))),
        )
        .min_lines(MIN_LOOP_LINES),
    ],
});
