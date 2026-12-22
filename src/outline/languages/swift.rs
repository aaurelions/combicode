//! Swift outline rules.

use std::sync::LazyLock;

use super::{Language, MIN_LOOP_LINES, Rule, function, group, has_word, kind_and_name, loop_label};
use crate::outline::blocks::Block;
use crate::outline::lexer::Syntax;

pub static LANGUAGE: LazyLock<Language> = LazyLock::new(|| Language {
    syntax: Syntax::C_LIKE,
    statements_only: false,
    rules: vec![
        Rule::new(
            concat!(
                r"^(?:@\w+\s+)*(?:(?:public|private|internal",
                r"|open|fileprivate|final|indirect)\s+)*(class",
                r"|struct|enum|protocol|extension|actor)\s+([\w.]+)"
            ),
            Block::Braces,
            kind_and_name,
        ),
        Rule::new(
            concat!(
                r"^(?:@\w+\s+)*(?:(?:public|private|internal",
                r"|open|fileprivate|static|class|override|final",
                r"|mutating|nonisolated)\s+)*func\s+([^\s(<]+)\s*",
                r"(?:<[^>]*>)?\s*\("
            ),
            Block::Braces,
            |c, s| {
                let asynchronous = has_word(&s.after, "async");
                Some(function(group(c, 1), asynchronous, &s.params))
            },
        )
        .with_params(),
        Rule::new(
            concat!(
                r"^(?:(?:public|private|internal|open|fileprivate",
                r"|required|convenience|override)\s+)*(init[?!]?)\s*\("
            ),
            Block::Braces,
            |c, s| Some(format!("{}({})", group(c, 1), s.params)),
        )
        .with_params(),
        Rule::new(r"^(for|while)\s+(.+?)\s*\{", Block::Braces, |c, _| {
            Some(loop_label(group(c, 1), group(c, 2)))
        })
        .min_lines(MIN_LOOP_LINES),
    ],
});
