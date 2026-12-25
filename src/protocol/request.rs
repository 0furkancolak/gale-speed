//! What a client asks for, once the server has greeted it.

use super::{Fields, Malformed, decode_direction, encode_direction};
use crate::settings::{TcpSettings, TestSettings, Traffic, Transport, UdpSettings};

#[cfg(test)]
mod tests;

pub const REQUEST_LENGTH: usize = 28;

/// Stands for a TCP setting that was not chosen. None of them may be zero.
const NOT_SET: u64 = 0;

mod kind {
    pub const TCP_TEST: u8 = 1;
    pub const UDP_TEST: u8 = 2;
}

const BOTH_WAYS: u8 = 3;

pub fn encode_request(settings: &TestSettings) -> [u8; REQUEST_LENGTH] {
    let (kind, rate_bps, payload_bytes) = match settings.transport {
        Transport::Tcp(tcp) => (kind::TCP_TEST, tcp.rate_bps.unwrap_or(NOT_SET), 0),
        Transport::Udp(udp) => (kind::UDP_TEST, udp.rate_bps, udp.payload_bytes),
    };
    let tcp = match settings.transport {
        Transport::Tcp(tcp) => tcp,
        Transport::Udp(_) => TcpSettings::default(),
    };
    let traffic = match settings.traffic {
        Traffic::OneWay(direction) => encode_direction(direction),
        Traffic::BothWays => BOTH_WAYS,
    };
    let mut message = Vec::with_capacity(REQUEST_LENGTH);
    message.extend([kind, traffic]);
    message.extend(settings.duration_secs.to_be_bytes());
    message.extend([settings.omit_secs, settings.parallel]);
    message.extend(rate_bps.to_be_bytes());
    message.extend(payload_bytes.to_be_bytes());
    message.extend(tcp.buffer_bytes.unwrap_or_default().to_be_bytes());
    message.extend(tcp.amount_bytes.unwrap_or(NOT_SET).to_be_bytes());
    let mut fixed = [0; REQUEST_LENGTH];
    fixed.copy_from_slice(&message);
    fixed
}

/// Reads the fields. Whether they are within the limits is up to the caller.
pub(crate) fn decode_request(message: &[u8; REQUEST_LENGTH]) -> Result<TestSettings, Malformed> {
    let mut fields = Fields(message);
    let kind = fields.u8()?;
    let traffic = match fields.u8()? {
        BOTH_WAYS => Traffic::BothWays,
        one_way => Traffic::OneWay(decode_direction(one_way)?),
    };
    let duration_secs = fields.u16()?;
    let omit_secs = fields.u8()?;
    let parallel = fields.u8()?;
    let rate_bps = fields.u64()?;
    let payload_bytes = fields.u16()?;
    let tcp = TcpSettings {
        rate_bps: chosen(rate_bps),
        buffer_bytes: chosen(fields.u32()?),
        amount_bytes: chosen(fields.u64()?),
    };
    let transport = match kind {
        kind::TCP_TEST => Transport::Tcp(tcp),
        kind::UDP_TEST => Transport::Udp(UdpSettings { rate_bps, payload_bytes }),
        _ => return Err(Malformed),
    };
    Ok(TestSettings { transport, traffic, duration_secs, omit_secs, parallel })
}

fn chosen<T: Default + PartialEq>(value: T) -> Option<T> {
    (value != T::default()).then_some(value)
}
