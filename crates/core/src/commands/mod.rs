mod greet;

use std::io::Write;
use std::process::ExitCode;

use crate::cli::{Cli, Command};

/// Routes a parsed command line to the crate that implements it.
///
/// This is the composition root: every optional command group is mounted here,
/// behind the feature that pulls its crate in. Adding a group means adding one
/// variant in [`crate::cli::Command`] and one arm here.
pub fn dispatch(cli: Cli, stdout: &mut impl Write, stderr: &mut impl Write) -> ExitCode {
    match cli.command {
        Command::Greet { name } => greet::run(&name, stdout, stderr),

        #[cfg(feature = "standards")]
        Command::Standards(group) => standards::run(group, stdout, stderr),
    }
}
