//! Rust outline rules.

use std::sync::LazyLock;

use super::{Language, MIN_LOOP_LINES, Rule, function, group, kind_and_name, loop_label};
use crate::outline::blocks::Block;
use crate::outline::lexer::Syntax;

pub static LANGUAGE: LazyLock<Language> = LazyLock::new(|| Language {
    syntax: Syntax {
        rust_strings: true,
        ..Syntax::C_LIKE
    },
    statements_only: false,
    rules: vec![
        Rule::new(
            r"^(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?(struct|enum|union|trait)\s+(\w+)",
            Block::Braces,
            kind_and_name,
        ),
        Rule::new(r"^(?:unsafe\s+)?impl\b(.*)", Block::Braces, |c, _| {
            let rest = group(c, 1);
            let rest = rest.split(" where").next().unwrap_or(rest);
            Some(format!(
                "impl{}",
                rest.trim_end().trim_end_matches('{').trim_end()
            ))
        }),
        Rule::new(
            r"^(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*\{",
            Block::Braces,
            |c, _| Some(format!("mod {}", group(c, 1))),
        ),
        Rule::new(r"^macro_rules!\s*(\w+)", Block::Braces, |c, _| {
            Some(format!("macro {}!", group(c, 1)))
        }),
        Rule::new(
            concat!(
                r#"^(?:pub(?:\([^)]*\))?\s+)?(?:default\s+)?"#,
                r#"(?:const\s+)?(async\s+)?(?:unsafe\s+)?(?:extern\s+"[^"]*"\s+)?fn\s+"#,
                r#"(\w+)\s*(?:<.*?>)?\s*\("#
            ),
            Block::Braces,
            |c, s| Some(function(group(c, 2), c.get(1).is_some(), &s.params)),
        )
        .with_params(),
        Rule::new(
            r"^(?:'\w+:\s*)?(for|while|loop)\b(.*)$",
            Block::Braces,
            |c, _| Some(loop_label(group(c, 1), group(c, 2))),
        )
        .min_lines(MIN_LOOP_LINES),
    ],
});
