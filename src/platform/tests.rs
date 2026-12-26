use std::io::Read;
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

use super::*;
use crate::connection::{is_retryable, prepare};

/// A slow or busy network lets writes time out again and again. That must not end the connection.
#[test]
fn a_reader_that_pauses_gets_everything_afterwards() {
    const AMOUNT: usize = 64_000_000;
    const PAUSE: Duration = Duration::from_millis(700);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let writer = thread::spawn(move || {
        let stream = TcpStream::connect(address).unwrap();
        prepare(&stream).unwrap();
        let mut writer = TimedWriter::new(&stream).unwrap();
        let chunk = vec![7; 128 * 1024];
        let (mut sent, mut timeouts) = (0, 0);
        while sent < AMOUNT {
            match writer.write(&chunk[..chunk.len().min(AMOUNT - sent)]) {
                Ok(count) => sent += count,
                Err(error) if is_retryable(&error) => timeouts += 1,
                Err(error) => panic!("after {timeouts} timeouts: {error}"),
            }
        }
        timeouts
    });
    let mut reader = listener.accept().unwrap().0;
    thread::sleep(PAUSE);
    let mut received = Vec::new();
    reader.read_to_end(&mut received).unwrap();
    assert!(writer.join().unwrap() > 0, "no write had to wait");
    assert_eq!(received.len(), AMOUNT);
}
