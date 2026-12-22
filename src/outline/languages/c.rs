//! C and C++ outline rules.

use std::sync::LazyLock;

use regex::Regex;

use super::{Language, MIN_LOOP_LINES, Rule, function, group, kind_and_name, parenthesized_loop};
use crate::outline::blocks::Block;
use crate::outline::lexer::Syntax;

static FUNCTION_TAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^\s*(?:const\s*)?(?:noexcept\s*)?(?:override\s*)?",
        r"(?:final\s*)?(?:->\s*[^{;]+)?(?::.*)?(?:\{.*)?$"
    ))
    .expect("valid regex")
});

const NOT_FUNCTIONS: &[&str] = &[
    "if", "for", "while", "switch", "return", "sizeof", "else", "do", "case", "delete", "new",
];

pub static LANGUAGE: LazyLock<Language> = LazyLock::new(|| Language {
    syntax: Syntax::C_LIKE,
    statements_only: false,
    rules: vec![
        Rule::new(
            concat!(
                r"^(?:template\s*<.*>\s*)?(?:typedef\s+)?(class",
                r"|struct|union|enum(?:\s+class)?|namespace)\s+",
                r"(\w+)[^;]*$"
            ),
            Block::Braces,
            kind_and_name,
        ),
        Rule::new(r"^(for|while)\s*\(", Block::Braces, parenthesized_loop)
            .with_params()
            .min_lines(MIN_LOOP_LINES),
        Rule::new(
            r"^(?:template\s*<.*>\s*)?(?:[\w:<>,]+[\s*&]+)+(~?[\w:]+)\s*\(",
            Block::Braces,
            |c, s| {
                let name = group(c, 1);
                (!NOT_FUNCTIONS.contains(&name) && FUNCTION_TAIL.is_match(&s.after))
                    .then(|| function(name, false, &s.params))
            },
        )
        .with_params(),
    ],
});
