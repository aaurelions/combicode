//! The packed document: prompt, code map and code, with exact line references.

pub mod archive;
mod attribute;
mod map;
pub mod path;
pub mod prompt;

pub use map::MapStyle;

use archive::CodeSection;
use map::CodeMap;

use crate::project::SourceFile;

/// The sections of a document.
pub struct Sections {
    pub prompt: Option<String>,
    pub map: Option<MapStyle>,
    pub code: bool,
}

/// Render the document for `files`, which are sorted in map order.
pub fn render(project: &str, files: &[SourceFile], sections: &Sections) -> String {
    let mut out = String::new();
    if let Some(prompt) = &sections.prompt {
        out.push_str(prompt);
        if !prompt.ends_with('\n') {
            out.push('\n');
        }
    }

    let code = sections.code.then(|| CodeSection::render(files));
    if let Some(style) = sections.map {
        start_section(&mut out);
        let map = CodeMap::new(project, files, style);
        let content_starts = code.as_ref().map(|code| {
            // The code section follows the map and a blank line.
            let lines_before = line_count(&out) + map.line_count() + 1;
            code.content_starts
                .iter()
                .map(|start| lines_before + start)
                .collect::<Vec<_>>()
        });
        out.push_str(&map.render(content_starts.as_deref()));
    }
    if let Some(code) = code {
        start_section(&mut out);
        out.push_str(&code.text);
    }
    out
}

/// Number of lines in text that ends with a newline.
pub fn line_count(text: &str) -> usize {
    text.matches('\n').count()
}

/// Whether `text` looks like a document written by Combicode.
pub fn is_document(text: &str) -> bool {
    let has_section = |start: &str, close: &str| {
        text.match_indices(start)
            .any(|(at, _)| at == 0 || text[..at].ends_with('\n'))
            && text.ends_with(&format!("\n{close}\n"))
    };
    has_section(&format!("{}\n<file path=\"", archive::OPEN), archive::CLOSE)
        || has_section(&format!("{}\n", map::OPEN), map::CLOSE)
}

/// Separate a section from the one before it with a blank line.
fn start_section(out: &mut String) {
    if !out.is_empty() {
        out.push('\n');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: MapStyle = MapStyle {
        outline: true,
        sizes: true,
        tags: true,
    };

    fn file(path: &str, content: Option<&str>) -> SourceFile {
        SourceFile {
            path: path.to_string(),
            bytes: content.map_or(2048, str::len),
            content: content.map(str::to_string),
        }
    }

    fn all_sections() -> Sections {
        Sections {
            prompt: Some("Prompt line one.\nPrompt line two.".to_string()),
            map: Some(ALL),
            code: true,
        }
    }

    #[test]
    fn renders_the_expected_document() {
        let files = vec![
            file("src/lib.rs", Some("pub fn a() {\n    1;\n}\n")),
            file("src/empty.txt", Some("")),
            file("data.json", None),
            file("README.md", Some("# Title")),
        ];
        let mut sorted = files;
        sorted.sort_by(|a, b| a.path.split('/').cmp(b.path.split('/')));
        let doc = render("demo", &sorted, &all_sections());
        let expected = "\
Prompt line one.
Prompt line two.

<code_map>
demo/
├── README.md [OL: 1-1 | ML: 16-16 | 7B]
├── data.json [content omitted | 2KB]
└── src/
    ├── empty.txt [empty]
    └── lib.rs [OL: 1-3 | ML: 25-27 | 22B]
        └── fn a() [OL: 1-3 | ML: 25-27 | 22B]
</code_map>

<code>
<file path=\"README.md\" bytes=\"7\">
# Title
</file>

<file path=\"data.json\" omitted=\"true\" />

<file path=\"src/empty.txt\" bytes=\"0\">
</file>

<file path=\"src/lib.rs\" bytes=\"22\">
pub fn a() {
    1;
}
</file>
</code>
";
        assert_eq!(doc, expected);
    }

    #[test]
    fn sections_can_be_disabled() {
        let files = vec![file("a.py", Some("def f():\n    pass\n"))];
        let only_map = Sections {
            prompt: None,
            map: Some(MapStyle {
                sizes: false,
                ..ALL
            }),
            code: false,
        };
        assert_eq!(
            render("p", &files, &only_map),
            "<code_map>\np/\n└── a.py [OL: 1-2]\n    └── fn f() [OL: 1-2]\n</code_map>\n"
        );
        let untagged = Sections {
            map: Some(MapStyle {
                sizes: false,
                tags: false,
                ..ALL
            }),
            ..only_map
        };
        assert_eq!(
            render("p", &files, &untagged),
            "p/\n└── a.py [OL: 1-2]\n    └── fn f() [OL: 1-2]\n"
        );
        let only_code = Sections {
            prompt: None,
            map: None,
            ..all_sections()
        };
        assert_eq!(
            render("p", &files, &only_code),
            "<code>\n<file path=\"a.py\" bytes=\"18\">\ndef f():\n    pass\n</file>\n</code>\n"
        );
    }

    #[test]
    fn detects_documents() {
        for text in [
            "prompt\n\n<code>\n<file path=\"a\" bytes=\"0\">\n</file>\n</code>\n",
            "<code_map>\nx/\n</code_map>\n",
        ] {
            assert!(is_document(text), "{text}");
        }
        for text in [
            "<code>\nnot a document\n",
            "<file path=\"x\" bytes=\"1\">\n</file>\n</code>\n",
        ] {
            assert!(!is_document(text), "{text}");
        }
    }
}
