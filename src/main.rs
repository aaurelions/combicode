//! Combicode packs a codebase into one LLM-friendly text file with a code map and exact
//! line references, and restores files from such a document.

mod cli;
mod commands;
mod document;
mod fsx;
mod outline;
mod project;
mod terminal;

use std::process::ExitCode;

use crate::cli::{Cli, Command};
use crate::commands::{pack, restore};

fn main() -> ExitCode {
    let cli = Cli::from_args();
    let result = match &cli.command {
        Some(Command::Restore(args)) => restore::run(args),
        None => pack::run(&cli.pack),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("combicode: error: {error:#}");
            ExitCode::FAILURE
        }
    }
}
