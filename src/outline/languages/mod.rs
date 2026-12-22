//! Per-language outline rules. Patterns match a trimmed line; the first matching rule wins.

mod c;
mod csharp;
mod go;
mod java;
mod javascript;
mod kotlin;
mod lua;
mod perl;
mod php;
mod python;
mod ruby;
mod rust;
mod scala;
mod shell;
mod swift;

use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::blocks::Block;
use super::lexer::Syntax;
use super::signature::Signature;

/// Loops shorter than this are not worth listing in the map.
const MIN_LOOP_LINES: usize = 6;

pub struct Language {
    pub syntax: Syntax,
    /// Only match rules on lines that start a statement (Python).
    pub statements_only: bool,
    pub rules: Vec<Rule>,
}

/// Builds a symbol's label, or rejects a match that is not a symbol after all.
type Label = fn(&Captures, &Signature) -> Option<String>;

pub struct Rule {
    pub pattern: Regex,
    pub block: Block,
    /// Minimum number of lines for the symbol to be reported (used to skip short loops).
    pub min_lines: usize,
    /// The pattern ends just after `(`; collect the balanced parameter list.
    pub params: bool,
    pub label: Label,
}

impl Rule {
    fn new(pattern: &str, block: Block, label: Label) -> Self {
        Self {
            pattern: Regex::new(pattern)
                .unwrap_or_else(|error| panic!("invalid pattern {pattern}: {error}")),
            block,
            min_lines: 1,
            params: false,
            label,
        }
    }

    /// The pattern ends with `\(`; collect the parameter list that follows.
    fn with_params(mut self) -> Self {
        self.params = true;
        self
    }

    fn min_lines(mut self, lines: usize) -> Self {
        self.min_lines = lines;
        self
    }
}

/// The outline rules for a lowercase file extension.
pub fn for_extension(extension: &str) -> Option<&'static Language> {
    let language: &LazyLock<Language> = match extension {
        "py" | "pyi" => &python::LANGUAGE,
        "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "mts" | "cts" => &javascript::LANGUAGE,
        "go" => &go::LANGUAGE,
        "rs" => &rust::LANGUAGE,
        "java" => &java::LANGUAGE,
        "c" | "h" | "cc" | "cpp" | "cxx" | "hh" | "hpp" | "hxx" => &c::LANGUAGE,
        "cs" => &csharp::LANGUAGE,
        "php" => &php::LANGUAGE,
        "rb" => &ruby::LANGUAGE,
        "swift" => &swift::LANGUAGE,
        "kt" | "kts" => &kotlin::LANGUAGE,
        "scala" | "sc" => &scala::LANGUAGE,
        "lua" => &lua::LANGUAGE,
        "pl" | "pm" => &perl::LANGUAGE,
        "sh" | "bash" | "zsh" => &shell::LANGUAGE,
        _ => return None,
    };
    Some(language)
}

fn group<'a>(captures: &'a Captures, index: usize) -> &'a str {
    captures.get(index).map_or("", |m| m.as_str())
}

/// Whether `word` is one of the whitespace-separated words of `text`, e.g. a modifier.
fn has_word(text: &str, word: &str) -> bool {
    text.split_whitespace().any(|w| w == word)
}

/// `[async ]fn name(params)`.
fn function(name: &str, asynchronous: bool, params: &str) -> String {
    let prefix = if asynchronous { "async fn" } else { "fn" };
    format!("{prefix} {name}({params})")
}

/// A loop label such as `for x in items`, without a trailing `{`.
fn loop_label(keyword: &str, rest: &str) -> String {
    let rest = rest.trim().trim_end_matches('{').trim_end();
    if rest.is_empty() {
        keyword.to_string()
    } else {
        format!("{keyword} {rest}")
    }
}

/// Label for patterns that capture a declaration keyword and a name.
fn kind_and_name(c: &Captures, _: &Signature) -> Option<String> {
    Some(format!("{} {}", group(c, 1), group(c, 2)))
}

/// Label for patterns that capture a loop keyword followed by a parenthesized header.
fn parenthesized_loop(c: &Captures, s: &Signature) -> Option<String> {
    Some(format!("{} ({})", group(c, 1), s.params))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_compiles() {
        for extension in [
            "py", "js", "go", "rs", "java", "c", "cs", "php", "rb", "swift", "kt", "scala", "lua",
            "pl", "sh",
        ] {
            let language = for_extension(extension).expect("known extension");
            assert!(!language.rules.is_empty(), "{extension} has no rules");
        }
    }
}
