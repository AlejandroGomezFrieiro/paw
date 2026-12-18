//! A time on the schedule clock of the kernel: the time that timers,
//! debounce delays, throttles and the steps of the undo tree go by. The
//! kernel reads its clock once in each turn and gives the time to the
//! session (`paw_core::clock`). The type reads no clock.

use std::ops::{Add, Sub};
use std::time::Duration;

/// A time on the schedule clock: how long after the start of the process.
/// Only the clock of the kernel (`paw_core::clock::Clock`) makes one from
/// the time of the machine, so a budget time cannot go in by mistake.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScheduleTime(Duration);

impl ScheduleTime {
    /// The start of the clock.
    pub const ZERO: Self = Self(Duration::ZERO);

    /// The time `since` after the start of the clock. For a test, and for
    /// a time that the code has as a count (a block of the stepped engine).
    pub const fn from_start(since: Duration) -> Self {
        Self(since)
    }

    /// How long after the start of the clock.
    pub const fn since_start(self) -> Duration {
        self.0
    }

    /// How long after `earlier`; zero when `earlier` is later.
    pub fn since(self, earlier: Self) -> Duration {
        self.0.saturating_sub(earlier.0)
    }

    /// The time in milliseconds after the start of the clock, as Lua reads
    /// it (`paw.api.now`).
    pub fn as_ms(self) -> f64 {
        self.0.as_secs_f64() * 1000.0
    }
}

impl Add<Duration> for ScheduleTime {
    type Output = Self;

    fn add(self, by: Duration) -> Self {
        Self(self.0.saturating_add(by))
    }
}

impl Sub for ScheduleTime {
    type Output = Duration;

    /// How long after `earlier`; zero when `earlier` is later.
    fn sub(self, earlier: Self) -> Duration {
        self.since(earlier)
    }
}
