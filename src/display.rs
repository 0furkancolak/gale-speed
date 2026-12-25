//! Where the course of the tests is shown.

use std::io::Write;
use std::net::SocketAddr;

use crate::error::{Error, Result};
use crate::progress::Progress;
use crate::report::{self, TestReport};
use crate::settings::TestSettings;

pub enum Event<'a> {
    /// The place in the server's queue. One is the next to be served.
    Queued(u64),
    Started {
        settings: TestSettings,
        server: SocketAddr,
    },
    Progress(&'a Progress),
    Finished(&'a TestReport),
}

pub trait Display {
    /// An error ends the tests.
    fn show(&mut self, event: Event) -> Result<()>;
}

/// Shows nothing until everything is over.
pub struct Silence;

impl Display for Silence {
    fn show(&mut self, _: Event) -> Result<()> {
        Ok(())
    }
}

/// Prints one line after the other.
pub struct Lines<'a> {
    output: &'a mut dyn Write,
    settings: Option<TestSettings>,
}

impl<'a> Lines<'a> {
    pub fn new(output: &'a mut dyn Write) -> Self {
        Self { output, settings: None }
    }
}

impl Display for Lines<'_> {
    fn show(&mut self, event: Event) -> Result<()> {
        match event {
            Event::Queued(position) => print_line(self.output, &report::queue_line(position)),
            Event::Started { settings, server } => {
                self.settings = Some(settings);
                print_line(self.output, &report::heading(&settings, server))
            }
            Event::Progress(Progress::Interval(interval)) => match &self.settings {
                Some(settings) => print_line(self.output, &report::interval_line(settings, interval)),
                None => Ok(()),
            },
            Event::Progress(_) => Ok(()),
            Event::Finished(report) => print_lines(self.output, &report::summary(report)),
        }
    }
}

pub fn print_lines(output: &mut dyn Write, lines: &[String]) -> Result<()> {
    lines.iter().try_for_each(|line| print_line(output, line))
}

pub fn print_line(output: &mut dyn Write, line: &str) -> Result<()> {
    writeln!(output, "{line}").map_err(Error::Output)
}
