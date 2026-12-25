use std::net::{TcpListener, TcpStream};

use super::super::slot::Slots;
use super::*;
use crate::settings::{Direction, TcpSettings, Traffic, Transport};

const TOKEN: u64 = 5;
const SETTINGS: TestSettings = TestSettings {
    transport: Transport::Tcp(TcpSettings { rate_bps: None, buffer_bytes: None, amount_bytes: None }),
    traffic: Traffic::OneWay(Direction::Upload),
    duration_secs: 1,
    omit_secs: 0,
    parallel: 2,
};

/// A connected pair; the second end keeps the first one open.
fn connection() -> (TcpStream, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    (client, listener.accept().unwrap().0)
}

fn joined(direction: Direction, index: u8) -> Joined {
    let slots = Arc::new(Slots::new(1));
    Joined {
        data: DataStream { direction, index, stream: connection().0 },
        slot: Slots::acquire(&slots, Duration::ZERO).unwrap(),
    }
}

fn collect(streams: &[(Direction, u8)]) -> Result<usize> {
    let desk = Arc::new(JoinDesk::default());
    let booking = JoinDesk::book(&desk, TOKEN);
    for &(direction, index) in streams {
        assert!(desk.deliver(TOKEN, joined(direction, index)));
    }
    let (_client, server) = connection();
    booking.collect(&mut Control::new(server).unwrap(), &SETTINGS).map(|streams| streams.len())
}

#[test]
fn collects_every_expected_stream() {
    assert_eq!(collect(&[(Direction::Upload, 1), (Direction::Upload, 0)]).unwrap(), 2);
}

#[test]
fn refuses_streams_that_do_not_belong_to_the_test() {
    for wrong in [(Direction::Upload, 0), (Direction::Upload, 2), (Direction::Download, 1)] {
        let outcome = collect(&[(Direction::Upload, 0), wrong]);
        assert!(matches!(outcome, Err(Error::InvalidMessage(_))), "{wrong:?}");
    }
}

#[test]
fn only_the_right_token_is_accepted_while_a_test_waits() {
    let desk = Arc::new(JoinDesk::default());
    assert!(!desk.deliver(TOKEN, joined(Direction::Upload, 0)));
    let booking = JoinDesk::book(&desk, TOKEN);
    assert!(!desk.deliver(TOKEN + 1, joined(Direction::Upload, 0)));
    assert!(desk.deliver(TOKEN, joined(Direction::Upload, 0)));
    drop(booking);
    assert!(!desk.deliver(TOKEN, joined(Direction::Upload, 0)));
}
