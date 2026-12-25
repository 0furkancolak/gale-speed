use std::io::{self, Write};
use std::process::ExitCode;

use gale_speed::cli::{self, Command};
use gale_speed::display::print_line;
use gale_speed::error::{Error, Result};
use gale_speed::{client, completions, discovery, history, monitor, server};

const RUNTIME_FAILURE: u8 = 1;
const USAGE_FAILURE: u8 = 2;
const USAGE_HINT: &str =
    "Usage: gale-speed COMMAND [OPTIONS]\n`gale-speed --help` explains all commands and options.";

fn main() -> ExitCode {
    let command = match cli::parse(std::env::args_os().skip(1)) {
        Ok(command) => command,
        Err(message) => {
            // The whole help would push the error off the screen.
            print_error(&format!("{message}\n\n{USAGE_HINT}"));
            return ExitCode::from(USAGE_FAILURE);
        }
    };
    match execute(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            print_error(&error.to_string());
            ExitCode::from(RUNTIME_FAILURE)
        }
    }
}

fn execute(command: Command) -> Result<()> {
    let mut output = io::stdout();
    ignore_closed_reader(match command {
        // A server that cannot tell its address is of no use, so there it is a failure.
        Command::Server(options) => return server::run(&options, &mut output),
        Command::Help => print_line(&mut output, cli::USAGE),
        Command::Version => print_line(&mut output, cli::VERSION),
        Command::Client(options) => client::run(&options, &mut output),
        Command::Monitor(options) => monitor::run(&options, &mut output),
        Command::History(options) => history::list(&options, &mut output),
        Command::Compare(comparison) => history::compare(&comparison, &mut output),
        Command::Discover(options) => discovery::run(&options, &mut output),
        Command::Completions(shell) => print_line(&mut output, &completions::script(shell)),
        Command::Ping(options) => client::ping(&options, &mut output),
        Command::PathMtu(target) => client::path_mtu(&target, &mut output),
    })
}

/// `gale-speed client ... | head` closes the pipe once it has seen enough, which is no failure.
fn ignore_closed_reader(result: Result<()>) -> Result<()> {
    match result {
        Err(Error::Output(error)) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        other => other,
    }
}

fn print_error(message: &str) {
    // Nothing useful can be done when stderr itself is closed.
    let _ = writeln!(io::stderr(), "error: {message}");
}
