//! Human readable numbers.

use std::time::Duration;

#[cfg(test)]
mod tests;

const DECIMAL_STEP: f64 = 1000.0;

pub fn bits_per_second(bytes: u64, elapsed: Duration) -> f64 {
    if elapsed.is_zero() {
        return 0.0;
    }
    bytes as f64 * 8.0 / elapsed.as_secs_f64()
}

pub fn rate(bits_per_second: f64) -> String {
    scaled(bits_per_second, &["bit/s", "kbit/s", "Mbit/s", "Gbit/s", "Tbit/s"])
}

pub fn size(bytes: u64) -> String {
    scaled(bytes as f64, &["B", "kB", "MB", "GB", "TB"])
}

pub fn percentage(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        return 0.0;
    }
    part as f64 * 100.0 / whole as f64
}

pub fn total_bytes(streams: &[u64]) -> u64 {
    streams.iter().fold(0, |sum, bytes| sum.saturating_add(*bytes))
}

fn scaled(mut value: f64, units: &[&str]) -> String {
    let mut remaining_units = units.iter();
    let mut unit = remaining_units.next().copied().unwrap_or_default();
    for larger_unit in remaining_units {
        if value < DECIMAL_STEP {
            break;
        }
        value /= DECIMAL_STEP;
        unit = larger_unit;
    }
    format!("{value:.2} {unit}")
}
