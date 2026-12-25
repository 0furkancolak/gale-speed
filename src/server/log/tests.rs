use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use super::*;

/// Hands over everything written to it.
struct ChannelWriter(Sender<Vec<u8>>);

impl Write for ChannelWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.send(bytes.to_vec()).map_err(io::Error::other)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Blocks in its first write until the test drops the other end.
struct StuckWriter(Receiver<()>);

impl Write for StuckWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let _ = self.0.recv();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn lines_reach_the_output_in_order() {
    let (sender, written) = channel();
    let log = Log::start(ChannelWriter(sender)).unwrap();
    log.write("first".to_owned());
    log.write("second".to_owned());
    drop(log);
    let text = String::from_utf8(written.iter().flatten().collect()).unwrap();
    let messages: Vec<&str> = text.lines().map(|line| line.split_once("Z ").unwrap().1).collect();
    assert_eq!(messages, ["first", "second"]);
}

#[test]
fn stuck_output_does_not_block_the_caller() {
    let (_release, stuck) = channel();
    let log = Log::start(StuckWriter(stuck)).unwrap();
    let (done, finished) = channel();
    thread::spawn(move || {
        for _ in 0..WAITING_LINES * 2 {
            log.write("line".to_owned());
        }
        done.send(()).unwrap();
    });
    assert!(finished.recv_timeout(Duration::from_secs(10)).is_ok());
}
