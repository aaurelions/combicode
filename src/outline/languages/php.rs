//! PHP outline rules.

use std::sync::LazyLock;

use super::{Language, MIN_LOOP_LINES, Rule, function, group, kind_and_name, parenthesized_loop};
use crate::outline::blocks::Block;
use crate::outline::lexer::Syntax;

pub static LANGUAGE: LazyLock<Language> = LazyLock::new(|| Language {
    syntax: Syntax {
        line_comments: &["//", "#"],
        ..Syntax::C_LIKE
    },
    statements_only: false,
    rules: vec![
        Rule::new(
            r"^(?:(?:abstract|final|readonly)\s+)*(class|interface|trait|enum)\s+(\w+)",
            Block::Braces,
            kind_and_name,
        ),
        Rule::new(
            concat!(
                r"^(?:(?:public|private|protected|static|abstract",
                r"|final)\s+)*function\s+&?(\w+)\s*\("
            ),
            Block::Braces,
            |c, s| Some(function(group(c, 1), false, &s.params)),
        )
        .with_params(),
        Rule::new(
            r"^(for|foreach|while)\s*\(",
            Block::Braces,
            parenthesized_loop,
        )
        .with_params()
        .min_lines(MIN_LOOP_LINES),
    ],
});
