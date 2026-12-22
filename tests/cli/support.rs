//! Running the binary and checking its output.

use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use regex::Regex;
use tempfile::TempDir;

pub fn combicode(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_combicode"))
        .current_dir(dir)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("run combicode")
}

pub fn ok(dir: &Path, args: &[&str]) -> String {
    let output = combicode(dir, args);
    assert!(
        output.status.success(),
        "combicode {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("stdout is UTF-8")
}

pub fn write(dir: &Path, path: &str, content: &str) {
    let path = dir.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

pub fn project() -> TempDir {
    let dir = TempDir::new().unwrap();
    write(
        dir.path(),
        "src/app.py",
        "import os\n\n\nclass App:\n    def __init__(self):\n        self.items = []\n\n    def run(\n        self,\n        fast: bool = False,\n    ) -> int:\n        return 0\n",
    );
    write(
        dir.path(),
        "src/util.ts",
        "export function add(a: number, b: number): number {\n  return a + b;\n}\n\nexport class Box {\n  constructor(value) {\n    this.value = value;\n  }\n}\n",
    );
    write(dir.path(), "src/windows.txt", "alpha\r\nbeta\r\n");
    write(
        dir.path(),
        "src/no-newline.rs",
        "fn main() {\n    println!(\"hi\");\n}",
    );
    write(dir.path(), "empty.md", "");
    write(dir.path(), "README.md", "# Demo\n\nSome text.\n");
    dir
}

/// Every file and symbol ML range must point at exactly the lines it describes.
pub fn assert_line_references(document: &str, root: &Path) {
    let lines: Vec<&str> = document.split('\n').collect();
    let entry =
        Regex::new(r"^([│ ]*)(?:├── |└── )(.+?) \[OL: (\d+)-(\d+) \| ML: (\d+)-(\d+)").unwrap();
    let mut stack: Vec<(usize, String)> = Vec::new();
    let mut checked = 0;
    let map_end = lines.iter().position(|l| *l == "</code_map>").unwrap();
    let map_start = lines.iter().position(|l| *l == "<code_map>").unwrap();
    let mut current_file: Option<String> = None;
    for line in &lines[map_start + 2..map_end] {
        let depth = line.chars().take_while(|c| matches!(c, '│' | ' ')).count() / 4;
        stack.truncate(depth);
        let name = line
            .trim_start_matches(['│', ' '])
            .trim_start_matches("├── ")
            .trim_start_matches("└── ");
        let name = name.split(" [").next().unwrap().to_string();
        let Some(c) = entry.captures(line) else {
            stack.push((depth, name.trim_end_matches('/').to_string()));
            continue;
        };
        let (ol_start, ol_end): (usize, usize) = (c[3].parse().unwrap(), c[4].parse().unwrap());
        let (ml_start, ml_end): (usize, usize) = (c[5].parse().unwrap(), c[6].parse().unwrap());
        assert_eq!(
            ol_end - ol_start,
            ml_end - ml_start,
            "range sizes differ: {line}"
        );
        let path = stack
            .iter()
            .map(|(_, n)| n.as_str())
            .chain([name.as_str()])
            .collect::<Vec<_>>()
            .join("/");
        let source_path = if root.join(&path).is_file() {
            current_file = Some(path.clone());
            path.clone()
        } else {
            current_file.clone().expect("symbol belongs to a file")
        };
        let source = fs::read_to_string(root.join(&source_path)).unwrap();
        let source_lines: Vec<&str> = source.split('\n').collect();
        for (offset, ml) in (ml_start..=ml_end).enumerate() {
            assert_eq!(
                lines[ml - 1],
                source_lines[ol_start - 1 + offset],
                "ML {ml} of {line:?} does not match {source_path} line {}",
                ol_start + offset
            );
        }
        if source_path == path {
            assert_eq!(
                lines[ml_start - 2],
                format!("<file path=\"{path}\" bytes=\"{}\">", source.len())
            );
        }
        stack.push((depth, name));
        checked += 1;
    }
    assert!(checked >= 8, "only {checked} entries checked");
}
