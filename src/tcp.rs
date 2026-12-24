//! One TCP stream measured by the side that receives it.
//!
//! The sender writes for the agreed duration. The receiver counts for the same duration
//! from the first byte on, then returns its report over the same connection.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use crate::connection::{drain_until_closed, is_retryable, read_message, send_message, wait_for_data};
use crate::error::{Error, Result};
use crate::progress::Progress;
use crate::protocol::TcpReport;
use crate::random::incompressible_bytes;

const CHUNK_LENGTH: usize = 128 * 1024;
const FIRST_BYTE_LIMIT: Duration = Duration::from_secs(5);
const REPORT_LIMIT: Duration = Duration::from_secs(10);
const DRAIN_LIMIT: Duration = Duration::from_secs(2);

pub fn send(stream: &TcpStream, duration: Duration, progress: &mut Progress) -> Result<TcpReport> {
    write_for(stream, duration, progress)?;
    let report_deadline = Instant::now() + REPORT_LIMIT;
    let message = read_message(stream, report_deadline, "waiting for the report")?;
    TcpReport::decode(&message)
}

pub fn receive(stream: &TcpStream, duration: Duration, progress: &mut Progress) -> Result<TcpReport> {
    wait_for_data(stream, Instant::now() + FIRST_BYTE_LIMIT, "waiting for test data")?;
    let report = count_for(stream, duration, progress)?;
    send_message(stream, &report.encode())?;
    drain_until_closed(stream, DRAIN_LIMIT);
    Ok(report)
}

fn write_for(mut stream: &TcpStream, duration: Duration, progress: &mut Progress) -> Result<()> {
    let chunk = incompressible_bytes(CHUNK_LENGTH);
    let start = Instant::now();
    let mut now = start;
    progress.restart(start);
    while now.duration_since(start) < duration {
        match stream.write(&chunk) {
            Ok(count) => progress.add_bytes(count),
            Err(error) if is_retryable(&error) => {}
            Err(error) => return Err(error.into()),
        }
        now = Instant::now();
        progress.print_if_due(now)?;
    }
    Ok(())
}

fn count_for(mut stream: &TcpStream, duration: Duration, progress: &mut Progress) -> Result<TcpReport> {
    let mut chunk = vec![0; CHUNK_LENGTH];
    let start = Instant::now();
    let end = start + duration;
    let mut now = start;
    let mut bytes = 0;
    progress.restart(start);
    while now < end {
        match stream.read(&mut chunk) {
            Ok(0) => return Err(Error::Disconnected),
            Ok(count) => {
                now = Instant::now();
                bytes += count as u64;
                progress.add_bytes(count);
            }
            // Waiting in vain past the end must not stretch the measured time.
            Err(error) if is_retryable(&error) => now = Instant::now().min(end),
            Err(error) => return Err(error.into()),
        }
        progress.print_if_due(now)?;
    }
    Ok(TcpReport { bytes, elapsed: now.duration_since(start) })
}
