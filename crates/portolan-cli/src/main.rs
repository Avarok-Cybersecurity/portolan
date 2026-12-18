//! The `portolan` binary. Every effect the tool has (reading files, writing files, printing,
//! exiting) happens in this crate; the libraries it drives are pure.

mod cmd_fmt;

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

#[derive(Debug, Subcommand)]
enum Command {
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
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}
