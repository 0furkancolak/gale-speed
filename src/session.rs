//! The part of a test that is the same on both sides: threads move the data while one loop
//! serves the control connection, exchanges the reports and notices when a side is stuck.

use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, Scope};
use std::time::{Duration, Instant};

use crate::connection::Control;
use crate::error::{Error, Result};
use crate::flow::{Flow, Role, Side};
use crate::latency::{Phase, Pinger};
use crate::progress::{IntervalTracker, Progress, REPORT_STEP, SAMPLE_STEP};
use crate::protocol::Message;
use crate::settings::{Direction, TcpSettings, TestSettings, Transport};
use crate::tcp::{self, DataStream, StreamLimits};
use crate::udp::{Inlet, UdpChannel};
use results::Results;
use watchdog::Watchdog;

pub mod results;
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

/// Runs the traffic of one test. The pinger only pings on the client side.
pub fn run(
    control: &mut Control,
    settings: &TestSettings,
    side: Side,
    media: &Media,
    pinger: &mut Pinger,
    on_progress: &mut dyn FnMut(Progress) -> Result<()>,
) -> Result<Results> {
    let flows: Vec<Flow> =
        settings.traffic.directions().iter().map(|&direction| Flow::new(direction, side, settings)).collect();
    thread::scope(|scope| {
        let (sender, finished_work) = channel();
        let outcome = spawn_workers(scope, settings, media, &flows, &sender).and_then(|()| {
            let mut exchange = Exchange::new(control, settings, side, &flows, finished_work, pinger);
            exchange.run(on_progress)
        });
        flows.iter().for_each(Flow::cancel);
        outcome
    })
}

/// What one thread did, in messages for the peer.
type Outcome = Result<Vec<Message>>;

fn spawn_workers<'scope>(
    scope: &'scope Scope<'scope, '_>,
    settings: &TestSettings,
    media: &'scope Media,
    flows: &'scope [Flow],
    finished_work: &Sender<Outcome>,
) -> Result<()> {
    for flow in flows {
        match media {
            Media::Tcp(streams) => {
                let tcp = tcp_settings(settings);
                for data in streams.iter().filter(|data| data.direction == flow.direction) {
                    let limits = StreamLimits::new(tcp, settings.parallel, data.index);
                    spawn_worker(scope, finished_work, move || move_tcp(data, flow, limits))?;
                }
            }
            Media::Udp(channel) if flow.role == Role::Sender => {
                for stream in 0..settings.parallel {
                    spawn_worker(scope, finished_work, move || send_udp(channel, flow, stream))?;
                }
            }
            Media::Udp(channel) => {
                for inlet in channel.inlets() {
                    spawn_worker(scope, finished_work, move || receive_udp(channel, flow, &inlet))?;
                }
            }
        }
    }
    Ok(())
}

fn tcp_settings(settings: &TestSettings) -> TcpSettings {
    match settings.transport {
        Transport::Tcp(tcp) => tcp,
        Transport::Udp(_) => TcpSettings::default(),
    }
}

fn spawn_worker<'scope>(
    scope: &'scope Scope<'scope, '_>,
    finished_work: &Sender<Outcome>,
    work: impl FnOnce() -> Outcome + Send + 'scope,
) -> Result<()> {
    let finished_work = finished_work.clone();
    thread::Builder::new().spawn_scoped(scope, move || {
        // Nobody listens any more when the test has already failed elsewhere.
        let _ = finished_work.send(work());
    })?;
    Ok(())
}

fn move_tcp(data: &DataStream, flow: &Flow, limits: StreamLimits) -> Outcome {
    let (direction, index) = (data.direction, data.index);
    let message = match flow.role {
        Role::Sender => {
            let stats = tcp::send(&data.stream, flow, limits)?;
            Message::StreamSent { direction, index, stats }
        }
        Role::Receiver => {
            let report = tcp::receive(&data.stream, flow, limits)?;
            Message::StreamReport { direction, index, report }
        }
    };
    if limits.has_amount() {
        flow.finish_stream();
    }
    Ok(vec![message])
}

fn send_udp(channel: &UdpChannel, flow: &Flow, index: u8) -> Outcome {
    let packets = channel.send(flow, index)?;
    Ok(vec![Message::PacketCount { direction: flow.direction, index, packets }])
}

fn receive_udp(channel: &UdpChannel, flow: &Flow, inlet: &Inlet) -> Outcome {
    let direction = flow.direction;
    let reports = channel.receive(flow, inlet)?.into_iter();
    Ok(reports.map(|(index, report)| Message::UdpReport { direction, index, report }).collect())
}

struct Exchange<'a> {
    control: &'a mut Control,
    settings: &'a TestSettings,
    side: Side,
    flows: &'a [Flow],
    finished_work: Receiver<Outcome>,
    pinger: &'a mut Pinger,
    reported: Vec<IntervalTracker>,
    sampled: Vec<IntervalTracker>,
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
        finished_work: Receiver<Outcome>,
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
            reported: flows.iter().map(|_| IntervalTracker::new(REPORT_STEP)).collect(),
            sampled: flows.iter().map(|_| IntervalTracker::new(SAMPLE_STEP)).collect(),
            watchdog: Watchdog::new(settings, side, flows, start),
            results: Results::default(),
            start,
            worker_failure: None,
        }
    }

    fn run(&mut self, on_progress: &mut dyn FnMut(Progress) -> Result<()>) -> Result<Results> {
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
                Some(message) => self.handle(message, on_progress)?,
                None => {}
            }
            self.ping()?;
            self.fail_after_explanation_limit()?;
            let now = Instant::now();
            self.show_progress(now, on_progress)?;
            self.watchdog.check(self.flows, now)?;
        }
        Err(Error::Timeout("waiting for the final reports"))
    }

    fn show_progress(
        &mut self,
        now: Instant,
        on_progress: &mut dyn FnMut(Progress) -> Result<()>,
    ) -> Result<()> {
        for (flow, tracker) in self.flows.iter().zip(&mut self.sampled) {
            tracker.poll(flow, now).map(Progress::Sample).map_or(Ok(()), &mut *on_progress)?;
        }
        for (flow, tracker) in self.flows.iter().zip(&mut self.reported) {
            tracker.poll(flow, now).map(Progress::Interval).map_or(Ok(()), &mut *on_progress)?;
        }
        Ok(())
    }

    fn forward_finished_work(&mut self) -> Result<()> {
        while let Ok(outcome) = self.finished_work.try_recv() {
            match outcome {
                Ok(messages) => {
                    for message in messages {
                        self.control.send(&message)?;
                        self.record_own(message)?;
                    }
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
            Message::StreamReport { direction, index, report } => {
                self.results.tcp.insert((direction, index), report);
                Ok(())
            }
            Message::StreamSent { direction, index, stats } => {
                self.results.senders.insert((direction, index), stats);
                Ok(())
            }
            Message::UdpReport { direction, index, report } => {
                self.results.udp.insert((direction, index), report);
                Ok(())
            }
            Message::PacketCount { direction, index, packets } => {
                set_packet_count(self.flow(direction, Role::Sender)?, index, packets)
            }
            _ => Ok(()),
        }
    }

    fn handle(
        &mut self,
        message: Message,
        on_progress: &mut dyn FnMut(Progress) -> Result<()>,
    ) -> Result<()> {
        let now = Instant::now();
        self.watchdog.note_message(now);
        match message {
            Message::Ping(id) => self.control.send(&Message::Pong(id)),
            Message::Pong(id) => on_progress(Progress::RoundTrip(self.pinger.record_pong(id, now)?)),
            Message::StreamReport { direction, index, report } => {
                self.expect_tcp_stream(direction, Role::Sender, index)?;
                let is_possible = report.timed <= report.arrived && report.elapsed <= self.settings.total();
                require(is_possible, "impossible stream report")?;
                let is_first = self.results.tcp.insert((direction, index), report).is_none();
                require(is_first, "stream report sent twice")
            }
            Message::StreamSent { direction, index, stats } => {
                self.expect_tcp_stream(direction, Role::Receiver, index)?;
                let is_first = self.results.senders.insert((direction, index), stats).is_none();
                require(is_first, "sender statistics sent twice")
            }
            Message::PacketCount { direction, index, packets } => {
                set_packet_count(self.flow(direction, Role::Receiver)?, index, packets)
            }
            Message::UdpReport { direction, index, report } => {
                let sent = self.flow(direction, Role::Sender)?.packet_counts.get(usize::from(index));
                let accounted = report.received.checked_add(report.lost);
                require(
                    accounted.is_some() && accounted.as_ref() == sent.and_then(OnceLock::get),
                    "report does not match packets sent",
                )?;
                self.results.udp.insert((direction, index), report);
                Ok(())
            }
            _ => Err(Error::InvalidMessage("not expected during a test")),
        }
    }

    /// `role` is the one this side must have for the message to make sense.
    fn expect_tcp_stream(&self, direction: Direction, role: Role, index: u8) -> Result<()> {
        self.flow(direction, role)?;
        let is_tcp = matches!(self.settings.transport, Transport::Tcp(_));
        require(is_tcp && index < self.settings.parallel, "message about an unknown stream")
    }

    /// Finds the flow a message is about and checks that this side has the given role.
    fn flow(&self, direction: Direction, role: Role) -> Result<&Flow> {
        self.flows
            .iter()
            .find(|flow| flow.direction == direction && flow.role == role)
            .ok_or(Error::InvalidMessage("message about the wrong direction"))
    }

    fn is_complete(&self) -> bool {
        let streams = self.flows.len() * usize::from(self.settings.parallel);
        match self.settings.transport {
            Transport::Tcp(_) => self.results.tcp.len() == streams && self.results.senders.len() == streams,
            Transport::Udp(_) => self.results.udp.len() == streams,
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

fn set_packet_count(flow: &Flow, index: u8, packets: u64) -> Result<()> {
    let count = flow.packet_counts.get(usize::from(index));
    let count = count.ok_or(Error::InvalidMessage("packet count of an unknown stream"))?;
    count.set(packets).map_err(|_| Error::InvalidMessage("packet count sent twice"))
}

fn require(condition: bool, violation: &'static str) -> Result<()> {
    if condition { Ok(()) } else { Err(Error::InvalidMessage(violation)) }
}
