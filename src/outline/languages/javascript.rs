//! JavaScript and TypeScript outline rules.

use std::sync::LazyLock;

use regex::Regex;

use super::{
    Language, MIN_LOOP_LINES, Rule, function, group, has_word, kind_and_name, parenthesized_loop,
};
use crate::outline::blocks::Block;
use crate::outline::lexer::Syntax;

static FUNCTION_BODY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(?::[^{=;]+)?(?:=>\s*[{(]|\{)").expect("valid regex"));
static METHOD_BODY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(?::[^{;=]+)?\{").expect("valid regex"));

const NOT_METHODS: &[&str] = &[
    "if", "for", "while", "switch", "catch", "function", "return", "with", "else", "do", "typeof",
    "await", "new", "super", "delete", "void", "yield",
];

pub static LANGUAGE: LazyLock<Language> = LazyLock::new(|| Language {
    syntax: Syntax {
        multiline_backticks: true,
        regex_literals: true,
        ..Syntax::C_LIKE
    },
    statements_only: false,
    rules: vec![
        Rule::new(
            concat!(
                r"^(?:export\s+)?(?:default\s+)?(?:declare\s+)?",
                r"(?:abstract\s+)?(class|interface)\s+([\w$]+)"
            ),
            Block::Braces,
            kind_and_name,
        ),
        Rule::new(
            r"^(?:export\s+)?(?:declare\s+)?(?:const\s+)?(enum|namespace)\s+([\w$.]+)",
            Block::Braces,
            kind_and_name,
        ),
        Rule::new(
            r#"^(?:describe|suite)(?:\.\w+)?\s*\(\s*(['"`])(.*?)['"`]"#,
            Block::Braces,
            |c, _| Some(format!("describe {}", group(c, 2))),
        ),
        Rule::new(
            r#"^(?:it|test)(?:\.\w+)?\s*\(\s*(['"`])(.*?)['"`]"#,
            Block::Braces,
            |c, _| Some(format!("test {}", group(c, 2))),
        ),
        Rule::new(
            concat!(
                r"^(?:export\s+)?(?:default\s+)?(?:declare\s+)?",
                r"(async\s+)?function\s*\*?\s*([\w$]+)\s*(?:<[^>]*>)?\s*\("
            ),
            Block::Braces,
            |c, s| Some(function(group(c, 2), c.get(1).is_some(), &s.params)),
        )
        .with_params(),
        Rule::new(
            concat!(
                r"^(?:export\s+)?(?:const|let|var)\s+([\w$]+)\s*",
                r"(?::[^=]+)?=\s*(async\s+)?(?:function\b\s*\*?\s*[\w$]*\s*)?",
                r"(?:<[^>]*>\s*)?\("
            ),
            Block::Braces,
            |c, s| {
                FUNCTION_BODY
                    .is_match(&s.after)
                    .then(|| function(group(c, 1), c.get(2).is_some(), &s.params))
            },
        )
        .with_params(),
        Rule::new(
            concat!(
                r"^(?:export\s+)?(?:const|let|var)\s+([\w$]+)\s*=\s*",
                r"(async\s+)?([\w$]+)\s*=>\s*[{(]"
            ),
            Block::Braces,
            |c, _| Some(function(group(c, 1), c.get(2).is_some(), group(c, 3))),
        ),
        Rule::new(
            r"^(for|while)\s*(?:await\s*)?\(",
            Block::Braces,
            parenthesized_loop,
        )
        .with_params()
        .min_lines(MIN_LOOP_LINES),
        Rule::new(
            concat!(
                r"^((?:(?:public|private|protected|static|readonly",
                r"|override|abstract|async|get|set|declare)\s+)*)\*?\s*",
                r"(#?[\w$]+)\s*(?:<[^>]*>)?\s*\("
            ),
            Block::Braces,
            |c, s| {
                let name = group(c, 2);
                if NOT_METHODS.contains(&name) || !METHOD_BODY.is_match(&s.after) {
                    return None;
                }
                let asynchronous = has_word(group(c, 1), "async");
                Some(function(name, asynchronous, &s.params))
            },
        )
        .with_params(),
    ],
});
