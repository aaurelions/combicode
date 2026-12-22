//! Java outline rules.

use std::sync::LazyLock;

use regex::Regex;

use super::{Language, MIN_LOOP_LINES, Rule, function, group, kind_and_name, parenthesized_loop};
use crate::outline::blocks::Block;
use crate::outline::lexer::Syntax;

static METHOD_TAIL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(?:throws\b[^{;]*)?(?:\{.*)?$").expect("valid regex"));
const NOT_METHODS: &[&str] = &[
    "if",
    "for",
    "while",
    "switch",
    "catch",
    "return",
    "new",
    "else",
    "synchronized",
    "try",
    "this",
    "super",
    "throw",
];

pub static LANGUAGE: LazyLock<Language> = LazyLock::new(|| Language {
    syntax: Syntax::C_LIKE,
    statements_only: false,
    rules: vec![
        Rule::new(
            concat!(
                r"^(?:@\w+\s+)*(?:(?:public|private|protected",
                r"|static|abstract|final|sealed|non-sealed",
                r"|strictfp)\s+)*(class|interface|enum|record",
                r"|@interface)\s+(\w+)"
            ),
            Block::Braces,
            kind_and_name,
        ),
        Rule::new(r"^(for|while)\s*\(", Block::Braces, parenthesized_loop)
            .with_params()
            .min_lines(MIN_LOOP_LINES),
        Rule::new(
            concat!(
                r"^(?:@\w+\s+)*(?:(?:public|private|protected",
                r"|static|abstract|final|synchronized|native",
                r"|default|strictfp)\s+)*(?:<[^>]+>\s+)?(?:[\w<>\[\],.?]+",
                r"(?:\s*<[^>]*>)?\s+)?(\w+)\s*\("
            ),
            Block::Braces,
            |c, s| {
                let name = group(c, 1);
                (!NOT_METHODS.contains(&name) && METHOD_TAIL.is_match(&s.after))
                    .then(|| function(name, false, &s.params))
            },
        )
        .with_params(),
    ],
});
