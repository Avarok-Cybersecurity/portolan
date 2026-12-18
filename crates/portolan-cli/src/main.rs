//! The `portolan` binary. Every effect the tool has (reading files, writing files, printing,
//! exiting) happens in this crate; the libraries it drives are pure.

mod cmd_check;
mod cmd_fmt;
mod fs_tree;

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Debug, Parser)]
#[command(
    name = "portolan",
    version,
    about = "Declare ports; check code and profiles against them"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum Format {
    Text,
    Json,
    Sarif,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Check declarations, profiles, coverage and generated files.
    Check {
        /// The project root (the directory holding portolan.toml).
        #[arg(long, default_value = ".")]
        root: PathBuf,
        #[arg(long, value_enum, default_value = "text")]
        format: Format,
        /// The date provisional readiness is judged against (YYYY-MM-DD); today in UTC if absent.
        #[arg(long)]
        today: Option<String>,
    },
    /// Write the generated files (the profile JSON Schema), or with --check report drift.
    Gen {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        #[arg(long)]
        check: bool,
    },
    /// Format .ports files in place (or report which would change, with --check).
    Fmt {
        /// Report files that are not formatted, and exit 1, instead of rewriting them.
        #[arg(long)]
        check: bool,
        /// The .ports files to format.
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Fmt { check, files } => cmd_fmt::run(&files, check),
        Command::Check {
            root,
            format,
            today,
        } => cmd_check::check(root, format, today),
        Command::Gen { root, check } => cmd_check::generate(root, check),
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}
