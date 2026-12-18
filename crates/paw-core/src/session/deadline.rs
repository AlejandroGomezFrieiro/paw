//! A budget of wall time for a wait that blocks the loop: on a plugin
//! that loads on another thread, a decode, a bake, or plugins that settle.
//! The work is in other threads and processes, which the manual clock does
//! not step, so the budget is of wall time. Each wait waits for an event
//! and uses the budget only as a limit.

use std::time::{Duration, Instant};

/// How long a render, a freeze or an offline mix waits for its plugins to
/// load.
pub(super) const LOAD_WAIT: Duration = Duration::from_secs(60);

/// How long a render waits for its long sound files to decode, and then
/// for its stretched clips to be made.
pub(super) const SOUND_WAIT: Duration = Duration::from_secs(120);

/// The end of a budget of wall time.
pub(crate) struct Deadline(Instant);

impl Deadline {
    /// The end of a budget of `limit` from now.
    #[expect(clippy::disallowed_methods, reason = "a budget of wall time for work on other threads and processes")]
    pub(crate) fn after(limit: Duration) -> Self {
        Self(Instant::now() + limit)
    }

    /// The time that is left, or `None` when the budget is over.
    #[expect(clippy::disallowed_methods, reason = "a budget of wall time for work on other threads and processes")]
    pub(crate) fn left(&self) -> Option<Duration> {
        let left = self.0.saturating_duration_since(Instant::now());
        (!left.is_zero()).then_some(left)
    }
}
