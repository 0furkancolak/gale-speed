//! Moves the data of one TCP stream. The receiving side is the one that measures.
//!
//! All streams of a direction share one clock. It starts when the sender starts, or when
//! the first byte of any stream reaches the receiver.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Instant;

use crate::connection::is_retryable;
use crate::error::{Error, Result};
use crate::flow::Flow;
use crate::random::incompressible_bytes;
use crate::settings::Direction;

const CHUNK_LENGTH: usize = 128 * 1024;

pub struct DataStream {
    pub direction: Direction,
    pub index: u8,
    pub stream: TcpStream,
}

pub fn send(mut stream: &TcpStream, flow: &Flow) -> Result<()> {
    let chunk = incompressible_bytes(CHUNK_LENGTH);
    let end = flow.start() + flow.total;
    while Instant::now() < end && !flow.is_cancelled() {
        match stream.write(&chunk) {
            Ok(count) => flow.add_bytes(count),
            Err(error) if is_retryable(&error) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

/// Returns the bytes that arrived in the measured time.
pub fn receive(mut stream: &TcpStream, flow: &Flow) -> Result<u64> {
    let mut chunk = vec![0; CHUNK_LENGTH];
    let mut measured_bytes = 0;
    while !has_ended(flow) && !flow.is_cancelled() {
        match stream.read(&mut chunk) {
            Ok(0) => return Err(Error::Disconnected),
            Ok(count) => {
                if is_measured_now(flow) {
                    measured_bytes += count as u64;
                }
                flow.add_bytes(count);
            }
            Err(error) if is_retryable(&error) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(measured_bytes)
}

fn has_ended(flow: &Flow) -> bool {
    flow.started_at().is_some_and(|start| start.elapsed() >= flow.total)
}

/// The first chunk starts the clock and is not counted itself, because it arrived before
/// any measured time had passed.
fn is_measured_now(flow: &Flow) -> bool {
    let is_first_chunk = flow.started_at().is_none();
    let elapsed = flow.start().elapsed();
    !is_first_chunk && (flow.omit..flow.total).contains(&elapsed)
}
