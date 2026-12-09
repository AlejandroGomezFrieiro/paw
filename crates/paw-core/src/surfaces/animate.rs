//! The animations of views over their surfaces (`paw.surface.animate`):
//! the rate of each, the strikes of the frames that ran over their
//! budget, and which windows a frame of an animation draws.

use std::collections::{HashMap, VecDeque};

use paw_scene::cells::Cells;

use crate::grid::Rect;
use crate::view_state::{SeatId, WindowId};

use super::{SurfaceKey, Surfaces};

/// The frames that a strike counts in.
const STRIKE_FRAMES: u64 = 30;
/// The strikes in [`STRIKE_FRAMES`] frames that stop an animation.
const STRIKES: usize = 3;
/// How early in ms a window is due: a frame of the ticker comes at a
/// whole count of nanoseconds, a little before the due time in ms.
const EARLY: f64 = 0.5;

/// How one call of an animation went, as Lua measured it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Outcome {
    /// It gave its layer in its budget.
    Drew,
    /// It gave its layer over its budget: a strike.
    Over,
    /// It ran over four times its budget and was stopped.
    Long,
    /// It gave an error.
    Failed,
}

/// Why an animation stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    /// Three frames of thirty ran over the budget.
    Strikes,
    /// One frame ran over four times the budget.
    Long,
    /// One frame gave an error.
    Failed,
}

/// What a frame of an animation does with its call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Draw the layer that the call gave.
    Draw,
    /// Draw no new layer: the call ran over its budget.
    Skip,
    /// Stop the animation.
    Stop(Stop),
}

/// The strikes of an animation: the frames of the last thirty that ran
/// over their budget.
#[derive(Debug, Default)]
pub(crate) struct Strikes {
    frame: u64,
    /// The time of the frame that the last call belonged to, in ms.
    at: Option<f64>,
    over: VecDeque<u64>,
}

impl Strikes {
    /// The verdict on a call that went as `outcome` in the frame of the
    /// time `at` (ms). Calls of one frame, one for each window, count as one
    /// frame and give at most one strike.
    pub(crate) fn judge(&mut self, outcome: Outcome, at: f64) -> Verdict {
        if self.at != Some(at) {
            self.frame += 1;
            self.at = Some(at);
        }
        while self.over.front().is_some_and(|&at| at + STRIKE_FRAMES <= self.frame) {
            self.over.pop_front();
        }
        match outcome {
            Outcome::Drew => Verdict::Draw,
            Outcome::Long => Verdict::Stop(Stop::Long),
            Outcome::Failed => Verdict::Stop(Stop::Failed),
            Outcome::Over => {
                if self.over.back() != Some(&self.frame) {
                    self.over.push_back(self.frame);
                }
                if self.over.len() >= STRIKES { Verdict::Stop(Stop::Strikes) } else { Verdict::Skip }
            }
        }
    }
}

/// An animation of a view: its rate and its strikes.
#[derive(Debug)]
pub(crate) struct Animation {
    /// The least time between two calls, in ms.
    pub every: f64,
    pub strikes: Strikes,
}

/// The animations of the views, and the layer of each window.
#[derive(Debug, Default)]
pub(crate) struct Animations {
    by_view: HashMap<String, Animation>,
    /// When each window of an animation is due next, in ms of the clock.
    next: HashMap<SurfaceKey, f64>,
    /// The layer that the last call gave each window.
    pub(super) layers: HashMap<SurfaceKey, Cells>,
}

impl Surfaces {
    /// Animate `view` at most `fps` frames a second, or stop with 0.
    pub(crate) fn animate(&mut self, view: &str, fps: f64) {
        if fps > 0.0 {
            self.animations.by_view.insert(view.to_owned(), Animation { every: 1000.0 / fps, strikes: Strikes::default() });
        } else {
            self.stop_animation(view);
        }
    }

    /// Stop the animation of `view`: its layers go.
    pub(crate) fn stop_animation(&mut self, view: &str) {
        self.animations.by_view.remove(view);
        let keys: Vec<SurfaceKey> = self.windows.iter().filter(|(_, window)| window.view == view).map(|(key, _)| *key).collect();
        for key in keys {
            self.animations.next.remove(&key);
            if self.animations.layers.remove(&key).is_some() {
                self.moved.insert(key);
            }
        }
    }

    /// The windows of animations in the last whole frame of `seat` with a
    /// cell that no later window covers: the window, the view and the area
    /// of each.
    fn shown_animations(&self, seat: SeatId) -> impl Iterator<Item = (WindowId, &str, Rect)> {
        let list = self.shown.get(&seat).map_or(&[][..], Vec::as_slice);
        list.iter().enumerate().filter_map(move |(at, shown)| {
            let window = shown.surface?;
            let shows = self.animations.by_view.contains_key(&shown.view) && shows_a_cell(shown.area, list[at + 1..].iter().map(|later| later.area));
            shows.then_some((window, shown.view.as_str(), shown.area))
        })
    }

    /// True when a window of an animation shows a cell in the last whole
    /// frame of a seat: the ticker runs for it.
    pub(crate) fn animating(&self) -> bool {
        !self.animations.by_view.is_empty() && self.shown.keys().any(|&seat| self.shown_animations(seat).next().is_some())
    }

    /// True when the view `view` has an animation.
    pub(crate) fn is_animated(&self, view: &str) -> bool {
        self.animations.by_view.contains_key(view)
    }

    /// The windows of animations that show a cell in a seat and are due at
    /// `now` (ms), by seat: the key, the view and the area of each. Each is
    /// due next a frame of its view later.
    pub(crate) fn due_animations(&mut self, now: f64) -> Vec<(SurfaceKey, String, Rect)> {
        let mut seats: Vec<SeatId> = self.shown.keys().copied().collect();
        seats.sort_unstable();
        let mut due = Vec::new();
        for seat in seats {
            let shown: Vec<(WindowId, String, Rect)> = self.shown_animations(seat).map(|(window, view, area)| (window, view.to_owned(), area)).collect();
            for (window, view, area) in shown {
                let Some(every) = self.animations.by_view.get(&view).map(|animation| animation.every) else { continue };
                let key = SurfaceKey { seat, window };
                let next = self.animations.next.entry(key).or_insert(now);
                if *next <= now + EARLY {
                    *next = now + every;
                    due.push((key, view, area));
                }
            }
        }
        due
    }

    /// Judge the call of the animation of `view` that went as `outcome`.
    /// Stop gives the reason the animation stopped.
    pub(crate) fn judge(&mut self, view: &str, outcome: Outcome, at: f64) -> Verdict {
        let Some(animation) = self.animations.by_view.get_mut(view) else { return Verdict::Skip };
        let verdict = animation.strikes.judge(outcome, at);
        if let Verdict::Stop(_) = verdict {
            self.stop_animation(view);
        }
        verdict
    }

    /// The window `key` shows the layer `cells` over its surface.
    pub(crate) fn put_layer(&mut self, key: SurfaceKey, cells: Cells) {
        self.animations.layers.insert(key, cells);
        self.moved.insert(key);
    }

    /// The window `key` closed: its layer goes.
    pub(super) fn forget_layer(&mut self, key: SurfaceKey) {
        self.animations.next.remove(&key);
        self.animations.layers.remove(&key);
    }
}

impl Animations {
    /// A seat that closed takes its layers away.
    pub(super) fn close_seat(&mut self, seat: SeatId) {
        self.next.retain(|key, _| key.seat != seat);
        self.layers.retain(|key, _| key.seat != seat);
    }
}

/// True when a cell of `area` is outside each of `later`.
fn shows_a_cell(area: Rect, later: impl Iterator<Item = Rect> + Clone) -> bool {
    (area.y..area.y + area.h).any(|y| {
        let mut spans: Vec<(i32, i32)> = later.clone().filter(|r| y >= r.y && y < r.y + r.h).map(|r| (r.x, r.x + r.w)).collect();
        spans.sort_unstable();
        let mut x = area.x;
        for (from, to) in spans {
            if from > x {
                break;
            }
            x = x.max(to);
        }
        x < area.x + area.w
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_strikes_in_thirty_frames_stop_an_animation_and_one_long_frame_stops_it_at_once() {
        let cases: &[(&[Outcome], Verdict)] = &[
            (&[Outcome::Over], Verdict::Skip),
            (&[Outcome::Over, Outcome::Drew], Verdict::Draw),
            (&[Outcome::Over, Outcome::Over, Outcome::Over], Verdict::Stop(Stop::Strikes)),
            (&[Outcome::Long], Verdict::Stop(Stop::Long)),
            (&[Outcome::Failed], Verdict::Stop(Stop::Failed)),
        ];
        for (outcomes, want) in cases {
            let mut strikes = Strikes::default();
            let got = (0_u32..).zip(outcomes.iter()).map(|(at, &outcome)| strikes.judge(outcome, f64::from(at))).last();
            assert_eq!(got, Some(*want), "after {outcomes:?}");
        }
    }

    #[test]
    fn a_strike_older_than_thirty_frames_counts_no_more() {
        let mut strikes = Strikes::default();
        let mut outcomes = vec![Outcome::Over, Outcome::Over];
        outcomes.extend(std::iter::repeat_n(Outcome::Drew, 28));
        outcomes.push(Outcome::Over);
        let got: Vec<Verdict> = (0_u32..).zip(outcomes.iter()).map(|(at, &outcome)| strikes.judge(outcome, f64::from(at))).collect();
        assert_eq!(got.last(), Some(&Verdict::Skip), "the first strike is 30 frames old");
    }

    #[test]
    fn the_windows_of_one_frame_give_one_strike() {
        let mut strikes = Strikes::default();
        let same: Vec<Verdict> = (0..3).map(|_| strikes.judge(Outcome::Over, 5.0)).collect();
        assert_eq!(same, [Verdict::Skip; 3], "three windows over budget in one frame");
        assert_eq!(strikes.judge(Outcome::Over, 6.0), Verdict::Skip, "the second strike");
        assert_eq!(strikes.judge(Outcome::Over, 7.0), Verdict::Stop(Stop::Strikes), "the third strike");
    }

    #[test]
    fn a_window_shows_a_cell_until_later_windows_cover_each_one() {
        let area = Rect { x: 0, y: 0, w: 10, h: 2 };
        let rows = [
            (vec![], true),
            (vec![Rect { x: 0, y: 0, w: 10, h: 2 }], false),
            (vec![Rect { x: 0, y: 0, w: 5, h: 2 }, Rect { x: 5, y: 0, w: 5, h: 2 }], false),
            (vec![Rect { x: 0, y: 0, w: 10, h: 1 }], true),
            (vec![Rect { x: 1, y: 0, w: 9, h: 2 }], true),
        ];
        for (later, want) in rows {
            assert_eq!(shows_a_cell(area, later.iter().copied()), want, "under {later:?}");
        }
    }
}
