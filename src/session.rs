//! The part of a test that is the same on both sides: threads move the data while one loop
//! serves the control connection, exchanges the reports and notices when a side is stuck.

use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, Scope};
use std::time::{Duration, Instant};

use crate::connection::Control;
use crate::error::{Error, Result};
use crate::flow::{Flow, Role, Side};
use crate::latency::{Phase, Pinger};
use crate::progress::{Interval, IntervalTracker};
use crate::protocol::{Message, UdpReport};
use crate::settings::{Direction, TestSettings, Transport};
use crate::tcp::{self, DataStream};
use crate::udp::UdpChannel;
use watchdog::Watchdog;

mod watchdog;

/// How long the end of a test may lag behind the agreed time.
const FINISH_LIMIT: Duration = Duration::from_secs(10);
/// A peer that ends the test closes everything at once. Its explanation on the control
/// connection may be read a moment after the first data stream has failed.
const EXPLANATION_LIMIT: Duration = Duration::from_millis(500);

pub enum Media {
    Tcp(Vec<DataStream>),
    Udp(UdpChannel),
}

/// What the receiving sides measured.
#[derive(Debug, Default)]
pub struct Results {
    pub stream_bytes: BTreeMap<(Direction, u8), u64>,
    pub udp: BTreeMap<Direction, UdpReport>,
}

impl Results {
    pub fn tcp_bytes(&self, direction: Direction) -> Vec<u64> {
        self.stream_bytes
            .iter()
            .filter(|((stream_direction, _), _)| *stream_direction == direction)
            .map(|(_, bytes)| *bytes)
            .collect()
    }
}

/// Runs the traffic of one test. The pinger only pings on the client side.
pub fn run(
    control: &mut Control,
    settings: &TestSettings,
    side: Side,
    media: &Media,
    pinger: &mut Pinger,
    on_interval: &mut dyn FnMut(Interval) -> Result<()>,
) -> Result<Results> {
    let flows: Vec<Flow> =
        settings.traffic.directions().iter().map(|&direction| Flow::new(direction, side, settings)).collect();
    thread::scope(|scope| {
        let (sender, finished_work) = channel();
        let outcome = spawn_workers(scope, media, &flows, &sender).and_then(|()| {
            let mut exchange = Exchange::new(control, settings, side, &flows, finished_work, pinger);
            exchange.run(on_interval)
        });
        flows.iter().for_each(Flow::cancel);
        outcome
    })
}

fn spawn_workers<'scope>(
    scope: &'scope Scope<'scope, '_>,
    media: &'scope Media,
    flows: &'scope [Flow],
    finished_work: &Sender<Result<Message>>,
) -> Result<()> {
    for flow in flows {
        match media {
            Media::Tcp(streams) => {
                for data in streams.iter().filter(|data| data.direction == flow.direction) {
                    spawn_worker(scope, finished_work, move || move_tcp(data, flow))?;
                }
            }
            Media::Udp(channel) => {
                spawn_worker(scope, finished_work, move || move_udp(channel, flow).map(Some))?;
            }
        }
    }
    Ok(())
}

fn spawn_worker<'scope>(
    scope: &'scope Scope<'scope, '_>,
    finished_work: &Sender<Result<Message>>,
    work: impl FnOnce() -> Result<Option<Message>> + Send + 'scope,
) -> Result<()> {
    let finished_work = finished_work.clone();
    thread::Builder::new().spawn_scoped(scope, move || {
        if let Some(outcome) = work().transpose() {
            // Nobody listens any more when the test has already failed elsewhere.
            let _ = finished_work.send(outcome);
        }
    })?;
    Ok(())
}

/// Returns what the peer must be told, which is nothing for the sender of a stream.
fn move_tcp(data: &DataStream, flow: &Flow) -> Result<Option<Message>> {
    match flow.role {
        Role::Sender => tcp::send(&data.stream, flow).map(|()| None),
        Role::Receiver => {
            let bytes = tcp::receive(&data.stream, flow)?;
            Ok(Some(Message::StreamReport { direction: data.direction, index: data.index, bytes }))
        }
    }
}

fn move_udp(channel: &UdpChannel, flow: &Flow) -> Result<Message> {
    let direction = flow.direction;
    match flow.role {
        Role::Sender => channel.send(flow).map(|packets| Message::PacketCount { direction, packets }),
        Role::Receiver => channel.receive(flow).map(|report| Message::UdpReport { direction, report }),
    }
}

struct Exchange<'a> {
    control: &'a mut Control,
    settings: &'a TestSettings,
    side: Side,
    flows: &'a [Flow],
    finished_work: Receiver<Result<Message>>,
    pinger: &'a mut Pinger,
    trackers: Vec<IntervalTracker>,
    watchdog: Watchdog,
    results: Results,
    start: Instant,
    worker_failure: Option<(Error, Instant)>,
}

impl<'a> Exchange<'a> {
    fn new(
        control: &'a mut Control,
        settings: &'a TestSettings,
        side: Side,
        flows: &'a [Flow],
        finished_work: Receiver<Result<Message>>,
        pinger: &'a mut Pinger,
    ) -> Self {
        let start = Instant::now();
        Self {
            control,
            settings,
            side,
            flows,
            finished_work,
            pinger,
            trackers: flows.iter().map(|_| IntervalTracker::default()).collect(),
            watchdog: Watchdog::new(settings, side, flows, start),
            results: Results::default(),
            start,
            worker_failure: None,
        }
    }

    fn run(&mut self, on_interval: &mut dyn FnMut(Interval) -> Result<()>) -> Result<Results> {
        let deadline = self.start + self.settings.total() + FINISH_LIMIT;
        while Instant::now() < deadline {
            self.forward_finished_work()?;
            if self.side == Side::Server && self.is_complete() {
                self.control.send(&Message::Done)?;
                return Ok(std::mem::take(&mut self.results));
            }
            match self.control.poll()? {
                Some(Message::Done) if self.side == Side::Client && self.is_complete() => {
                    return Ok(std::mem::take(&mut self.results));
                }
                Some(message) => self.handle(message)?,
                None => {}
            }
            self.ping()?;
            self.fail_after_explanation_limit()?;
            let now = Instant::now();
            for (tracker, flow) in self.trackers.iter_mut().zip(self.flows) {
                tracker.poll(flow, now).map_or(Ok(()), &mut *on_interval)?;
            }
            self.watchdog.check(self.flows, now)?;
        }
        Err(Error::Timeout("waiting for the final reports"))
    }

    fn forward_finished_work(&mut self) -> Result<()> {
        while let Ok(outcome) = self.finished_work.try_recv() {
            match outcome {
                Ok(message) => {
                    self.control.send(&message)?;
                    self.record_own(message)?;
                }
                Err(error) => {
                    self.worker_failure.get_or_insert((error, Instant::now() + EXPLANATION_LIMIT));
                }
            }
        }
        Ok(())
    }

    fn fail_after_explanation_limit(&mut self) -> Result<()> {
        match self.worker_failure.take_if(|(_, limit)| Instant::now() >= *limit) {
            Some((error, _)) => Err(error),
            None => Ok(()),
        }
    }

    fn record_own(&mut self, message: Message) -> Result<()> {
        match message {
            Message::StreamReport { direction, index, bytes } => {
                self.results.stream_bytes.insert((direction, index), bytes);
                Ok(())
            }
            Message::UdpReport { direction, report } => {
                self.results.udp.insert(direction, report);
                Ok(())
            }
            Message::PacketCount { direction, packets } => {
                set_packet_count(self.flow(direction, Role::Sender)?, packets)
            }
            _ => Ok(()),
        }
    }

    fn handle(&mut self, message: Message) -> Result<()> {
        self.watchdog.note_message(Instant::now());
        match message {
            Message::Ping(id) => self.control.send(&Message::Pong(id)),
            Message::Pong(id) => self.pinger.record_pong(id, Instant::now()),
            Message::StreamReport { direction, index, bytes } => {
                self.flow(direction, Role::Sender)?;
                let is_expected =
                    matches!(self.settings.transport, Transport::Tcp(_)) && index < self.settings.parallel;
                let is_first = self.results.stream_bytes.insert((direction, index), bytes).is_none();
                require(is_expected && is_first, "unexpected stream report")
            }
            Message::PacketCount { direction, packets } => {
                set_packet_count(self.flow(direction, Role::Receiver)?, packets)
            }
            Message::UdpReport { direction, report } => {
                let sent = self.flow(direction, Role::Sender)?.packet_count.get();
                let accounted = report.received.checked_add(report.lost);
                require(
                    accounted.is_some() && accounted.as_ref() == sent,
                    "report does not match packets sent",
                )?;
                self.results.udp.insert(direction, report);
                Ok(())
            }
            _ => Err(Error::InvalidMessage("not expected during a test")),
        }
    }

    /// Finds the flow a message is about and checks that this side has the given role.
    fn flow(&self, direction: Direction, role: Role) -> Result<&Flow> {
        self.flows
            .iter()
            .find(|flow| flow.direction == direction && flow.role == role)
            .ok_or(Error::InvalidMessage("message about the wrong direction"))
    }

    fn is_complete(&self) -> bool {
        let directions = self.flows.len();
        match self.settings.transport {
            Transport::Tcp(_) => {
                self.results.stream_bytes.len() == directions * usize::from(self.settings.parallel)
            }
            Transport::Udp(_) => self.results.udp.len() == directions,
        }
    }

    fn ping(&mut self) -> Result<()> {
        let elapsed = self.start.elapsed();
        if self.side == Side::Server || elapsed >= self.settings.total() {
            return Ok(());
        }
        let phase = if elapsed < self.settings.omit() { Phase::Omitted } else { Phase::Loaded };
        self.pinger.ping_if_due(self.control, phase)
    }
}

fn set_packet_count(flow: &Flow, packets: u64) -> Result<()> {
    flow.packet_count.set(packets).map_err(|_| Error::InvalidMessage("packet count sent twice"))
}

fn require(condition: bool, violation: &'static str) -> Result<()> {
    if condition { Ok(()) } else { Err(Error::InvalidMessage(violation)) }
}
