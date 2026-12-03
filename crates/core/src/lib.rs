mod cli;
mod commands;

use std::ffi::OsString;
use std::io::Write;
use std::process::ExitCode;

use clap::Parser;

/// Entry point shared by every binary in `crates/cli`.
pub fn run() -> ExitCode {
    let mut stdout = std::io::stdout();
    let mut stderr = std::io::stderr();
    run_with(std::env::args_os(), &mut stdout, &mut stderr)
}

/// Same as [`run`], with injected arguments and output streams so it stays testable.
pub fn run_with<I, T>(args: I, stdout: &mut impl Write, stderr: &mut impl Write) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    match cli::Cli::try_parse_from(args) {
        Ok(cli) => commands::dispatch(cli, stdout, stderr),
        Err(err) => {
            let code = err.exit_code();
            let stream: &mut dyn Write = if err.use_stderr() { stderr } else { stdout };
            // clap already terminates its rendering with a newline; normalize so
            // help, version and usage errors all end with exactly one.
            let rendered = err.to_string();
            let _ = writeln!(stream, "{}", rendered.trim_end_matches('\n'));
            ExitCode::from(u8::try_from(code).unwrap_or(1))
        }
    }
}
