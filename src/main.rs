use std::io::{self, Write};
use std::process::ExitCode;

use gale_speed::cli::{self, Command};
use gale_speed::error::{Error, Result};
use gale_speed::{client, completions, discovery, history, monitor, server};

const RUNTIME_FAILURE: u8 = 1;
const USAGE_FAILURE: u8 = 2;

fn main() -> ExitCode {
    let command = match cli::parse(std::env::args_os().skip(1)) {
        Ok(command) => command,
        Err(message) => {
            print_error(&format!("{message}\n\n{}", cli::USAGE));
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
    match command {
        Command::Help => writeln!(output, "{}", cli::USAGE).map_err(Error::Output),
        Command::Version => writeln!(output, "{}", cli::VERSION).map_err(Error::Output),
        Command::Server(options) => server::run(&options, &mut output),
        Command::Client(options) => ignore_closed_reader(client::run(&options, &mut output)),
        Command::Monitor(options) => ignore_closed_reader(monitor::run(&options, &mut output)),
        Command::History(options) => ignore_closed_reader(history::list(&options, &mut output)),
        Command::Compare(comparison) => ignore_closed_reader(history::compare(&comparison, &mut output)),
        Command::Discover(options) => ignore_closed_reader(discovery::run(&options, &mut output)),
        Command::Completions(shell) => {
            writeln!(output, "{}", completions::script(shell)).map_err(Error::Output)
        }
        Command::Ping(options) => ignore_closed_reader(client::ping(&options, &mut output)),
        Command::PathMtu(target) => ignore_closed_reader(client::path_mtu(&target, &mut output)),
    }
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
