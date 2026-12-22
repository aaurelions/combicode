//! C# outline rules.

use std::sync::LazyLock;

use regex::Regex;

use super::{
    Language, MIN_LOOP_LINES, Rule, function, group, has_word, kind_and_name, parenthesized_loop,
};
use crate::outline::blocks::Block;
use crate::outline::lexer::Syntax;

static METHOD_TAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?::\s*(?:base|this)\s*\(.*\)\s*)?(?:where\b[^{;]*)?(?:\{.*|=>.*)?$")
        .expect("valid regex")
});

const NOT_METHODS: &[&str] = &[
    "if", "for", "foreach", "while", "switch", "catch", "using", "lock", "return", "new", "nameof",
    "typeof", "sizeof", "fixed", "else", "await", "throw",
];

pub static LANGUAGE: LazyLock<Language> = LazyLock::new(|| Language {
    syntax: Syntax::C_LIKE,
    statements_only: false,
    rules: vec![
        Rule::new(
            concat!(
                r"^(?:\[.*\]\s*)?(?:(?:public|private|protected",
                r"|internal|static|abstract|sealed|partial",
                r"|readonly|ref|unsafe|file)\s+)*(class|struct",
                r"|interface|enum|record(?:\s+struct|\s+class)?",
                r"|namespace)\s+([\w.]+)"
            ),
            Block::Braces,
            kind_and_name,
        ),
        Rule::new(
            r"^(for|foreach|while)\s*\(",
            Block::Braces,
            parenthesized_loop,
        )
        .with_params()
        .min_lines(MIN_LOOP_LINES),
        Rule::new(
            concat!(
                r"^((?:(?:public|private|protected|internal",
                r"|static|virtual|override|abstract|sealed",
                r"|async|extern|unsafe|new|partial|readonly)\s+)*)",
                r"(?:[\w<>\[\],.?]+\s+)?(\w+)\s*(?:<[^>]*>)?\s*\("
            ),
            Block::Braces,
            |c, s| {
                let name = group(c, 2);
                if NOT_METHODS.contains(&name) || !METHOD_TAIL.is_match(&s.after) {
                    return None;
                }
                let asynchronous = has_word(group(c, 1), "async");
                Some(function(name, asynchronous, &s.params))
            },
        )
        .with_params(),
    ],
});
