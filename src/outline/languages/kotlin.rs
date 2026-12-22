//! Kotlin outline rules.

use std::sync::LazyLock;

use super::{
    Language, MIN_LOOP_LINES, Rule, function, group, has_word, kind_and_name, parenthesized_loop,
};
use crate::outline::blocks::Block;
use crate::outline::lexer::Syntax;

pub static LANGUAGE: LazyLock<Language> = LazyLock::new(|| Language {
    syntax: Syntax::C_LIKE,
    statements_only: false,
    rules: vec![
        Rule::new(
            concat!(
                r"^(?:(?:public|private|protected|internal",
                r"|open|abstract|sealed|data|enum|inner|annotation",
                r"|value|final)\s+)*(class|interface|object)\s+(\w+)"
            ),
            Block::Braces,
            kind_and_name,
        ),
        Rule::new(r"^companion\s+object\b", Block::Braces, |_, _| {
            Some("companion object".to_string())
        }),
        Rule::new(
            concat!(
                r"^((?:(?:public|private|protected|internal",
                r"|open|override|abstract|final|suspend|inline",
                r"|operator|infix|tailrec|external)\s+)*)fun\s+",
                r"(?:<[^>]*>\s*)?(?:[\w.<>]+\.)?(\w+)\s*\("
            ),
            Block::Braces,
            |c, s| {
                let suspending = has_word(group(c, 1), "suspend");
                Some(function(group(c, 2), suspending, &s.params))
            },
        )
        .with_params(),
        Rule::new(r"^(for|while)\s*\(", Block::Braces, parenthesized_loop)
            .with_params()
            .min_lines(MIN_LOOP_LINES),
    ],
});
