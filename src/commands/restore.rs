//! The `restore` command: recreate files from a Combicode document.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::cli::{RestoreArgs, Stream};
use crate::document::archive::{self, Record};
use crate::document::path::PortablePath;
use crate::fsx;
use crate::terminal::report::Report;
use crate::terminal::units::{format_count, format_files, format_size};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Create,
    Replace,
    KeepExisting,
}

impl Action {
    fn status(self, dry_run: bool) -> &'static str {
        match (self, dry_run) {
            (Self::Create, false) => "created",
            (Self::Create, true) => "would create",
            (Self::Replace, false) => "replaced",
            (Self::Replace, true) => "would replace",
            (Self::KeepExisting, _) => "exists, kept (use --force to replace)",
        }
    }
}

/// What to do with one file of the document.
struct Step<'a> {
    path: &'a PortablePath,
    content: &'a [u8],
    action: Action,
}

pub fn run(args: &RestoreArgs) -> Result<()> {
    let data = read_input(&args.input)?;
    let records = archive::parse(&data)
        .with_context(|| format!("{} is not a valid Combicode document", args.input))?;

    let root = &args.output;
    // Plan every file first, so that nothing is written if any of them is rejected.
    let steps = plan(root, &records, args.force)?;
    for step in &steps {
        if !args.dry_run {
            execute(root, step)?;
        }
        if !args.quiet {
            eprintln!("  {}  {}", step.path, step.action.status(args.dry_run));
        }
    }
    if !args.quiet {
        let omitted = records.len() - steps.len();
        summary(root, &steps, omitted, args.dry_run).print();
    }
    Ok(())
}

fn read_input(input: &Stream) -> Result<Vec<u8>> {
    match input {
        Stream::Standard => {
            let mut data = Vec::new();
            io::stdin()
                .read_to_end(&mut data)
                .context("cannot read stdin")?;
            Ok(data)
        }
        Stream::File(path) => {
            fs::read(path).with_context(|| format!("cannot read {}", path.display()))
        }
    }
}

/// Decide what to do with every record that has content.
fn plan<'a>(root: &Path, records: &'a [Record], force: bool) -> Result<Vec<Step<'a>>> {
    reject_symlink(root)?;
    records
        .iter()
        .filter_map(|record| Some((&record.path, record.content.as_deref()?)))
        .map(|(path, content)| {
            let target = target_path(root, path)?;
            let action = match fs::symlink_metadata(&target) {
                Ok(metadata) if metadata.is_dir() => bail!("{} is a directory", target.display()),
                Ok(_) if force => Action::Replace,
                Ok(_) => Action::KeepExisting,
                Err(error) if error.kind() == io::ErrorKind::NotFound => Action::Create,
                Err(error) => {
                    return Err(error)
                        .with_context(|| format!("cannot inspect {}", target.display()));
                }
            };
            Ok(Step {
                path,
                content,
                action,
            })
        })
        .collect()
}

fn execute(root: &Path, step: &Step) -> Result<()> {
    let write = match step.action {
        Action::Create => fsx::write_new,
        Action::Replace => fsx::write_atomic,
        Action::KeepExisting => return Ok(()),
    };
    // Resolved again, because directories may have been replaced since planning.
    let target = target_path(root, step.path)?;
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("cannot create {}", parent.display()))?;
    }
    write(&target, step.content).with_context(|| format!("cannot write {}", target.display()))
}

/// Resolve `path` under `root`, refusing to follow symlinks below `root`.
fn target_path(root: &Path, path: &PortablePath) -> Result<PathBuf> {
    let mut target = root.to_path_buf();
    for name in path.components() {
        target.push(name);
        reject_symlink(&target)?;
    }
    Ok(target)
}

fn reject_symlink(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_symlink() => {
            bail!("refusing to write through the symlink {}", path.display())
        }
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(error).with_context(|| format!("cannot inspect {}", path.display()))
        }
        _ => Ok(()),
    }
}

fn summary(root: &Path, steps: &[Step], omitted: usize, dry_run: bool) -> Report {
    let (kept, written): (Vec<_>, Vec<_>) = steps
        .iter()
        .partition(|step| step.action == Action::KeepExisting);
    let target = format!("{} into {}", format_files(written.len()), root.display());
    let mut report = if dry_run {
        Report::preview(format!("Dry run: would restore {target}"))
    } else {
        Report::done(format!("Restored {target}"))
    };
    let bytes = written.iter().map(|step| step.content.len()).sum();
    report.row("Size", format_size(bytes));
    if !kept.is_empty() {
        report.row(
            "Kept",
            format!(
                "{} existing (use --force to replace)",
                format_count(kept.len())
            ),
        );
    }
    if omitted > 0 {
        report.row(
            "Omitted",
            format!("{} (no content in the document)", format_files(omitted)),
        );
    }
    report
}
