use std::io::Write;
use std::process::ExitCode;

/// `ailura greet [--name <NAME>]`
pub fn run(name: &str, stdout: &mut impl Write, _stderr: &mut impl Write) -> ExitCode {
    if writeln!(stdout, "Hello, {name}!").is_err() {
        // Writing to a closed pipe is not an application error worth a panic.
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
