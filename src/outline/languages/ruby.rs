//! Ruby outline rules.

use std::sync::LazyLock;

use super::{Language, Rule, group, kind_and_name};
use crate::outline::blocks::Block;
use crate::outline::lexer::Syntax;

pub static LANGUAGE: LazyLock<Language> = LazyLock::new(|| Language {
    syntax: Syntax::HASH,
    statements_only: false,
    rules: vec![
        Rule::new(r"^(class|module)\s+([\w:]+)", Block::Ruby, kind_and_name),
        Rule::new(
            r"^def\s+((?:self\.)?\w+[?!=]?)\s*(\(.*?\))?",
            Block::Ruby,
            |c, _| Some(format!("fn {}{}", group(c, 1), group(c, 2))),
        ),
        Rule::new(
            r#"^(?:RSpec\.)?(?:describe|context)\s+['"]?(.*?)['"]?\s+do\b"#,
            Block::Ruby,
            |c, _| Some(format!("describe {}", group(c, 1))),
        ),
        Rule::new(r#"^it\s+['"](.*?)['"]\s+do\b"#, Block::Ruby, |c, _| {
            Some(format!("test {}", group(c, 1)))
        }),
    ],
});
