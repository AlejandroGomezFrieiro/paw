//! The time limit of a part. It counts from the moment the part has its
//! slot: the wait for a slot is not part of it, so a machine under load
//! does not make a part fail for waiting. nextest's own timer counts the
//! wait too, so `.config/nextest.toml` keeps it as an outer bound only.

use std::env;
use std::process::{Child, Command, ExitStatus};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::slot::{Slot, Slots};

/// The limit of a part in seconds, when `PAW_SUITE_LIMIT` is not set.
const DEFAULT_LIMIT_S: u64 = 300;

/// The time between two looks at a paw that runs.
const POLL: Duration = Duration::from_millis(50);

/// A wait for a slot that is at least this long is told on the error output.
const WAIT_TOLD: Duration = Duration::from_secs(1);

/// The time since a fixed start. A test gives its own, so that the limit
/// needs no wall time to check.
pub(crate) trait Clock {
    fn now(&self) -> Duration;
    /// Let some time pass between two looks at a paw.
    fn pause(&self);
}

pub(crate) struct SystemClock(Instant);

impl SystemClock {
    pub(crate) fn new() -> Self {
        Self(Instant::now())
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }

    fn pause(&self) {
        thread::sleep(POLL);
    }
}

/// The limit in seconds that the value of `PAW_SUITE_LIMIT` gives.
pub(crate) fn limit_from(value: Option<&str>) -> Result<Duration, String> {
    let Some(value) = value.filter(|value| !value.trim().is_empty()) else {
        return Ok(Duration::from_secs(DEFAULT_LIMIT_S));
    };
    value
        .trim()
        .parse::<u64>()
        .ok()
        .filter(|seconds| *seconds > 0)
        .map(Duration::from_secs)
        .ok_or_else(|| format!("PAW_SUITE_LIMIT is {value:?}: give a number of seconds, for example 300"))
}

/// The time that a part has after it took its slot.
pub(crate) struct Budget<'a> {
    clock: &'a dyn Clock,
    limit: Duration,
    from: Duration,
}

/// What a part knows of its own run: how long it waited for its slot.
pub(crate) struct Timing {
    pub(crate) waited: Duration,
}

impl Budget<'_> {
    /// Wait for `child`, a paw that leads its own process group, until it
    /// ends. When the limit passes first, or this process gets a stop
    /// signal (the outer bound of nextest), stop the whole group.
    pub(crate) fn wait(&self, child: &mut Child) -> Result<ExitStatus, String> {
        watch_stop_signals();
        loop {
            match child.try_wait() {
                Ok(Some(status)) => return Ok(status),
                Ok(None) => {}
                Err(error) => return Err(format!("cannot wait for paw: {error}")),
            }
            let ran = self.clock.now().saturating_sub(self.from);
            if ran >= self.limit {
                stop_group(child);
                return Err(format!(
                    "TIMEOUT: the part ran {} s after it had its slot, and its limit is {} s (PAW_SUITE_LIMIT); paw was stopped",
                    ran.as_secs(),
                    self.limit.as_secs()
                ));
            }
            if STOPPED.load(Ordering::SeqCst) {
                stop_group(child);
                return Err("the run was stopped by a signal; paw was stopped".to_owned());
            }
            self.clock.pause();
        }
    }
}

/// Take a slot, tell how long it took, and run `work` with the time that
/// the limit gives from this moment.
pub(crate) fn with_slot<T>(
    slots: &Slots,
    clock: &dyn Clock,
    limit: Duration,
    work: impl FnOnce(&Budget, &Timing) -> T,
) -> Result<T, String> {
    let asked = clock.now();
    let _slot: Slot = slots.take()?;
    let from = clock.now();
    let waited = from.saturating_sub(asked);
    if waited >= WAIT_TOLD {
        eprintln!(
            "suite: waited {} s for a slot; the limit of {} s counts from now",
            waited.as_secs(),
            limit.as_secs()
        );
    }
    Ok(work(&Budget { clock, limit, from }, &Timing { waited }))
}

/// Kill the process group of `child` (its pid is the group id), then
/// collect it.
fn stop_group(child: &mut Child) {
    let group = format!("-{}", child.id());
    let _ = Command::new("kill").args(["-KILL", "--", &group]).status();
    let _ = child.kill();
    let _ = child.wait();
}

static STOPPED: AtomicBool = AtomicBool::new(false);

extern "C" fn note_stop(_signal: libc::c_int) {
    STOPPED.store(true, Ordering::SeqCst);
}

/// A paw has its own process group, so the stop signal of nextest does not
/// reach it: this process sees the signal, and stops the paw.
fn watch_stop_signals() {
    for signal in [libc::SIGTERM, libc::SIGINT] {
        // SAFETY: `note_stop` only stores to an atomic, which is
        // async-signal-safe, and it has the type that `signal` takes.
        unsafe {
            libc::signal(signal, note_stop as extern "C" fn(libc::c_int) as libc::sighandler_t);
        }
    }
}

/// The limit of this run.
pub(crate) fn limit_env() -> Result<Duration, String> {
    limit_from(env::var("PAW_SUITE_LIMIT").ok().as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::CommandExt as _;
    use std::process::Stdio;
    use std::sync::atomic::AtomicU64;
    use std::sync::{Arc, Mutex, mpsc};

    /// A clock that the test moves: `pause` adds `step` to it.
    struct ManualClock {
        ms: AtomicU64,
        step: Duration,
        first_look: Mutex<Option<mpsc::Sender<()>>>,
    }

    impl ManualClock {
        fn new(step: Duration) -> Self {
            Self { ms: AtomicU64::new(0), step, first_look: Mutex::new(None) }
        }

        fn tell_first_look(&self) -> mpsc::Receiver<()> {
            let (tell, told) = mpsc::channel();
            *self.first_look.lock().expect("the lock") = Some(tell);
            told
        }

        fn advance(&self, by: Duration) {
            self.ms.fetch_add(u64::try_from(by.as_millis()).unwrap_or(0), Ordering::SeqCst);
        }
    }

    impl Clock for ManualClock {
        fn now(&self) -> Duration {
            if let Some(tell) = self.first_look.lock().expect("the lock").take() {
                tell.send(()).expect("tell the test");
            }
            Duration::from_millis(self.ms.load(Ordering::SeqCst))
        }

        fn pause(&self) {
            self.advance(self.step);
            thread::sleep(Duration::from_millis(1));
        }
    }

    fn paw_that(script: &str) -> Child {
        Command::new("sh")
            .args(["-c", script])
            .stdin(Stdio::piped())
            .process_group(0)
            .spawn()
            .expect("start the stand-in for paw")
    }

    const LIMIT: Duration = Duration::from_secs(300);

    #[test]
    fn a_slot_held_longer_than_the_limit_does_not_time_the_part_out() {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let slots = Slots::new(dir.path(), 1);
        let holder = slots.take().expect("the other process holds the slot");
        let clock = Arc::new(ManualClock::new(Duration::ZERO));
        let asked = clock.tell_first_look();
        let part = {
            let clock = Arc::clone(&clock);
            thread::spawn(move || {
                with_slot(&slots, clock.as_ref(), LIMIT, |budget, timing| {
                    let mut paw = paw_that("exit 0");
                    (budget.wait(&mut paw), timing.waited)
                })
            })
        };
        asked.recv().expect("the part asks for a slot");
        clock.advance(LIMIT * 10);
        drop(holder);
        let (result, waited) = part.join().expect("the part").expect("a slot");
        assert!(result.expect("the part passed").success());
        assert_eq!(waited, LIMIT * 10);
    }

    #[test]
    fn a_part_that_runs_past_the_limit_after_its_slot_is_stopped() {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let slots = Slots::new(dir.path(), 1);
        let clock = ManualClock::new(LIMIT + Duration::from_secs(1));
        let result = with_slot(&slots, &clock, LIMIT, |budget, _| {
            let mut paw = paw_that("cat");
            budget.wait(&mut paw)
        })
        .expect("a slot");
        let message = result.expect_err("the part ran past the limit");
        assert!(message.starts_with("TIMEOUT: the part ran 301 s after it had its slot"), "{message}");
    }

    #[test]
    fn the_limit_is_a_number_of_seconds() {
        assert_eq!(limit_from(None), Ok(LIMIT));
        assert_eq!(limit_from(Some(" 90 ")), Ok(Duration::from_secs(90)));
        assert!(limit_from(Some("0")).is_err());
        assert!(limit_from(Some("soon")).is_err());
    }
}
