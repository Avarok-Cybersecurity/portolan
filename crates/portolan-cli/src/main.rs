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
    /// Prove this build detects every diagnostic: an embedded project must check clean, and one
    /// edit of it per code must make that code fire.
    #[arg(long, exclusive = true)]
    self_test: bool,
    #[command(subcommand)]
    command: Option<Command>,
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
    /// Record the current scan findings in the baseline. Counts may only go down unless --grow.
    Baseline {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        /// Allow new entries and higher counts (review the diff: each is a new exception).
        #[arg(long)]
        grow: bool,
        #[arg(long)]
        today: Option<String>,
    },
    /// Write the deployment files rendered from the profiles, or with --check report drift.
    Render {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        #[arg(long)]
        check: bool,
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

fn self_test() -> ExitCode {
    let failures = portolan_selftest::run();
    for f in &failures {
        println!("FAIL {f:?}");
    }
    let total = portolan_syntax::Code::ALL.len();
    println!("self-test: {total} codes, {} failures", failures.len());
    if failures.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn missing_command() -> ExitCode {
    eprintln!("error: a command is required; see `portolan --help`");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let Some(command) = cli.command else {
        return if cli.self_test {
            self_test()
        } else {
            missing_command()
        };
    };
    let result = match command {
        Command::Fmt { check, files } => cmd_fmt::run(&files, check),
        Command::Check {
            root,
            format,
            today,
        } => cmd_check::check(root, format, today),
        Command::Baseline { root, grow, today } => cmd_check::baseline(root, grow, today),
        Command::Render { root, check } => cmd_check::render(root, check),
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
