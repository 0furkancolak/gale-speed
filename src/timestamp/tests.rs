use std::time::Duration;

use super::*;

/// Expected values come from `date -u -d @SECONDS`.
#[test]
fn formats_known_moments() {
    for (seconds, expected) in [
        (0, "1970-01-01T00:00:00Z"),
        (951782399, "2000-02-28T23:59:59Z"),
        (951782400, "2000-02-29T00:00:00Z"),
        (951868800, "2000-03-01T00:00:00Z"),
        (1735689599, "2024-12-31T23:59:59Z"),
        (1798148800, "2026-12-24T21:46:40Z"),
        (4107542400, "2100-03-01T00:00:00Z"),
    ] {
        assert_eq!(utc(UNIX_EPOCH + Duration::from_secs(seconds)), expected);
    }
}

#[test]
fn clock_before_1970_does_not_fail() {
    assert_eq!(utc(UNIX_EPOCH - Duration::from_secs(1)), "1970-01-01T00:00:00Z");
}
