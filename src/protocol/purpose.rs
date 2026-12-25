use std::time::Duration;

use crate::settings::{DURATION_LIMITS_SECS, TestSettings};

/// Enough for a slow path that drops every probe that is too large.
const PATH_MTU_LIMIT: Duration = Duration::from_secs(60);

/// What a client wants to do on a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Test(TestSettings),
    /// Only pings, for at most this long.
    Latency {
        duration_secs: u16,
    },
    PathMtu,
}

impl Purpose {
    /// The longest time this may take.
    pub fn time_limit(&self) -> Duration {
        match self {
            Self::Test(settings) => settings.total(),
            Self::Latency { duration_secs } => Duration::from_secs(u64::from(*duration_secs)),
            Self::PathMtu => PATH_MTU_LIMIT,
        }
    }

    pub fn is_valid(&self) -> bool {
        match self {
            Self::Test(settings) => settings.validate().is_ok(),
            Self::Latency { duration_secs } => DURATION_LIMITS_SECS.contains(duration_secs),
            Self::PathMtu => true,
        }
    }
}
