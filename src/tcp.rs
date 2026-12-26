//! Moves the data of one TCP stream. The receiving side is the one that measures.
//!
//! All streams of a direction share one clock. It starts when the sender starts, or when
//! the first byte of any stream reaches the receiver.

use std::io::{self, Read};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use socket2::SockRef;

use crate::connection::{is_retryable, sleep_towards};
use crate::error::{Error, Result};
use crate::flow::Flow;
use crate::platform::TimedWriter;
use crate::protocol::{SenderStats, TcpReport};
use crate::random::incompressible_bytes;
use crate::settings::Direction;
use counters::Counters;
pub use limits::StreamLimits;

mod counters;
mod limits;

const CHUNK_LENGTH: usize = 128 * 1024;

pub struct DataStream {
    pub direction: Direction,
    pub index: u8,
    pub stream: TcpStream,
}

/// Limits the TCP window. Works fully only before the connection exists, because the largest
/// window is agreed on at its start.
pub fn set_buffers<'s>(socket: impl Into<SockRef<'s>>, bytes: u32) -> io::Result<()> {
    let socket = socket.into();
    socket.set_send_buffer_size(bytes as usize)?;
    socket.set_recv_buffer_size(bytes as usize)
}

pub fn send(stream: &TcpStream, flow: &Flow, limits: StreamLimits) -> Result<SenderStats> {
    let chunk = incompressible_bytes(limits.chunk_length(CHUNK_LENGTH));
    let start = flow.start();
    let end = start + flow.total;
    let mut counters = Counters::default();
    let mut sent = 0;
    let mut writer = TimedWriter::new(stream)?;
    while !flow.is_cancelled() && !limits.is_complete(sent) {
        let now = Instant::now();
        if now >= end {
            break;
        }
        if now >= start + flow.omit {
            counters.begin(stream);
        }
        let due = start + limits.send_offset(sent);
        if due > now {
            sleep_towards(due.min(end));
            continue;
        }
        match writer.write(&chunk[..limits.next_length(sent, chunk.len())]) {
            Ok(count) => {
                flow.add_bytes(count);
                sent += count as u64;
            }
            Err(error) if is_retryable(&error) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(counters.finish(stream))
}

pub fn receive(mut stream: &TcpStream, flow: &Flow, limits: StreamLimits) -> Result<TcpReport> {
    let mut chunk = vec![0; CHUNK_LENGTH];
    let mut tally = Tally::default();
    while !limits.is_complete(tally.arrived) && !has_ended(flow) && !flow.is_cancelled() {
        match stream.read(&mut chunk) {
            Ok(0) => return Err(Error::Disconnected),
            Ok(count) => {
                tally.add(flow, count);
                flow.add_bytes(count);
            }
            Err(error) if is_retryable(&error) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(tally.report(flow, limits))
}

fn has_ended(flow: &Flow) -> bool {
    flow.started_at().is_some_and(|start| start.elapsed() >= flow.total)
}

#[derive(Default)]
struct Tally {
    arrived: u64,
    timed: u64,
    last_arrival: Duration,
}

impl Tally {
    /// The first chunk starts the clock and is not timed itself, because it arrived before
    /// any measured time had passed.
    fn add(&mut self, flow: &Flow, count: usize) {
        let is_first_chunk = flow.started_at().is_none();
        let elapsed = flow.start().elapsed();
        self.arrived += count as u64;
        if !is_first_chunk && (flow.omit..flow.total).contains(&elapsed) {
            self.timed += count as u64;
            self.last_arrival = elapsed;
        }
    }

    fn report(&self, flow: &Flow, limits: StreamLimits) -> TcpReport {
        if limits.has_amount() && limits.is_complete(self.arrived) {
            return TcpReport { arrived: self.arrived, timed: self.timed, elapsed: self.last_arrival };
        }
        let arrived = if limits.has_amount() { self.arrived } else { self.timed };
        TcpReport { arrived, timed: self.timed, elapsed: flow.total - flow.omit }
    }
}
