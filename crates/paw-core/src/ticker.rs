//! The ticker: the frames of what moves. While the song plays, while a
//! part listens to its input, and for a moment after activity (a poke),
//! the kernel draws the live parts of the screen at most `paw.opt.fps`
//! times a second. No timer runs while nothing moves. The ticker runs no
//! Lua: the kernel asks for a frame, and the frame calls Lua only for the
//! live parts that Lua draws (`crate::kernel::Reactor::render`).

use std::time::Duration;

use crate::clock::ScheduleTime;

/// Frames in a row that changed no cell before the ticker slows down,
/// and before a poke ends while only the poke keeps the frames going.
const STILL_TICKS: u32 = 20;

/// The longest wait between two frames after [`STILL_TICKS`] of them
/// changed nothing.
const SLOW: Duration = Duration::from_millis(125);

/// How long a stop of the song keeps the frames going: the meters fall.
pub(crate) const AFTER_STOP: Duration = Duration::from_millis(1500);

/// What else keeps the frames going besides the song.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Busy {
    /// The beats of a count-in that are left.
    pub counting: bool,
    /// A window of a view animates its surface (`paw.surface.animate`)
    /// and shows a cell.
    pub animating: bool,
}

/// What the ticker reads of the kernel at a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Moves {
    /// A terminal shows the screen.
    pub shown: bool,
    pub playing: bool,
    pub busy: Busy,
}

/// The counts of frames (`paw.api.ui_frames`): whole, live, live that
/// changed no cell, and moves of the cursor alone.
pub(crate) type FrameCounts = [u64; 4];

/// The state of the ticker.
#[derive(Debug)]
pub(crate) struct Ticker {
    /// When the next frame is due, while the ticker runs.
    next: Option<ScheduleTime>,
    /// A poke keeps the frames going until this time.
    active_until: ScheduleTime,
    /// A part listens to its input (armed or monitored).
    listening: bool,
    /// The least time between two frames: 1000 / `paw.opt.fps` ms.
    frame: Duration,
    /// Frames in a row that changed no cell.
    still: u32,
    /// The counts of frames at the last tick.
    last_frames: Option<FrameCounts>,
    /// The song played at the last look.
    was_playing: bool,
}

impl Default for Ticker {
    fn default() -> Self {
        Self {
            next: None,
            active_until: ScheduleTime::ZERO,
            listening: false,
            frame: Duration::from_secs(1) / 60,
            still: 0,
            last_frames: None,
            was_playing: false,
        }
    }
}

impl Ticker {
    /// When the next frame is due, while the ticker runs.
    pub(crate) fn due(&self) -> Option<ScheduleTime> {
        self.next
    }

    /// The least time between two frames.
    pub(crate) fn frame(&self) -> Duration {
        self.frame
    }

    /// At most `fps` frames a second from now on, from 1 to 1000.
    pub(crate) fn set_fps(&mut self, fps: f64) {
        let fps = if fps.is_nan() { 60.0 } else { fps.clamp(1.0, 1000.0) };
        self.frame = Duration::from_secs_f64(1.0 / fps);
    }

    /// Something moves now: the song plays, a view animates, a part
    /// listens, or a poke.
    pub(crate) fn active(&self, moves: Moves, now: ScheduleTime) -> bool {
        moves.playing || moves.busy.animating || self.listening || now < self.active_until
    }

    fn moving(&self, moves: Moves, now: ScheduleTime) -> bool {
        moves.shown && self.active(moves, now)
    }

    /// Only a poke keeps the frames going.
    fn only_poked(&self, moves: Moves) -> bool {
        !moves.playing && !moves.busy.counting && !moves.busy.animating && !self.listening
    }

    /// Start the frames, unless they run or nothing moves.
    pub(crate) fn wake(&mut self, moves: Moves, now: ScheduleTime) {
        if self.next.is_none() && self.moving(moves, now) {
            self.next = Some(now + self.frame);
        }
    }

    /// Keep the frames going for `time` from `now`.
    pub(crate) fn poke(&mut self, time: Duration, moves: Moves, now: ScheduleTime) {
        self.active_until = self.active_until.max(now + time);
        self.still = 0;
        self.wake(moves, now);
    }

    /// A part listens to its input, or the last one stopped: the frames
    /// start, or go on a moment.
    pub(crate) fn listen(&mut self, listening: bool, moves: Moves, now: ScheduleTime) {
        self.listening = listening;
        self.poke(AFTER_STOP, moves, now);
    }

    /// What a turn changed: the song started (the frames start) or stopped
    /// (they go on while the meters fall).
    pub(crate) fn look(&mut self, moves: Moves, now: ScheduleTime) {
        let started = moves.playing && !self.was_playing;
        let stopped = !moves.playing && self.was_playing;
        self.was_playing = moves.playing;
        if started {
            self.wake(moves, now);
        } else if stopped {
            self.poke(AFTER_STOP, moves, now);
        }
    }

    /// The frame due at `now`: true when the kernel draws the live parts.
    /// `frames` are the counts of frames now, and `meters_up` tells
    /// whether a meter is still lit (asked only at the end of a poke).
    pub(crate) fn tick(&mut self, moves: Moves, now: ScheduleTime, frames: FrameCounts, meters_up: impl FnOnce() -> bool) -> bool {
        if self.next.is_none_or(|due| due > now) {
            return false;
        }
        self.next = None;
        if now + self.frame >= self.active_until && moves.shown && self.only_poked(moves) && meters_up() {
            self.active_until = now + 2 * self.frame;
        }
        if !self.moving(moves, now) {
            return false;
        }
        let unchanged = self.last_frames.replace(frames).is_some_and(|before| {
            let drawn = frames[1] - before[1];
            frames[0] == before[0] && frames[3] == before[3] && drawn > 0 && frames[2] - before[2] == drawn
        });
        self.still = if unchanged { self.still + 1 } else { 0 };
        if self.still >= STILL_TICKS && self.only_poked(moves) {
            self.active_until = ScheduleTime::ZERO;
            self.still = 0;
            return false;
        }
        let wait = if self.still >= STILL_TICKS { self.frame.max(SLOW) } else { self.frame };
        self.next = Some(now + wait);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> ScheduleTime {
        ScheduleTime::from_start(Duration::from_millis(ms))
    }

    const PLAYING: Moves = Moves { shown: true, playing: true, busy: Busy { counting: false, animating: false } };
    const STOPPED: Moves = Moves { shown: true, playing: false, busy: Busy { counting: false, animating: false } };

    #[test]
    fn the_song_starts_the_frames_at_the_frame_rate() {
        let mut ticker = Ticker::default();
        ticker.set_fps(50.0);
        ticker.look(PLAYING, at(0));
        assert_eq!(ticker.due(), Some(at(20)));
        assert!(!ticker.tick(PLAYING, at(19), [1, 0, 0, 0], || false), "not due yet");
        assert!(ticker.tick(PLAYING, at(20), [1, 0, 0, 0], || false));
        assert_eq!(ticker.due(), Some(at(40)));
    }

    #[test]
    fn no_frames_run_while_no_terminal_shows_the_screen() {
        let mut ticker = Ticker::default();
        ticker.look(Moves { shown: false, ..PLAYING }, at(0));
        assert_eq!(ticker.due(), None);
    }

    #[test]
    fn a_stop_keeps_the_frames_going_while_the_meters_fall_then_they_end() {
        let mut ticker = Ticker::default();
        ticker.set_fps(10.0);
        ticker.look(PLAYING, at(0));
        ticker.look(STOPPED, at(50));
        let mut now = 100;
        let mut frames = 0;
        while ticker.tick(STOPPED, at(now), [1, frames, 0, 0], || false) {
            frames += 1;
            now += 100;
        }
        assert_eq!(now, 1600, "the frames end after the time of a stop");
        ticker.poke(Duration::from_millis(200), STOPPED, at(now));
        assert!(ticker.tick(STOPPED, at(now + 100), [1, frames, 0, 0], || true), "a poke wakes it");
        assert!(ticker.tick(STOPPED, at(now + 200), [1, frames + 1, 0, 0], || true), "a lit meter keeps it past its poke");
    }

    #[test]
    fn frames_that_change_nothing_slow_the_ticker_and_end_a_poke() {
        let mut ticker = Ticker::default();
        ticker.set_fps(100.0);
        ticker.listen(true, STOPPED, at(0));
        let mut now = 10;
        for n in 0..=STILL_TICKS {
            assert!(ticker.tick(STOPPED, at(now), [1, u64::from(n), u64::from(n), 0], || false));
            now += 10;
        }
        assert_eq!(ticker.due(), Some(at(now - 10) + SLOW), "a listening part goes on, slower");
        let mut ticker = Ticker::default();
        ticker.set_fps(100.0);
        ticker.poke(Duration::from_secs(60), STOPPED, at(0));
        let mut now = 10;
        let mut n = 0;
        while ticker.tick(STOPPED, at(now), [1, n, n, 0], || false) {
            n += 1;
            now += 10;
        }
        assert_eq!(n, u64::from(STILL_TICKS), "a poke ends after frames that change nothing");
    }
}
