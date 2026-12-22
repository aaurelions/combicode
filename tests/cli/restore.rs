//! Restoring files from a document.

use std::fs;
use std::process::Command;

use tempfile::TempDir;

use crate::support::{combicode, ok, project, write};

#[test]
fn restore_round_trip() {
    let dir = project();
    let root = dir.path();
    write(
        root,
        "tricky/fences.md",
        "<file path=\"x\" bytes=\"1\">\n</file>\n</code>\n",
    );
    write(
        root,
        "tricky/a space [%] & ü.txt",
        "\u{feff}Привіт 🌍\nline\u{2028}sep\n",
    );
    let work = TempDir::new().unwrap();
    let packed = work.path().join("packed.txt");
    let restored = work.path().join("restored");
    let (packed_arg, restored_arg) = (packed.to_str().unwrap(), restored.to_str().unwrap());
    ok(root, &["-o", packed_arg, "--omit-content", "README.md"]);

    let output = combicode(root, &["restore", packed_arg, "-o", restored_arg, "-n"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success() && stderr.contains("Dry run: would restore 7 files into "),
        "{stderr}"
    );
    assert!(!restored.exists());

    ok(root, &["restore", packed_arg, "-o", restored_arg]);
    for path in [
        "src/app.py",
        "src/util.ts",
        "src/windows.txt",
        "src/no-newline.rs",
        "empty.md",
        "tricky/fences.md",
        "tricky/a space [%] & ü.txt",
    ] {
        assert_eq!(
            fs::read(restored.join(path)).unwrap(),
            fs::read(root.join(path)).unwrap(),
            "{path}"
        );
    }
    assert!(
        !restored.join("README.md").exists(),
        "omitted files are not restored"
    );

    write(&restored, "src/app.py", "changed\n");
    let output = combicode(root, &["restore", packed_arg, "-o", restored_arg]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("exists, kept"));
    assert_eq!(
        fs::read_to_string(restored.join("src/app.py")).unwrap(),
        "changed\n"
    );
    ok(
        root,
        &["restore", packed_arg, "-o", restored_arg, "--force"],
    );
    assert_eq!(
        fs::read(restored.join("src/app.py")).unwrap(),
        fs::read(root.join("src/app.py")).unwrap()
    );

    let packed_stdin = fs::File::open(&packed).unwrap();
    let from_stdin = work.path().join("from-stdin");
    let status = Command::new(env!("CARGO_BIN_EXE_combicode"))
        .args(["restore", "-", "-q", "-o", from_stdin.to_str().unwrap()])
        .stdin(packed_stdin)
        .status()
        .unwrap();
    assert!(status.success() && from_stdin.join("src/app.py").is_file());

    let map = work.path().join("map.txt");
    ok(root, &["--only-map", "-o", map.to_str().unwrap()]);
    let output = combicode(
        root,
        &["restore", map.to_str().unwrap(), "-o", restored_arg],
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("no <code> section"));
}

#[test]
fn restore_rejects_unsafe_paths() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(
        root,
        "evil.txt",
        "<code>\n<file path=\"../escape.txt\" bytes=\"2\">\nx\n</file>\n</code>\n",
    );
    let output = combicode(root, &["restore", "evil.txt", "-o", "out"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unsafe file path"));
    assert!(!root.join("escape.txt").exists());

    #[cfg(unix)]
    {
        let outside = TempDir::new().unwrap();
        fs::create_dir(root.join("out")).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.join("out/link")).unwrap();
        write(
            root,
            "link.txt",
            "<code>\n<file path=\"link/x.txt\" bytes=\"2\">\nx\n</file>\n</code>\n",
        );
        let output = combicode(root, &["restore", "link.txt", "-o", "out"]);
        assert!(!output.status.success());
        assert!(!outside.path().join("x.txt").exists());
    }
}

#[test]
fn restore_ignores_map_tags_in_file_contents() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let content = "Example:\n<code_map>\napp/\n";
    write(root, "in/doc.md", content);
    ok(root, &["in", "--no-prompt", "--no-map", "-o", "packed.txt"]);
    ok(root, &["restore", "packed.txt", "-o", "out"]);
    assert_eq!(
        fs::read_to_string(root.join("out/doc.md")).unwrap(),
        content
    );
}
