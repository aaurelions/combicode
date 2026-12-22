//! Packing a project into a document.

use std::fs;
use std::process::{Command, Stdio};

use tempfile::TempDir;

use crate::support::{assert_line_references, combicode, ok, project, write};

#[test]
fn line_references_match_the_document() {
    let dir = project();
    let document = ok(dir.path(), &[]);
    assert!(document.starts_with("You are given the source code of the project"));
    assert_line_references(&document, dir.path());

    let without_prompt = ok(dir.path(), &["--no-prompt", "--no-size"]);
    assert!(without_prompt.starts_with("<code_map>\n"));
    assert_line_references(&without_prompt, dir.path());

    let prompt_dir = TempDir::new().unwrap();
    let prompt_file = prompt_dir.path().join("prompt.txt");
    fs::write(&prompt_file, "Line one\nLine two\n\nLine four").unwrap();
    let custom = ok(
        dir.path(),
        &["--prompt-file", prompt_file.to_str().unwrap()],
    );
    assert!(custom.starts_with("Line one\nLine two\n\nLine four\n\n<code_map>\n"));
    assert_line_references(&custom, dir.path());
}

#[test]
fn section_flags() {
    let dir = project();
    let only_map = ok(dir.path(), &["--only-map"]);
    assert!(only_map.starts_with("<code_map>\n") && only_map.ends_with("</code_map>\n"));
    assert!(
        !only_map.contains("ML:"),
        "ML is meaningless without code: {only_map}"
    );
    assert!(only_map.contains("app.py [OL: 1-12 | 158B]"));
    assert!(only_map.contains("fn run(self, fast: bool = False) -> int [OL: 8-12 |"));

    let no_size = ok(dir.path(), &["--only-map", "--no-size"]);
    assert!(no_size.contains("app.py [OL: 1-12]\n"));

    let bare = ok(dir.path(), &["--only-map", "--no-tags"]);
    assert_eq!(
        bare,
        only_map
            .strip_prefix("<code_map>\n")
            .and_then(|m| m.strip_suffix("</code_map>\n"))
            .unwrap()
    );
    assert_eq!(
        ok(
            dir.path(),
            &["--no-prompt", "--no-code", "--no-tags", "--stdout"]
        ),
        bare
    );

    let no_outline = ok(dir.path(), &["--only-map", "--no-outline"]);
    assert!(!no_outline.contains("class App"));

    let no_code = ok(dir.path(), &["--no-code"]);
    assert!(no_code.starts_with("You are given") && no_code.ends_with("</code_map>\n"));
    assert!(no_code.contains("File contents are not included."));
    assert_eq!(ok(dir.path(), &["--no-prompt", "--no-code"]), only_map);

    let no_map = ok(dir.path(), &["--no-map"]);
    assert!(!no_map.contains("<code_map>") && no_map.contains("\n<code>\n"));
    assert!(!no_map.contains("ML ranges"));

    let code_only = ok(dir.path(), &["--no-prompt", "--no-map"]);
    assert!(code_only.starts_with("<code>\n<file path=\"README.md\" bytes=\"19\">\n"));

    let docs = ok(dir.path(), &["--prompt", "docs"]);
    assert!(docs.starts_with("You are given the documentation of the project"));

    for args in [
        &["--no-prompt", "--no-map", "--no-code"][..],
        &["--only-map", "--no-map"],
        &["--only-map", "--prompt", "docs"],
        &["--no-prompt", "--prompt-file", "x"],
        &["--no-tags"],
        &["--no-code", "--no-tags"],
        &["--no-prompt", "--no-tags"],
        &["--stdout", "-o", "x.txt"],
        &["--not-an-option"],
    ] {
        assert_eq!(
            combicode(dir.path(), args).status.code(),
            Some(2),
            "{args:?} should be rejected as invalid options"
        );
    }
}

#[test]
fn include_exclude_and_omit_content() {
    let dir = project();
    write(dir.path(), "hello/a.txt", "a\n");
    write(dir.path(), "deep/world/b.txt", "b\n");
    write(dir.path(), "x/my.txt", "m\n");
    write(dir.path(), "other.txt", "o\n");
    let map = ok(
        dir.path(),
        &["--only-map", "--include", "hello,world,my.txt"],
    );
    for expected in ["a.txt", "b.txt", "my.txt"] {
        assert!(map.contains(expected), "{expected} missing from {map}");
    }
    assert!(!map.contains("other.txt") && !map.contains("app.py"));

    let map = ok(dir.path(), &["--only-map", "-i", "*.py", "-i", "*.ts"]);
    assert!(map.contains("app.py") && map.contains("util.ts") && !map.contains("README.md"));

    let map = ok(dir.path(), &["--only-map", "-e", "src/,*.md"]);
    assert!(!map.contains("src/") && !map.contains("README.md") && map.contains("other.txt"));

    let document = ok(dir.path(), &["--omit-content", "*.ts", "--no-prompt"]);
    assert!(document.contains("util.ts [content omitted | 143B]"));
    assert!(document.contains("<file path=\"src/util.ts\" omitted=\"true\" />\n"));
    assert!(!document.contains("export class Box"));
    assert_line_references(&document, dir.path());
}

#[test]
fn ignore_rules() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(root, "main.py", "pass\n");
    write(root, ".gitignore", "*.tmp\n");
    write(root, "nested/.gitignore", "!keep.tmp\n");
    write(root, "nested/keep.tmp", "keep\n");
    write(root, "nested/drop.tmp", "drop\n");
    write(root, ".combicodeignore", "secret/\n");
    write(root, "secret/key.txt", "k\n");
    for path in [
        "node_modules/dep.js",
        ".venv/dep.py",
        "dist/bundle.js",
        ".env",
        "Cargo.lock",
    ] {
        write(root, path, "excluded\n");
    }
    write(root, ".env.example", "KEY=\n");
    write(
        root,
        ".gitmodules",
        "[submodule \"lib\"]\n\tpath = vendor/lib\n",
    );
    write(root, "vendor/lib/code.c", "int x;\n");
    fs::write(root.join("image.dat"), b"\x89PNG\x00\x00binary").unwrap();
    fs::write(root.join("latin1.txt"), b"caf\xe9\n").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("main.py", root.join("alias.py")).unwrap();

    let output = combicode(root, &["--only-map", "--no-size"]);
    assert!(output.status.success());
    let map = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    for expected in [
        "main.py",
        "keep.tmp",
        ".env.example",
        ".gitignore",
        ".gitmodules",
    ] {
        assert!(map.contains(expected), "{expected} missing from {map}");
    }
    for unexpected in [
        "drop.tmp",
        "key.txt",
        "dep.js",
        "dep.py",
        "bundle.js",
        "Cargo.lock",
        "code.c",
        "image.dat",
        "latin1.txt",
        "alias.py",
    ] {
        assert!(
            !map.contains(unexpected),
            "{unexpected} should be excluded from {map}"
        );
    }
    assert!(map.contains("├── .env.example"), "{map}");
    assert!(!map.contains(" .env [") && !map.contains("── .env\n"));
    assert!(
        stderr.contains("warning: skipping latin1.txt: not valid UTF-8"),
        "{stderr}"
    );
    assert!(
        stderr.contains("  Skipped  1 binary, 1 not UTF-8\n"),
        "{stderr}"
    );

    let map = ok(root, &["--only-map", "--no-gitignore"]);
    assert!(map.contains("drop.tmp") && !map.contains("key.txt") && !map.contains("dep.js"));
}

#[test]
fn output_file_and_redirect_are_not_packed() {
    let dir = project();
    let root = dir.path();
    let output = combicode(root, &["-o", "out/context.txt"]);
    assert!(output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.starts_with("✓ Packed 6 files into out/context.txt\n  Source   "),
        "{stderr}"
    );
    assert!(stderr.contains("\n  Output   "), "{stderr}");
    assert!(
        !stderr.contains('\x1b'),
        "no color when stderr is not a terminal"
    );
    let first = fs::read_to_string(root.join("out/context.txt")).unwrap();
    ok(root, &["-o", "out/context.txt"]);
    assert_eq!(
        fs::read_to_string(root.join("out/context.txt")).unwrap(),
        first
    );

    // Shell redirection: stdout is the file being written.
    let redirect = fs::File::create(root.join("redirect.txt")).unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_combicode"))
        .current_dir(root)
        .stdout(redirect)
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
    let redirected = fs::read_to_string(root.join("redirect.txt")).unwrap();
    assert!(!redirected.contains("redirect.txt"));
    assert!(
        !redirected.contains("context.txt"),
        "previous outputs are skipped"
    );
    assert_eq!(redirected, first);
}

#[test]
fn errors_are_reported() {
    let dir = TempDir::new().unwrap();
    let output = combicode(dir.path(), &[]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("no files to pack"));
    let output = combicode(dir.path(), &["missing-dir"]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("is not a directory"));
    let version = ok(dir.path(), &["--version"]);
    assert_eq!(
        version,
        format!("combicode {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn patterns_are_relative_to_the_project() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "app/app/inner.txt", "i\n");
    write(dir.path(), "app/outer.txt", "o\n");
    let map = ok(dir.path(), &["app", "--only-map", "-i", "/app/"]);
    assert!(
        map.contains("inner.txt") && !map.contains("outer.txt"),
        "{map}"
    );
    let map = ok(dir.path(), &["app", "--only-map", "-e", "/app/"]);
    assert!(
        !map.contains("inner.txt") && map.contains("outer.txt"),
        "{map}"
    );
}

#[test]
fn exclude_can_reinclude_defaults() {
    let dir = project();
    write(dir.path(), "Cargo.lock", "lock\n");
    assert!(!ok(dir.path(), &["--only-map"]).contains("Cargo.lock"));
    assert!(ok(dir.path(), &["--only-map", "-e", "!Cargo.lock"]).contains("Cargo.lock"));
}
