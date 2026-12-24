//! Runs the requested tests against a server and prints the results.

use std::io::{self, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use crate::cli::ClientOptions;
use crate::connection::{prepare, read_message, send_message};
use crate::error::{Error, Result};
use crate::format;
use crate::progress::Progress;
use crate::protocol::{self, RESPONSE_LENGTH, Response, TcpReport, UdpReport};
use crate::settings::{Direction, TestSettings, Transport, UdpSettings};
use crate::tcp;
use crate::udp::{self, UdpChannel};

const CONNECT_LIMIT: Duration = Duration::from_secs(5);
const HANDSHAKE_LIMIT: Duration = Duration::from_secs(10);

pub fn run(options: &ClientOptions, output: &mut dyn Write) -> Result<()> {
    for &direction in options.direction.directions() {
        let settings =
            TestSettings { transport: options.transport, direction, duration_secs: options.duration_secs };
        run_test(options, &settings, output)?;
    }
    Ok(())
}

fn run_test(options: &ClientOptions, settings: &TestSettings, output: &mut dyn Write) -> Result<()> {
    let stream = connect(&options.host, options.port)?;
    let token = shake_hands(&stream, settings)?;
    print_heading(&stream, settings, output)?;
    match settings.transport {
        Transport::Tcp => {
            let report = measure_tcp(&stream, settings, output)?;
            print_tcp_summary(&report, output)
        }
        Transport::Udp(udp) => {
            let report = measure_udp(&stream, settings, udp, token, output)?;
            print_udp_summary(&report, settings.duration(), udp, output)
        }
    }
}

fn connect(host: &str, port: u16) -> Result<TcpStream> {
    let addresses =
        (host, port).to_socket_addrs().map_err(|source| Error::Resolve { host: host.to_owned(), source })?;
    let mut last_failure = io::Error::new(io::ErrorKind::NotFound, "the host has no address");
    for address in addresses {
        match TcpStream::connect_timeout(&address, CONNECT_LIMIT) {
            Ok(stream) => {
                prepare(&stream)?;
                return Ok(stream);
            }
            Err(error) => last_failure = error,
        }
    }
    Err(Error::Connect { host: host.to_owned(), source: last_failure })
}

fn shake_hands(stream: &TcpStream, settings: &TestSettings) -> Result<u64> {
    send_message(stream, &protocol::encode_request(settings))?;
    let deadline = Instant::now() + HANDSHAKE_LIMIT;
    let message: [u8; RESPONSE_LENGTH] =
        read_message(stream, deadline, "waiting for the server's handshake")?;
    match protocol::decode_response(&message)? {
        Response::Accepted { token } => Ok(token),
        Response::Rejected(rejection) => Err(Error::Rejected(rejection)),
    }
}

fn measure_tcp(stream: &TcpStream, settings: &TestSettings, output: &mut dyn Write) -> Result<TcpReport> {
    let mut progress = Progress::new(output, settings.duration());
    match settings.direction {
        Direction::Upload => tcp::send(stream, settings.duration(), &mut progress),
        Direction::Download => tcp::receive(stream, settings.duration(), &mut progress),
    }
}

fn measure_udp(
    stream: &TcpStream,
    settings: &TestSettings,
    udp: UdpSettings,
    token: u64,
    output: &mut dyn Write,
) -> Result<UdpReport> {
    let channel = UdpChannel {
        control: stream,
        socket: udp::connect_client_socket(stream)?,
        token,
        settings: udp,
        duration: settings.duration(),
    };
    channel.announce()?;
    let mut progress = Progress::new(output, settings.duration());
    match settings.direction {
        Direction::Upload => channel.send(&mut progress),
        Direction::Download => channel.receive(&mut progress),
    }
}

fn print_heading(stream: &TcpStream, settings: &TestSettings, output: &mut dyn Write) -> Result<()> {
    let target = match settings.transport {
        Transport::Tcp => String::new(),
        Transport::Udp(udp) => {
            format!(", target {}, {} byte packets", format::rate(udp.rate_bps as f64), udp.payload_bytes)
        }
    };
    writeln!(
        output,
        "{} {} with {}, {} s{target}",
        settings.transport,
        settings.direction,
        stream.peer_addr()?,
        settings.duration_secs,
    )
    .map_err(Error::Output)
}

fn print_tcp_summary(report: &TcpReport, output: &mut dyn Write) -> Result<()> {
    let speed = format::bits_per_second(report.bytes, report.elapsed);
    writeln!(
        output,
        "  Summary: {} received in {:.2} s, {}",
        format::size(report.bytes),
        report.elapsed.as_secs_f64(),
        format::rate(speed),
    )
    .map_err(Error::Output)
}

fn print_udp_summary(
    report: &UdpReport,
    duration: Duration,
    udp: UdpSettings,
    output: &mut dyn Write,
) -> Result<()> {
    let sent = report.sent();
    let sent_bytes = sent.saturating_mul(udp.payload_bytes.into());
    let lines = [
        format!(
            "Summary: {} sent, {} received",
            format::rate(format::bits_per_second(sent_bytes, duration)),
            format::rate(format::bits_per_second(report.received_bytes, duration)),
        ),
        format!("Lost {} of {sent} packets ({:.2}%)", report.lost, format::percentage(report.lost, sent),),
        format!(
            "Reordered {}, duplicates {}, jitter {:.3} ms",
            report.reordered,
            report.duplicates,
            report.jitter.as_secs_f64() * 1000.0,
        ),
    ];
    for line in lines {
        writeln!(output, "  {line}").map_err(Error::Output)?;
    }
    Ok(())
}
