//! Checks that need no test data: only the latency, and the path MTU.

use std::io::Write;

use super::connect::{self, Admitted};
use super::load_key;
use crate::cli::{PingOptions, Target};
use crate::connection::Control;
use crate::display::print_line;
use crate::error::Result;
use crate::latency::Pinger;
use crate::mtu;
use crate::protocol::{Message, Purpose};
use crate::report;
use crate::udp::connect_client_socket;

pub fn ping(options: &PingOptions, output: &mut dyn Write) -> Result<()> {
    let purpose = Purpose::Latency { duration_secs: options.duration_secs() };
    let Admitted { stream, server, .. } = admit(&options.target, &purpose, output)?;
    print_line(output, &format!("Pinging {server} over TCP"))?;
    let mut control = Control::new(stream)?;
    let mut pinger = Pinger::default();
    pinger.measure_steadily(&mut control, options.count, options.interval, &mut |number, time| {
        print_line(output, &format!("{number:>5}: {:.2} ms", report::millis(time)))
    })?;
    control.send(&Message::Done)?;
    print_line(output, &report::latency_line("Latency:", pinger.idle()))
}

pub fn path_mtu(target: &Target, output: &mut dyn Write) -> Result<()> {
    let Admitted { stream, server, token } = admit(target, &Purpose::PathMtu, output)?;
    let socket = connect_client_socket(&stream)?;
    let bytes = mtu::measure(&socket, token)?;
    Control::new(stream)?.send(&Message::Done)?;
    print_line(output, &format!("Path MTU to {server}: {bytes} bytes"))
}

fn admit(target: &Target, purpose: &Purpose, output: &mut dyn Write) -> Result<Admitted> {
    let key = load_key(target)?;
    connect::request(target, key.as_ref(), purpose, &mut |position| {
        print_line(output, &report::queue_line(position))
    })
}
