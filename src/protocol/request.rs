//! What a client asks for, once the server has greeted it.

use super::{Fields, Malformed, Purpose, decode_direction, encode_direction};
use crate::settings::{TcpSettings, TestSettings, Traffic, Transport, UdpSettings};

#[cfg(test)]
mod tests;

pub const REQUEST_LENGTH: usize = 28;

/// Stands for a TCP setting that was not chosen. None of them may be zero.
const NOT_SET: u64 = 0;

mod kind {
    pub const TCP_TEST: u8 = 1;
    pub const UDP_TEST: u8 = 2;
    pub const LATENCY: u8 = 3;
    pub const PATH_MTU: u8 = 4;
}

const BOTH_WAYS: u8 = 3;

pub fn encode_request(purpose: &Purpose) -> [u8; REQUEST_LENGTH] {
    let fields = match purpose {
        Purpose::Test(settings) => encode_test(settings),
        Purpose::Latency { duration_secs } => {
            let [high, low] = duration_secs.to_be_bytes();
            vec![kind::LATENCY, high, low]
        }
        Purpose::PathMtu => vec![kind::PATH_MTU],
    };
    let mut message = [0; REQUEST_LENGTH];
    for (target, byte) in message.iter_mut().zip(fields) {
        *target = byte;
    }
    message
}

fn encode_test(settings: &TestSettings) -> Vec<u8> {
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
    message
}

/// Reads the fields. Whether they are within the limits is up to the caller.
pub(crate) fn decode_request(message: &[u8; REQUEST_LENGTH]) -> Result<Purpose, Malformed> {
    let mut fields = Fields(message);
    match fields.u8()? {
        kind::LATENCY => Ok(Purpose::Latency { duration_secs: fields.u16()? }),
        kind::PATH_MTU => Ok(Purpose::PathMtu),
        kind => decode_test(kind, &mut fields).map(Purpose::Test),
    }
}

fn decode_test(kind: u8, fields: &mut Fields) -> Result<TestSettings, Malformed> {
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
