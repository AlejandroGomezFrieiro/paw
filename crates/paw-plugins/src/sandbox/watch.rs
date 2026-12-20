//! The watch of a load: it stops a helper that makes no progress, and a
//! load that takes too long in all. Progress is processor time and disk
//! reads of the process group of the helper, so a slow load on a busy
//! machine goes on, and a plugin that is stuck stops after the idle limit.

use std::time::Duration;

use paw_engine::device::LoadStep;

/// The time with no progress after which a load stops.
pub(super) const IDLE_LIMIT: Duration = Duration::from_secs(45);
/// The time after which a load stops, with progress or not.
pub(super) const LOAD_CEILING: Duration = Duration::from_secs(600);

/// The work that a process group did up to now. Each count only grows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Counts {
    /// The processor time, user and system, in clock ticks.
    pub(super) ticks: u64,
    /// The bytes read from the disk.
    pub(super) read_bytes: u64,
}

/// Where the counts of a helper come from.
pub(super) trait Progress {
    /// The counts now, or `None` where the system gives none. With no
    /// counts the watch has only the time since the last answer.
    fn counts(&self) -> Option<Counts>;
}

/// What the watch says after a sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Wait,
    /// No progress for the idle limit, in `step`.
    Hung { step: LoadStep },
    /// The load passed the ceiling, in `step`.
    TooLong { step: LoadStep },
}

/// The state of the watch of one load. It reads no clock: each call gives
/// the time since the load started.
#[derive(Debug)]
pub(super) struct LoadWatch {
    idle_limit: Duration,
    ceiling: Duration,
    step: LoadStep,
    /// The time of the last progress: a change of the counts, or the start
    /// of a step.
    moved: Duration,
    last: Option<Counts>,
}

impl LoadWatch {
    pub(super) fn new(idle_limit: Duration, ceiling: Duration) -> Self {
        Self { idle_limit, ceiling, step: LoadStep::Make, moved: Duration::ZERO, last: None }
    }

    /// The load is in `step` from `now`. An answer of the helper is
    /// progress.
    pub(super) fn begin(&mut self, step: LoadStep, now: Duration) {
        self.step = step;
        self.moved = now;
    }

    /// Give the counts at `now`, and get what to do.
    pub(super) fn sample(&mut self, now: Duration, counts: Option<Counts>) -> Verdict {
        if counts.is_some() && counts != self.last {
            self.last = counts;
            self.moved = now;
        }
        let step = self.step;
        if now >= self.ceiling {
            Verdict::TooLong { step }
        } else if now.saturating_sub(self.moved) >= self.idle_limit {
            Verdict::Hung { step }
        } else {
            Verdict::Wait
        }
    }

    pub(super) fn idle_limit(&self) -> Duration {
        self.idle_limit
    }

    /// The time to wait for an answer before the next sample.
    pub(super) fn poll_time(&self) -> Duration {
        self.idle_limit.min(Duration::from_secs(1))
    }
}

/// The counts of the processes of one group, from `/proc`.
pub(super) struct GroupProgress {
    pub(super) group: i32,
}

impl Progress for GroupProgress {
    fn counts(&self) -> Option<Counts> {
        let mut sum = Counts::default();
        let mut found = false;
        for entry in std::fs::read_dir("/proc").ok()?.flatten() {
            let name = entry.file_name();
            let Some(pid) = name.to_str().filter(|n| n.bytes().all(|b| b.is_ascii_digit())) else {
                continue;
            };
            let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
                continue;
            };
            let Some((group, ticks)) = group_and_ticks(&stat) else {
                continue;
            };
            if group != self.group {
                continue;
            }
            found = true;
            sum.ticks += ticks;
            if let Ok(io) = std::fs::read_to_string(format!("/proc/{pid}/io")) {
                sum.read_bytes += read_bytes(&io).unwrap_or(0);
            }
        }
        found.then_some(sum)
    }
}

/// The process group and the processor time (`utime` plus `stime`) of a
/// line of `/proc/<pid>/stat`. The name of the command is in parentheses
/// and can hold spaces, so the fields count from the last `)`.
fn group_and_ticks(stat: &str) -> Option<(i32, u64)> {
    let fields: Vec<&str> = stat[stat.rfind(')')? + 1..].split_whitespace().collect();
    let group = fields.get(2)?.parse().ok()?;
    let user: u64 = fields.get(11)?.parse().ok()?;
    let system: u64 = fields.get(12)?.parse().ok()?;
    Some((group, user + system))
}

/// The field `read_bytes` of `/proc/<pid>/io`.
fn read_bytes(io: &str) -> Option<u64> {
    io.lines().find_map(|line| line.strip_prefix("read_bytes:")).and_then(|v| v.trim().parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Duration = Duration::from_secs(1);

    fn counts(ticks: u64) -> Option<Counts> {
        Some(Counts { ticks, read_bytes: 0 })
    }

    /// Samples of a test: the second, and the counts then.
    type Samples = Vec<(u32, Option<Counts>)>;

    /// Feed `samples` to a watch of 45 s idle and 600 s in all, and give
    /// the verdict of each.
    fn verdicts(samples: &Samples) -> Vec<Verdict> {
        let mut watch = LoadWatch::new(IDLE_LIMIT, LOAD_CEILING);
        samples.iter().map(|&(at, counts)| watch.sample(S * at, counts)).collect()
    }

    #[test]
    fn a_load_stops_only_after_the_idle_limit_with_no_progress_or_at_the_ceiling() {
        let hung = Verdict::Hung { step: LoadStep::Make };
        let rows: [(&str, Samples, Verdict); 5] = [
            ("counts that move never stop", (0..=590).step_by(10).map(|t| (t, counts(u64::from(t)))).collect(), Verdict::Wait),
            ("still counts stop at the limit", vec![(0, counts(5)), (44, counts(5)), (45, counts(5))], hung),
            ("still counts wait under the limit", vec![(0, counts(5)), (30, counts(6)), (74, counts(6))], Verdict::Wait),
            ("no counts stop at the limit", vec![(44, None), (45, None)], hung),
            ("the ceiling stops a busy load", vec![(599, counts(1)), (600, counts(2))], Verdict::TooLong { step: LoadStep::Make }),
        ];
        for (what, samples, last) in rows {
            assert_eq!(verdicts(&samples).last(), Some(&last), "{what}");
        }
    }

    #[test]
    fn a_new_step_is_progress_and_names_the_step() {
        let mut watch = LoadWatch::new(IDLE_LIMIT, LOAD_CEILING);
        assert_eq!(watch.sample(S * 40, counts(1)), Verdict::Wait);
        watch.begin(LoadStep::State, S * 40);
        assert_eq!(watch.sample(S * 84, counts(1)), Verdict::Wait, "44 s after the answer");
        assert_eq!(watch.sample(S * 85, counts(1)), Verdict::Hung { step: LoadStep::State });
    }

    #[test]
    fn the_stat_line_gives_the_group_and_the_time_after_a_name_with_spaces() {
        let stat = "4242 (plugin host) S 1 4240 4240 0 -1 4194560 100 0 0 0 7 3 0 0 20 0 4 0 99 1 1";
        assert_eq!(group_and_ticks(stat), Some((4240, 10)));
        assert_eq!(read_bytes("rchar: 9\nread_bytes: 4096\nwrite_bytes: 0\n"), Some(4096));
    }
}
