//! The default command: pack a project into one document.

use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use same_file::Handle;

use crate::cli::{DEFAULT_DOCUMENT, PackArgs, Stream};
use crate::document::prompt::{self, Contents};
use crate::document::{self, Sections};
use crate::fsx;
use crate::project::{self, Collection, Selection, SourceFile};
use crate::terminal::report::Report;
use crate::terminal::units::{format_count, format_files, format_size};

/// A rough average for source code across common LLM tokenizers.
const BYTES_PER_TOKEN: usize = 4;

pub fn run(args: &PackArgs) -> Result<()> {
    let root = &args.path;
    ensure!(root.is_dir(), "{} is not a directory", root.display());
    let output = choose_output(args);

    let collection = project::collect(&Selection {
        root,
        include: &args.include,
        exclude: &args.exclude,
        omit_content: &args.omit_content,
        gitignore: !args.no_gitignore,
        output: output_handle(&output),
    })?;
    if !args.quiet {
        for warning in &collection.warnings {
            eprintln!("combicode: warning: {warning}");
        }
    }
    ensure!(
        !collection.files.is_empty(),
        "no files to pack in {}; check the path, ignore files and filters",
        root.display()
    );

    let project = project_name(root);
    let sections = Sections {
        prompt: prompt_text(args, &project, &collection.files)?,
        map: args.map_style(),
        code: args.code_enabled(),
    };
    let text = document::render(&project, &collection.files, &sections);
    write_output(&output, &text)?;
    if !args.quiet {
        summary(&collection, &text, &output).print();
    }
    Ok(())
}

/// Without an explicit choice, a document is not dumped into a terminal.
fn choose_output(args: &PackArgs) -> Stream {
    match &args.output {
        Some(output) => output.clone(),
        None if !args.stdout && io::stdout().is_terminal() => {
            Stream::File(PathBuf::from(DEFAULT_DOCUMENT))
        }
        None => Stream::Standard,
    }
}

/// The file this run writes to, if it exists already, so it is not packed into itself.
fn output_handle(output: &Stream) -> Option<Handle> {
    match output {
        Stream::Standard => Handle::stdout().ok(),
        Stream::File(path) => Handle::from_path(path).ok(),
    }
}

fn project_name(root: &Path) -> String {
    fs::canonicalize(root)
        .ok()
        .and_then(|path| Some(path.file_name()?.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "project".to_string())
}

fn prompt_text(args: &PackArgs, project: &str, files: &[SourceFile]) -> Result<Option<String>> {
    if !args.prompt_enabled() {
        return Ok(None);
    }
    if let Some(path) = &args.prompt_file {
        return fs::read_to_string(path)
            .map(Some)
            .with_context(|| format!("cannot read prompt file {}", path.display()));
    }
    let contents = Contents {
        map: args.map_style(),
        code: args.code_enabled(),
        omitted: files.iter().any(|file| file.content.is_none()),
    };
    Ok(Some(prompt::builtin(args.prompt, project, &contents)))
}

fn write_output(output: &Stream, text: &str) -> Result<()> {
    match output {
        Stream::Standard => write_stdout(text.as_bytes()).context("cannot write to stdout"),
        Stream::File(path) => {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .with_context(|| format!("cannot create {}", parent.display()))?;
            }
            fsx::write_atomic(path, text.as_bytes())
                .with_context(|| format!("cannot write {}", path.display()))
        }
    }
}

/// A reader that stops early, such as `head`, is not an error.
fn write_stdout(data: &[u8]) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    match stdout.write_all(data).and_then(|()| stdout.flush()) {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}

fn summary(collection: &Collection, text: &str, output: &Stream) -> Report {
    let files = &collection.files;
    let target = match output {
        Stream::Standard => "stdout".to_string(),
        Stream::File(path) => path.display().to_string(),
    };
    let mut report = Report::done(format!(
        "Packed {} into {target}",
        format_files(files.len())
    ));

    let (included, omitted): (Vec<_>, Vec<_>) =
        files.iter().partition(|file| file.content.is_some());
    let source_bytes = included.iter().map(|file| file.bytes).sum();
    report.row("Source", format_size(source_bytes));
    report.row(
        "Output",
        format!(
            "{} lines · ~{} tokens",
            format_count(document::line_count(text)),
            format_count(text.len().div_ceil(BYTES_PER_TOKEN)),
        ),
    );
    if !omitted.is_empty() {
        report.row(
            "Omitted",
            format!(
                "{} (listed in the map without content)",
                format_files(omitted.len())
            ),
        );
    }
    if !collection.skipped.is_empty() {
        let reasons: Vec<_> = collection
            .skipped
            .iter()
            .map(|(reason, count)| format!("{} {reason}", format_count(*count)))
            .collect();
        report.row("Skipped", reasons.join(", "));
    }
    report
}
