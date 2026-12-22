//! The reactor: one turn of the kernel's loop, and the one wait between
//! turns. `Kernel::run`, `paw.api.step` and `paw.api.wait` (on both clocks)
//! turn the loop only through [`Reactor::turn`], and a request of a
//! connection closes its turn through [`Reactor::close_turn`]. The order of
//! a turn is in `docs/reference/the-order-of-a-turn.md`.
//!
//! A turn, after the jobs that wait for it on the manual clock ran
//! (`crate::jobs`):
//!
//! 1. Messages: the input of the terminals, the requests and closes of
//!    connections, then the MIDI that came in and the output of helpers.
//! 2. Upkeep: the session looks after the engine, the plugins, the bakes,
//!    the renders and the watched files (`Session::idle`, the parts of
//!    `session/upkeep.rs`). The stepped engine first plays its blocks up
//!    to the time of the turn. Then a counter of the audio thread that
//!    went up (an xrun) is logged and asks for a frame.
//! 3. Timers: the Lua timers due at the time of the turn, in due order.
//! 4. Close: push the edits to the engine (the sync), run the jobs of
//!    extensions (none yet), and close the undo step. Between the two,
//!    when Lua has work there ([`crate::kernel::TurnEnd`]), deliver the
//!    events, run the edit hooks, and send the scenes and the state. A
//!    frame that made an event that a listener hears ends the turn again.
//! 5. Agenda: what is ready now, what is in flight, and when the next
//!    timer or delay is due.
//!
//! Between two turns the loop sleeps in one wait ([`Reactor::wait`]): until
//! a message comes or a worker rings (`crate::doorbell`), the next due
//! time, or a tick while a part has news that rings no bell. With nothing
//! ready, nothing in flight and nothing due, it sleeps with no limit.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_possible_wrap, reason = "debt: pay down")]

mod animate;
mod keys;
mod mouse;
mod reader;

use std::collections::HashMap;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use mlua::{FromLuaMulti, Function, IntoLuaMulti, Lua, LuaSerdeExt, Value as LuaValue};
use serde_json::Value;

use super::{Frontend, InputEvent, KernelMsg, told};
use crate::api::{self, Arrived, Cause, Entry, Shared};
use crate::bars::{Bar, Bars, Progress, paint_progress};
use crate::clock::{Agenda, ScheduleTime};
use crate::doorbell::Woken;
use crate::grid::{Caps, Color, Grid, Highlights, KernelPart, Rect, Style};
use crate::remote::{self, RemoteFrontend};
use crate::rpc::ClientId;

/// How long the loop sleeps at most while work is in flight: the safety
/// tick. A worker rings when its work ends; a result that a turn after
/// this tick finds with no ring is a missed wake, which is counted and
/// told (`paw.api.pending().missed_wakes`), and the suite fails on it.
const SAFETY_TICK: Duration = Duration::from_millis(250);

/// The most rounds of modifier jobs in one turn: a stack with more entries
/// of extension kinds than this goes on in the next turn.
const JOB_ROUNDS: usize = 8;

/// The turns at one instant of the manual clock before it moves on. A job
/// that looks again at no delay (`paw.defer(fn, 0)`) for a state that a
/// later timer makes is due at each turn: without this limit the clock
/// never gets to that timer.
const TURNS_AT_ONE_INSTANT: u32 = 1000;

/// The most schedule time between two turns while the engine is stepped
/// (about ten blocks): what it played is heard of, and a take is written,
/// before it plays more.
const AUDIO_TURN: Duration = Duration::from_millis(100);

/// The most wall time that a wait for work in flight takes: the manual
/// clock's wait for the writers of the takes that closed, and
/// `paw.api.settle`. A worker ends in milliseconds or seconds; one that
/// hangs does not stop the loop for ever.
const STALL: Duration = Duration::from_secs(30);

/// The request that first ends the turn of the terminal keys before it
/// (`frontend.sync`).
const SYNC_METHOD: &str = "frontend.sync";

/// What the kernel keeps for the terminals that show the screen and for
/// the connections: a turn reaches it also when a script turns the loop.
pub(crate) struct Desk {
    /// Everything showing the grid: the program's own terminal (as
    /// connection 0) and the terminals attached over connections, each
    /// drawn from its own seat at its own size.
    pub(super) frontends: Vec<(ClientId, Box<dyn Frontend>)>,
    /// Files being sent over connections (`file.*`).
    uploads: crate::upload::Uploads,
    /// What is played, sent to connections that listen (`monitor.*`).
    monitor: crate::monitor::Monitor,
    /// The frame each terminal was shown last, by connection (0 for the
    /// program's own), for drawing only its live parts again.
    kept: HashMap<ClientId, Kept>,
}

impl Desk {
    pub(super) fn new(clients: crate::rpc::Clients) -> Self {
        Self {
            frontends: Vec::new(),
            uploads: Default::default(),
            monitor: crate::monitor::Monitor::new(clients),
            kept: HashMap::new(),
        }
    }

    /// The frame that the terminal of `client` was shown last.
    pub(crate) fn shown(&self, client: ClientId) -> Option<&Grid> {
        self.kept.get(&client).map(|kept| &kept.grid)
    }

    /// The next frame of the terminal of `client` writes each cell again.
    pub(crate) fn repaint(&mut self, client: ClientId) {
        if let Some((_, frontend)) = self.frontends.iter_mut().find(|(id, _)| *id == client) {
            frontend.repaint();
        }
    }

    /// Show `progress` to each terminal over the frame that it was shown
    /// last, in place of its status row, else of its bottom row, with no
    /// call into Lua. A callback that runs long calls it
    /// (`paw.api.progress`): no frame of the loop is drawn until it
    /// returns. Gives how many frames it drew, one for each frame kept.
    /// The frames that the terminals keep now show the line: the next
    /// frame must be whole. A terminal that fails here goes to `warn`, and
    /// the next frame of the loop detaches it.
    pub(crate) fn show_progress(&mut self, progress: &Progress, highlights: &Highlights, warn: impl Fn(String)) -> u64 {
        for (client, kept) in &mut self.kept {
            let area = progress_row(&kept.grid);
            paint_progress(&mut kept.grid, highlights, area, progress);
            if let Some((_, frontend)) = self.frontends.iter_mut().find(|(id, _)| id == client)
                && let Err(err) = frontend.present(&kept.grid, kept.cursor)
            {
                warn(format!("frontend: {err:#}"));
            }
            kept.grid.clear_written();
        }
        u64::try_from(self.kept.len()).unwrap_or(u64::MAX)
    }
}

/// The row of `grid` that shows a line of progress: its status row, else
/// its bottom row.
fn progress_row(grid: &Grid) -> Rect {
    let status = KernelPart::Bar(Bar::Status);
    grid.live.iter().find(|part| part.kernel.as_ref() == Some(&status)).map_or(
        Rect { x: 0, y: i32::from(grid.height) - 1, w: i32::from(grid.width), h: 1 },
        |part| part.rect,
    )
}

/// A terminal's last frame, where its cursor was, and the rows along the
/// bottom as its seat described them.
#[derive(Default)]
struct Kept {
    grid: Grid,
    cursor: Option<(u16, u16)>,
    bars: Bars,
}

/// The kernel's state and its Lua state, lent for a piece of work: what
/// the loop of the program and a Lua callback that turns the loop
/// (`paw.api.step`) both have.
pub(crate) struct Reactor<'a> {
    shared: &'a Shared,
    lua: &'a Lua,
    /// The turns that a Lua callback asks for are not its own time: each
    /// callback in them has a limit of its own, and a wait for news in them
    /// is no stall.
    _outside: crate::watchdog::Outside,
}

impl<'a> Reactor<'a> {
    /// The reactor of a Lua callback that turns the loop (`paw.api.step`,
    /// `paw.api.wait`, `paw.api.input_keys`): Lua ran, so the next end of
    /// a turn calls its part in Lua.
    pub(crate) fn new(shared: &'a Shared, lua: &'a Lua) -> Self {
        shared.turn_end.lua_ran();
        Self::of_kernel(shared, lua)
    }

    /// The reactor of the loop of the program.
    pub(crate) fn of_kernel(shared: &'a Shared, lua: &'a Lua) -> Self {
        Self { shared, lua, _outside: crate::watchdog::nested_turn() }
    }

    /// One turn of the loop at `now` (see the order at the top of this
    /// module). Gives what is left to do after it. A turn inside a key is
    /// not the code of the key (`Inbox::runs_for`).
    pub(crate) fn turn(&self, now: ScheduleTime) -> Agenda {
        self.shared.inbox.runs_for(Cause::Kernel, || self.steps(now))
    }

    /// The steps of one turn.
    fn steps(&self, now: ScheduleTime) -> Agenda {
        // A turn inside a turn (a handler that waits) keeps the input and
        // the requests for the turn around it.
        let nested = self.shared.turning.replace(true);
        let outer_nested = self.shared.nested_turn.replace(nested);
        self.begin(now);
        self.run_stepped_jobs();
        let woken = self.shared.waiter.doorbell().take();
        self.take_messages(nested);
        let cursor_part = self.shared.view_state.borrow().instance_cursor().part;
        let news = {
            let mut session = self.shared.session.borrow_mut();
            session.set_load_cursor(cursor_part);
            session.idle()
        };
        self.note_missed_wakes(woken, news);
        self.watch_audio(now);
        self.fire_timers(now);
        self.end_turn();
        self.tick(now);
        // What is played goes to the connections that listen.
        let mut session = self.shared.session.borrow_mut();
        self.shared.desk.borrow_mut().monitor.keep_fed(&mut session);
        drop(session);
        self.shared.nested_turn.set(outer_nested);
        self.shared.turning.set(nested);
        self.agenda(now)
    }

    /// The frames that the kernel asks for by itself: the ticker
    /// (`crate::ticker`) while something moves, and the command row when
    /// its message goes.
    fn tick(&self, now: ScheduleTime) {
        let screen = &self.shared.screen;
        if self.shared.messages.borrow_mut().expire(now) {
            screen.kernel_live.set(true);
        }
        let moves = self.shared.moves();
        let mut ticker = screen.ticker.borrow_mut();
        ticker.look(moves, now);
        if ticker.tick(moves, now, screen.frames.get(), || self.shared.meters_up()) {
            screen.kernel_live.set(true);
            drop(ticker);
            self.animate(now);
        }
    }

    /// The jobs that wait for this turn on the manual clock run to their
    /// end, in order, before the turn takes the bells (`crate::jobs`).
    fn run_stepped_jobs(&self) {
        let jobs = self.shared.session.borrow().jobs().clone();
        jobs.run_queued();
    }

    /// Give the session the time of the turn: each "when" in it reads it.
    pub(crate) fn begin(&self, now: ScheduleTime) {
        self.shared.session.borrow_mut().set_now(now);
    }

    /// Step 1: the messages taken from the channel, in the order they
    /// came. In a nested turn only MIDI and helper output are heard: the
    /// input and the requests wait for the outer turn.
    fn take_messages(&self, nested: bool) {
        self.shared.inbox.take();
        if nested {
            self.shared.hear_midi();
            self.shared.inbox.drop_output();
        } else {
            // Not held while a message is handled: a handler may turn the
            // loop again.
            loop {
                let Some(arrived) = self.shared.inbox.next() else { break };
                let typed = arrived.msg.typed_in().is_some();
                let said_before = self.shared.messages.borrow().last_serial();
                self.handle(arrived);
                if typed && self.said_since(said_before) && self.shared.inbox.input_waits() {
                    break;
                }
            }
        }
        // `Output` only wakes the loop: what came waits in the queue of
        // its helper.
        self.shared.hear_output();
    }

    /// Whether a message came after the message `serial`. The input that
    /// said it ends the turn when more input waits: its frame shows the
    /// message, and its undo step closes, before the next input runs.
    fn said_since(&self, serial: u64) -> bool {
        self.shared.messages.borrow().last_serial() != serial
    }

    /// Step 3: the Lua timers due at `now`.
    fn fire_timers(&self, now: ScheduleTime) {
        api::release_held_timers(self.shared, self.lua, now);
        for timer in api::due_timers(self.shared, now) {
            let func = match &timer.fire {
                api::Fire::Lua(func) => self.lua.registry_value::<Function>(func),
                &api::Fire::NoteOff { part, pitch } => {
                    if let Err(err) = self.shared.session.borrow_mut().live_note_off(part, pitch) {
                        tracing::debug!("the note off of an audition: {err:#}");
                    }
                    continue;
                }
                &api::Fire::Hint { seat } => {
                    let now = self.shared.clock.now().as_ms();
                    if self.shared.keymap.borrow().seats.hint_due(seat, now) {
                        api::ask_redraw(self.shared, api::Redraw::Whole);
                    }
                    continue;
                }
            };
            match func.and_then(|func| api::try_call_kernel::<()>(self.lua, self.shared, Entry::Timer, func)) {
                Ok(None) => api::hold_timer(self.shared, timer),
                Ok(Some(())) => {}
                Err(err) => self.report("timer", err),
            }
        }
    }

    /// Finish a turn in which Lua ran outside the entries of the kernel
    /// (the start, a script, a request): [`Self::end_turn`] with its part
    /// in Lua.
    pub(crate) fn close_turn(&self) {
        self.shared.turn_end.lua_ran();
        self.end_turn();
    }

    /// Step 4: finish a turn. Push the edits to the engine, and when Lua
    /// has work ([`crate::kernel::TurnEnd`]) deliver the events they
    /// caused, run the edit hooks, send the scenes and the state, and
    /// give the kernel the keys of each seat in which Lua ran. Then close
    /// the undo step. A dry run left open is closed first, and the edits of
    /// the action of an input end with the sync: the rest of the turn is
    /// not the user. A nested turn (a handler that waits) only syncs and
    /// delivers: the undo step, the action and its dry run stay open for
    /// the outer turn, so one action stays one undo step.
    ///
    /// It is not the code of the request that it ends (`Inbox::runs_for`).
    pub(crate) fn end_turn(&self) {
        self.shared.inbox.runs_for(Cause::Kernel, || self.end_steps());
    }

    fn end_steps(&self) {
        let nested = self.shared.nested_turn.get();
        // a. The sync: the engine gets the edits, automation is written,
        // files are read ahead, the media is looked after.
        let left_open = {
            let mut session = self.shared.session.borrow_mut();
            let left_open = !nested && session.dry_run_close_left();
            session.push_edits();
            if !nested {
                session.user_action(false);
            }
            left_open
        };
        if left_open {
            self.shared.notify("a dry run was left open at the end of the turn: its edits are put back".into(), crate::messages::Level::Warn);
        }
        self.run_modifier_jobs();
        // c to e. In Lua, when it has work: deliver the events, the edit
        // hooks, the scenes and the state of the connections. The state
        // after moves of a cursor alone the kernel sends itself.
        let turn_end = &self.shared.turn_end;
        let screen = &self.shared.screen;
        match self.work() {
            crate::kernel::Work::Lua => {
                let seats = turn_end.take_seats();
                turn_end.calling();
                if let Err(err) = self.call::<()>(Entry::CloseTurn, seats) {
                    self.report("close_turn", err);
                }
                turn_end.called(screen.redraws.get(), screen.move_redraws.get());
            }
            crate::kernel::Work::Kernel => turn_end.called(screen.redraws.get(), screen.move_redraws.get()),
            crate::kernel::Work::None => {}
        }
        // f. The undo step.
        if !nested {
            self.shared.session.borrow_mut().checkpoint();
            self.shared.messages.borrow_mut().turn_closed();
        }
    }

    /// The end of a frame: a frame that scrolled a window, or made
    /// another event that a listener hears, ends the turn again, so that
    /// the listener hears it at the end of the turn of the frame.
    fn end_frame(&self) {
        let heard = self.shared.view_state.borrow_mut().take_heard();
        let more = !heard.events.is_empty() || heard.reshaped;
        self.shared.turn_end.keep(heard);
        if more {
            self.end_turn();
        }
    }

    /// Who does the work of the end of a turn. Takes what the view state
    /// tells into [`crate::kernel::TurnEnd`].
    fn work(&self) -> crate::kernel::Work {
        let shared = self.shared;
        let told = shared.view_state.borrow_mut().take_heard();
        shared.turn_end.keep(told);
        api::tell_surface_cursors(shared);
        let seat = shared.view_state.borrow().seat();
        let found = crate::kernel::turn_end::Found {
            events: shared.session.borrow().has_events(),
            done: shared.keymap.borrow().seats.has_done(seat),
            redraws: shared.screen.redraws.get(),
            moves: shared.screen.move_redraws.get(),
            heap: crate::lua_heap::of(self.lua).map_or(0, |heap| heap.in_use()),
        };
        shared.turn_end.work(found, || crate::frontend_state::send_move(shared))
    }

    /// Step 4b: the entries of modifier kinds of extensions that the sync
    /// collected run in Lua, which shares `paw.opt.modifier_limit` among
    /// them. Each result goes to the sync, which may find the next entry of
    /// a stack, until no job is left, none ran, or [`JOB_ROUNDS`] rounds
    /// ran. A job that did not run makes the agenda ready.
    fn run_modifier_jobs(&self) {
        for round in 0..JOB_ROUNDS {
            let jobs = self.shared.session.borrow().modifier_jobs();
            if jobs.is_empty() {
                return;
            }
            let count = jobs.len();
            let done = self
                .lua
                .to_value(&jobs)
                .and_then(|jobs| self.call::<LuaValue>(Entry::ModifierJobs, (jobs, round == 0)))
                .and_then(|done| self.lua.from_value::<Vec<crate::session::JobDone>>(done));
            let done = done.unwrap_or_else(|err| {
                self.report("modifier_jobs", err.clone());
                (0..count).map(|_| crate::session::JobDone::failed(err.to_string())).collect()
            });
            let mut session = self.shared.session.borrow_mut();
            if session.modifier_jobs_done(done) == 0 {
                return;
            }
            session.flush();
        }
    }

    /// The counters of the audio thread that went up: a warning each, at
    /// most one a second for each counter (audio_watch.rs), and a redraw,
    /// so that the status line and a frontend that watches show the new
    /// count in this turn and no timer looks for it.
    fn watch_audio(&self, now: ScheduleTime) {
        let values = self.shared.session.borrow().audio_counters();
        let rises = self.shared.audio_watch.borrow_mut().check(now, values);
        if !rises.is_empty() {
            api::ask_redraw(self.shared, api::Redraw::Whole);
        }
        for rise in rises {
            tracing::warn!(target: "audio", "{}: {} (+{})", rise.name, rise.value, rise.added);
        }
    }

    /// Looks for missed wakes. A worker sets its flag and then rings, so a
    /// turn that a safety tick woke can find the news before the ring. A job
    /// of the session that did not ring yet will ring (`crate::jobs`): the
    /// news of its kind is no suspect. The news of another kind that has no
    /// ring is only a suspect, and the next turn counts it when that turn
    /// takes no ring of the kind and no job of the kind is to ring. The
    /// count never goes down. To read it, take one turn first
    /// (`paw.api.step`). Limits, for a worker that is not a job: a ring
    /// that lags a whole turn counts as missed, and a ring of the same kind
    /// for other work in the next turn drops a real suspect (a lost warning
    /// only). Each kind is told once in the log.
    pub(super) fn note_missed_wakes(&self, woken: Woken, news: Woken) {
        let to_ring = self.shared.session.borrow().jobs().ringing();
        let waiter = &self.shared.waiter;
        let new = waiter.missed.note(woken, news, waiter.doorbell().peek(), to_ring);
        if !new.is_empty() {
            self.shared.log(tracing::Level::DEBUG, format!("missed wake: {new:?} came with no ring, and waited for the safety tick"));
        }
    }

    /// Step 5: what is ready at `now`, what is in flight, and the next time
    /// when a timer or a delay is due. An idle timer (a job of
    /// `paw.slices` with `idle`) that is due is not ready: it is due at
    /// `now`, so the loop turns again at once, and a wait of a test does
    /// not wait for it.
    pub(crate) fn agenda(&self, now: ScheduleTime) -> Agenda {
        let timers = if self.shared.timers.paused() {
            Agenda::default()
        } else {
            let timers = self.shared.timers.queue.borrow();
            let next_due = timers
                .iter()
                .filter_map(|t| if t.idle { Some(t.due.max(now)) } else { (t.due > now).then_some(t.due) })
                .min();
            let ready = timers.iter().any(|t| !t.idle && t.due <= now) || api::held_timers_ready(self.shared, self.lua);
            Agenda { ready, next_due, ..Agenda::default() }
        };
        let messages = Agenda {
            ready: !self.shared.inbox.is_empty(),
            ..Agenda::default()
        };
        let frames = Agenda {
            next_due: [self.shared.screen.ticker.borrow().due(), self.shared.messages.borrow().due()]
                .into_iter()
                .flatten()
                .map(|due| due.max(now))
                .min(),
            ..Agenda::default()
        };
        let measures = Agenda {
            in_flight: u32::try_from(self.shared.measures.count()).unwrap_or(u32::MAX),
            ..Agenda::default()
        };
        let session = self.shared.session.borrow();
        let jobs = Agenda { ready: session.modifier_jobs_count().0 > 0 || session.jobs().has_queued(), ..Agenda::default() };
        drop(session);
        let session = self.shared.session.borrow().agenda(now);
        // A delay of the session that is due now is work for the next turn.
        let session = Agenda {
            ready: session.ready || session.next_due.is_some_and(|due| due <= now),
            next_due: session.next_due.filter(|&due| due > now),
            ..session
        };
        timers | messages | frames | measures | jobs | session
    }

    /// The longest the loop may sleep at `now` before its next turn: until
    /// the next due time, at most a tick, and at most [`SAFETY_TICK`] while
    /// work is in flight. None: until a ring. Also gives whether the safety
    /// tick is the limit.
    pub(super) fn sleep_for(agenda: &Agenda, now: ScheduleTime) -> (Option<Duration>, bool) {
        if agenda.ready {
            return (Some(Duration::ZERO), false);
        }
        let due = agenda.next_due.map(|due| due - now);
        let safety = (agenda.in_flight > 0).then_some(SAFETY_TICK);
        let others = due.into_iter().chain(agenda.tick).min();
        let on_safety = safety.is_some_and(|safety| others.is_none_or(|other| safety < other));
        (others.into_iter().chain(safety).min(), on_safety)
    }

    /// The one wait of the loop: sleep until a message comes, a worker
    /// rings or `limit` passes (None: no limit), as the agenda allows.
    pub(crate) fn wait(&self, agenda: &Agenda, now: ScheduleTime, limit: Option<Duration>) -> Result<()> {
        let (sleep, on_safety) = Self::sleep_for(agenda, now);
        let on_safety = on_safety && limit.is_none_or(|limit| sleep.is_some_and(|sleep| sleep <= limit));
        self.sleep(sleep.into_iter().chain(limit).min(), on_safety)
    }

    /// Sleep in the waiter for at most `timeout`. A wait that ends on its
    /// time with no ring, when the time was the safety tick, makes the
    /// next turn look for missed wakes.
    fn sleep(&self, timeout: Option<Duration>, on_safety: bool) -> Result<()> {
        let woke = self.shared.waiter.wait(timeout).context("the wait of the loop")?;
        self.shared.waiter.missed.waited(!woke && on_safety);
        Ok(())
    }

    /// Turn the loop until nothing is ready and no work is in flight
    /// (`paw.api.settle`): the timers due now fire, the messages that came
    /// are handled, and the loop sleeps until the work of other threads
    /// and processes rings, at most a tick at a time. No schedule time
    /// passes. A job that is ready again and again (`paw.defer(fn, 0)` that
    /// looks for a state that a later timer makes) stops it after
    /// [`TURNS_AT_ONE_INSTANT`] turns. Fails when work is still in flight
    /// after [`STALL`] of wall time.
    #[expect(clippy::disallowed_methods, reason = "the stall guard: a budget of wall time for the work of other threads")]
    pub(crate) fn settle(&self) -> Result<Agenda> {
        let deadline = std::time::Instant::now() + STALL;
        let mut turns_here = 0;
        loop {
            let now = self.shared.clock.now();
            let agenda = self.turn(now);
            turns_here += 1;
            if agenda.ready && turns_here < TURNS_AT_ONE_INSTANT {
                continue;
            }
            if agenda.in_flight == 0 {
                return Ok(agenda);
            }
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                let in_flight = self.shared.session.borrow().in_flight(now);
                bail!("stalled: work in flight after {} s of wall time: {in_flight:?}", STALL.as_secs());
            }
            // A due time does not come while this waits: only the rings
            // and the ticks end the sleep.
            let tick = agenda.tick.map_or(SAFETY_TICK, |tick| tick.min(SAFETY_TICK));
            self.sleep(Some(tick.min(left)), tick == SAFETY_TICK)?;
        }
    }

    /// Let `by` of schedule time pass (`paw.api.wait`), with turns as the
    /// clock moves.
    pub(crate) fn wait_for(&self, by: Duration) -> Result<()> {
        if self.shared.clock.is_manual() {
            self.advance(by);
            Ok(())
        } else {
            self.wait_on_the_wall(by)
        }
    }

    /// Let `by` of schedule time pass on the manual clock: move the clock
    /// from one due time to the next, with a turn at each, so that each
    /// timer fires in its order and sees its own time. A stepped engine
    /// plays the blocks of that time in the turns.
    pub(crate) fn advance(&self, by: Duration) {
        let clock = &self.shared.clock;
        let target = clock.now() + by;
        let mut turns_here = 0;
        loop {
            let now = clock.now();
            let mut agenda = self.turn(now);
            if self.shared.session.borrow().takes_writing() > 0 {
                agenda = self.wait_for_take_writers(now);
            }
            // A turn can start a timer that is due at once (`paw.defer`).
            turns_here += 1;
            let timers_due = !self.shared.timers.paused() && self.shared.timers.queue.borrow().iter().any(|t| t.due <= now);
            if turns_here < TURNS_AT_ONE_INSTANT && timers_due {
                continue;
            }
            turns_here = 0;
            let mut next = agenda.next_due.filter(|&due| due > now);
            if self.shared.session.borrow().is_audio_stepped() {
                let audio = now + AUDIO_TURN;
                next = Some(next.map_or(audio, |due| due.min(audio)));
            }
            match next {
                Some(due) if due <= target => self.move_clock(due),
                _ => break,
            }
        }
        self.move_clock(target);
        let _ = self.turn(clock.now());
    }

    /// Wait on the wall clock while the writers of a take that closed
    /// write their files, with a turn at each ring at the same `now`: the
    /// take becomes clips before the manual clock moves on, so that a wait
    /// in song time for those clips (the doctor's recording) sees them.
    /// Gives the agenda of the last turn.
    #[expect(clippy::disallowed_methods, reason = "a budget of wall time for the writer threads of a take")]
    fn wait_for_take_writers(&self, now: ScheduleTime) -> Agenda {
        let deadline = std::time::Instant::now() + STALL;
        let mut agenda = self.agenda(now);
        while self.shared.session.borrow().takes_writing() > 0 {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            // A writer rings as it ends.
            if left.is_zero() || self.sleep(Some(SAFETY_TICK.min(left)), true).is_err() {
                break;
            }
            agenda = self.turn(now);
        }
        agenda
    }

    fn move_clock(&self, to: ScheduleTime) {
        // Only `advance` moves the clock, and only on the manual clock.
        let moved = self.shared.clock.advance_to(to);
        debug_assert!(moved.is_ok(), "the manual clock moves");
    }

    /// Let `by` of wall time pass, with a turn at each message and each
    /// due time, as the loop of the program does.
    fn wait_on_the_wall(&self, by: Duration) -> Result<()> {
        let clock = &self.shared.clock;
        let deadline = clock.now() + by;
        loop {
            let now = clock.now();
            let agenda = self.turn(now);
            if now >= deadline {
                return Ok(());
            }
            self.wait(&agenda, now, Some(deadline - now))?;
        }
    }

    /// Call one of the entry points the Lua runtime registers in `paw._kernel`.
    pub(crate) fn call<R: FromLuaMulti>(&self, entry: Entry, args: impl IntoLuaMulti) -> mlua::Result<R> {
        api::call_kernel(self.lua, self.shared, entry, args)
    }

    /// A Lua error that no one caught: an error in the log, which a
    /// process with no terminal also writes to its standard error.
    pub(crate) fn report(&self, what: &str, err: mlua::Error) {
        self.shared.log(tracing::Level::ERROR, format!("{what}: {err}"));
    }

    /// Make it `client`'s turn: what happens next happens in its seat (the
    /// instance's when it has none of its own). Lua takes what the commands
    /// of the kernel left in the seat that it leaves, in that seat, so the
    /// end of the turn in another seat has work in Lua.
    pub(crate) fn enter(&self, client: ClientId) {
        self.shared.screen.seat.set(client);
        let entered = &self.shared.seats.entered;
        if entered.get() == Some(client) {
            return;
        }
        let left = self.shared.view_state.borrow().seat();
        if self.shared.keymap.borrow().seats.has_done(left) {
            self.shared.turn_end.lua_ran();
        }
        match self.call::<()>(Entry::Seat, client) {
            Ok(()) => entered.set(Some(client)),
            Err(err) => {
                entered.set(None);
                self.report("seat", err);
            }
        }
    }

    /// A terminal's keys, pointer and size, in its own seat.
    fn input(&self, client: ClientId, event: InputEvent) {
        self.enter(client);
        if matches!(event, InputEvent::Key(_) | InputEvent::Mouse { .. } | InputEvent::Paste(_)) {
            self.shared.messages.borrow_mut().action_starts(matches!(event, InputEvent::Key(_)));
            self.shared.session.borrow_mut().user_action(true);
        }
        if let InputEvent::Mouse { kind, button, x, y, mods, .. } = &event {
            let seat = self.shared.view_state.borrow().seat();
            if self.kernel_mouse(seat, &mouse::Mouse { kind: *kind, button, x: *x, y: *y, mods }) {
                return;
            }
        }
        if matches!(event, InputEvent::Focus(false)) {
            let seat = self.shared.view_state.borrow().seat();
            self.shared.surfaces.borrow_mut().hold(seat, None);
        }
        if !matches!(event, InputEvent::Key(_) | InputEvent::CellSize(..)) {
            self.give_to_lua(self.shared.view_state.borrow().seat());
        }
        // A key asks for its own frame (`K.key` in paw/init.tl, or
        // `keys.rs`): the whole screen, or only the lines when it only
        // waits for the next key.
        let key = matches!(event, InputEvent::Key(_));
        let result = match event {
            InputEvent::Key(key) => self.key(key),
            InputEvent::Paste(text) => {
                let seat = self.shared.view_state.borrow().seat();
                self.call::<()>(api::cmdline_entry(self.lua, self.shared, seat, None), text)
            }
            InputEvent::Mouse {
                kind,
                button,
                x,
                y,
                mods,
                pixel,
            } => (|| {
                let event = self.lua.create_table()?;
                event.set("kind", kind.word())?;
                event.set("button", button)?;
                event.set("x", x)?;
                event.set("y", y)?;
                event.set("mods", mods)?;
                if let Some((px, py)) = pixel {
                    event.set("px", px)?;
                    event.set("py", py)?;
                }
                self.call::<()>(Entry::Mouse, event)
            })(),
            InputEvent::Resize(width, height) => {
                self.shared.screen.sizes.borrow_mut().insert(client, (width, height));
                self.shared.screen.grid.borrow_mut().resize(width, height);
                self.call::<()>(Entry::Resize, (width, height))
            }
            InputEvent::CellSize(width, height) => {
                if let Some(caps) = self.shared.screen.caps.borrow_mut().get_mut(&client) {
                    caps.cell = (width, height);
                }
                Ok(())
            }
            InputEvent::Focus(on) => self.call::<()>(Entry::Focus, on),
        };
        // A key whose Lua failed asked for nothing: the whole screen then.
        if !key || result.is_err() {
            self.shared.screen.dirty.set(true);
        }
        if let Err(err) = result {
            self.report("input", err);
        }
    }

    /// The calls that are the kernel's own business rather than Lua's: a
    /// connection becoming a terminal, typing into it, and leaving.
    fn remote_ui(&self, client: ClientId, method: &str, params: &Value) -> Result<Value> {
        match method {
            "ui.attach" => {
                let size = |v: &Value, default| v.as_u64().map_or(default, |n| n.clamp(1, 1000) as u16);
                let (width, height) = (size(&params[0], 80), size(&params[1], 24));
                let frontend = RemoteFrontend::new(client, self.shared.seats.clients.clone());
                {
                    let mut desk = self.shared.desk.borrow_mut();
                    desk.frontends.retain(|(id, _)| *id != client);
                    desk.frontends.push((client, Box::new(frontend)));
                }
                // What its terminal can show: without a word, cells only.
                self.shared.screen.caps.borrow_mut().insert(client, Caps::from_json(&params[2]));
                self.shared.screen.attached.set(true);
                // A seat of its own: its own cursor, mode and selection.
                if let Err(err) = self.call::<()>(Entry::SeatOpen, (client, "terminal")) {
                    self.report("seat_open", err);
                }
                self.input(client, InputEvent::Resize(width, height));
                Ok(Value::Bool(true))
            }
            "ui.input" => {
                if !self.shared.desk.borrow().frontends.iter().any(|(id, _)| *id == client) {
                    bail!("`ui.attach` first");
                }
                let event = remote::input_of(&params[0]).context("not an input event")?;
                // Lua may ask which terminal a key came from (`:detach`).
                self.shared.seats.input_from.set(client);
                self.input(client, event);
                self.shared.seats.input_from.set(0);
                Ok(Value::Null)
            }
            "ui.detach" => {
                self.detach(client);
                Ok(Value::Bool(true))
            }
            _ => bail!("no method `{method}`"),
        }
    }

    /// Stop showing the screen to a connection.
    fn detach(&self, client: ClientId) {
        let (removed, empty) = {
            let mut desk = self.shared.desk.borrow_mut();
            let before = desk.frontends.len();
            desk.frontends.retain(|(id, _)| *id != client);
            desk.kept.remove(&client);
            (desk.frontends.len() != before, desk.frontends.is_empty())
        };
        if removed {
            self.shared.seats.clients.push(client, "ui.detached", &Value::Null);
            self.shared.screen.sizes.borrow_mut().remove(&client);
            self.shared.screen.caps.borrow_mut().remove(&client);
            self.enter(0);
            if let Err(err) = self.call::<()>(Entry::SeatClose, (client, "terminal")) {
                self.report("seat_close", err);
            }
        }
        if empty {
            self.shared.screen.attached.set(false);
        }
    }

    /// A request of a connection to the Lua runtime (`eval`, `cmd`, the
    /// methods of paw/remote.tl), in the seat of `client`. It is one action,
    /// so it is a turn of its own: the turn closes before the answer goes.
    fn request(&self, client: ClientId, method: String, params: &Value) -> Result<Value> {
        // The barrier of a frontend (paw/remote.tl): the terminal keys taken
        // before it in this turn end their turn first. Their events go out,
        // their undo step closes, and what they changed is pushed before the
        // answer.
        if method == SYNC_METHOD {
            self.end_turn();
        }
        self.enter(client);
        // A command run over a connection may answer it (`:upload`, `:listen`).
        self.shared.seats.input_from.set(client);
        let result = (|| {
            let params = api::to_lua(self.lua, params)?;
            let value: Option<LuaValue> = api::try_call_kernel(self.lua, self.shared, Entry::Rpc, (method, params, client))?;
            let value = value.ok_or_else(|| mlua::Error::runtime(api::REFUSED_REQUEST))?;
            self.lua.from_value::<Value>(value)
        })()
        .map_err(|err| anyhow!(told(&err)));
        self.shared.seats.input_from.set(0);
        // The end of the turn, in the instance's seat as at the end of each
        // turn of `run`. A client that sends its next request at once gets
        // it in the same batch of messages, so without this its requests
        // shared one turn: one undo step, and no events until it paused.
        // The events are queued before the answer, so the client reads them
        // first.
        self.enter(0);
        self.end_turn();
        result
    }

    fn handle(&self, arrived: Arrived) {
        if arrived.msg.is_key() {
            self.shared.inbox.tx.key_count().taken();
        }
        self.shared.inbox.runs_for(arrived.cause(), || self.handle_message(arrived.msg));
    }

    fn handle_message(&self, msg: KernelMsg) {
        match msg {
            KernelMsg::Input(event) => self.input(0, event),
            KernelMsg::Midi(port, kind) => self.shared.session.borrow_mut().midi_event(port, kind),
            // What came waits in the queue of its helper: the end of step
            // 1 hears it.
            KernelMsg::Output => {}
            KernelMsg::Rpc {
                client,
                method,
                params,
                reply,
            } => {
                let result = if method.starts_with("ui.") {
                    self.remote_ui(client, &method, &params)
                } else if method.starts_with("file.") {
                    let (dir, own) = {
                        let session = self.shared.session.borrow();
                        (session.media_dir(), session.own_writes())
                    };
                    self.shared.desk.borrow_mut().uploads.call(client, &method, &params, &dir, &own)
                } else if method.starts_with("monitor.") {
                    let mut session = self.shared.session.borrow_mut();
                    self.shared.desk.borrow_mut().monitor.call(client, &method, &mut session)
                } else {
                    self.request(client, method, &params)
                };
                // The one place an error becomes the text a client sees.
                let _ = reply.send(result.map_err(|err| format!("{err:#}")));
            }
            KernelMsg::Gone(client) => {
                self.detach(client);
                {
                    let mut desk = self.shared.desk.borrow_mut();
                    desk.uploads.closed(client);
                    desk.monitor.closed(client, &mut self.shared.session.borrow_mut());
                }
                if let Err(err) = self.call::<()>(Entry::RpcClosed, client) {
                    self.report("rpc_closed", err);
                }
            }
        }
        self.enter(0);
        // A terminal that asked to leave (`:detach`) is let go.
        let leaving: Vec<ClientId> = self.shared.seats.detach.borrow_mut().drain(..).collect();
        for client in leaving {
            self.detach(client);
        }
    }

    /// A turn asked for a frame: whole, or of its live parts.
    fn frame_asked(&self) -> bool {
        let screen = &self.shared.screen;
        screen.dirty.get() || screen.live_dirty.get() || screen.kernel_live.get() || screen.moved.get().is_some() || screen.scrolled.get().is_some()
    }

    /// The frame that a turn asked for, as the loop of the program draws
    /// it after each turn.
    pub(crate) fn frame(&self) {
        if self.frame_asked() {
            self.render();
        }
    }

    /// The frame of each terminal that shows the screen drawn whole, or of
    /// the program's own terminal (connection 0) when none does, which is
    /// drawn and not shown. `paw.api.input_keys` draws it before its keys:
    /// the frame that waits, and a frame that an earlier frame does not
    /// change.
    pub(crate) fn whole_frame(&self) {
        self.shared.screen.dirty.set(true);
        self.render_on(self.showing_or_own());
    }

    /// The turns of one key of `paw.api.input_keys`, as the loop of the
    /// program takes them: a turn takes the key, then the turns that are
    /// ready at once run. A frame follows each turn that asked for one,
    /// also with no terminal (see [`Self::whole_frame`]). An error when
    /// the turns are still ready after [`TURNS_AT_ONE_INSTANT`] of them.
    pub(crate) fn turns_of_input(&self) -> Result<(), String> {
        for _ in 0..TURNS_AT_ONE_INSTANT {
            let agenda = self.turn(self.shared.clock.now());
            if self.frame_asked() {
                self.render_on(self.showing_or_own());
            }
            if !agenda.ready {
                return Ok(());
            }
        }
        Err(format!("still ready after {TURNS_AT_ONE_INSTANT} turns"))
    }

    /// `count` frames of the ticker as `paw.api.ui_ticks` draws them: the
    /// manual clock moves to each frame that the ticker asks for, with the
    /// turns of that time, and the frame is drawn also with no terminal.
    /// The frames end early when the ticker asks for no more.
    pub(crate) fn tick_frames(&self, count: u32) {
        for _ in 0..count {
            let now = self.shared.clock.now();
            let due = self.shared.screen.ticker.borrow().due();
            let Some(due) = due else { return };
            self.advance(due.max(now) - now);
            if self.frame_asked() {
                self.render_on(self.showing_or_own());
            }
        }
    }

    /// [`Self::showing`], or the program's own terminal (connection 0)
    /// when no terminal shows the screen.
    fn showing_or_own(&self) -> Vec<ClientId> {
        let clients = self.showing();
        if clients.is_empty() { vec![0] } else { clients }
    }

    /// The connections whose terminals show the screen (0 for the
    /// program's own).
    fn showing(&self) -> Vec<ClientId> {
        self.shared.desk.borrow().frontends.iter().map(|(id, _)| *id).collect()
    }

    /// Draw the screen on each terminal that shows it: only the live parts,
    /// unless something else asked for a frame.
    pub(crate) fn render(&self) {
        let clients = self.showing();
        if clients.is_empty() {
            self.shared.screen.dirty.set(false);
            self.shared.screen.moved.set(None);
            self.shared.screen.scrolled.set(None);
            self.shared.screen.live_dirty.set(false);
            self.shared.screen.kernel_live.set(false);
            return;
        }
        self.render_on(clients);
    }

    /// Draw the whole screen through Lua (`paw._kernel.render`). When Lua
    /// finds the Lua heap full, the frame drawn last stays, with the rows
    /// that the kernel draws over it. When Lua fails, the kernel draws the
    /// reason.
    fn draw_whole(&self, kept_cursor: Option<(u16, u16)>) {
        let over = crate::lua_heap::of(self.lua).is_some_and(|heap| heap.over_or_release());
        let last = over.then(|| self.shared.screen.grid.borrow().clone());
        self.shared.screen.grid.borrow_mut().clear();
        self.shared.screen.cursor.set(None);
        let result = api::render(self.lua, self.shared);
        if let Some(last) = last
            && crate::lua_heap::full(self.lua)
        {
            *self.shared.screen.grid.borrow_mut() = last;
            self.shared.screen.cursor.set(kept_cursor);
            api::bars_frame(self.shared);
        }
        if let Err(err) = result {
            // The Lua UI is broken, so the kernel draws the reason itself.
            let mut grid = self.shared.screen.grid.borrow_mut();
            grid.live.clear();
            let style = Style {
                fg: Some(Color::Indexed(9)),
                ..Style::default()
            };
            let clip = grid.rect();
            for (row, line) in format!("render failed: {err}").lines().enumerate() {
                grid.text(clip, 0, row as i32, line, style);
            }
        }
    }

    /// Draw the frame of a move of the cursor alone, or of a scroll or a
    /// zoom alone (`scrolls`), on the frame before. False when the frame
    /// must be drawn whole.
    fn moved_frame(&self, scrolls: bool) -> bool {
        if scrolls {
            return api::scroll_frame(self.shared);
        }
        if api::surface_move_frame(self.shared) {
            return true;
        }
        api::move_frame(self.lua, self.shared).unwrap_or_else(|err| {
            self.report("moved", err);
            false
        })
    }

    /// Draw the screen of each of `clients` from its own seat, and show it
    /// on its terminal when one shows the screen. Each frame passes here,
    /// so the end of the frame (`end_frame`) is here too.
    fn render_on(&self, clients: Vec<ClientId>) {
        let (moved, scrolled) = (self.shared.screen.moved.take(), self.shared.screen.scrolled.take());
        let dirty = self.shared.screen.dirty.get() || (moved.is_some() && scrolled.is_some());
        let moved = moved.filter(|_| !dirty);
        let scrolled = scrolled.filter(|_| !dirty);
        let live_only = !dirty && moved.is_none() && scrolled.is_none();
        let lua_asked = self.shared.screen.live_dirty.get();
        self.shared.screen.dirty.set(false);
        self.shared.screen.live_dirty.set(false);
        self.shared.screen.kernel_live.set(false);
        self.shared.screen.progress_shown.set(None);
        let mut gone = Vec::new();
        for client in clients {
            // Each terminal keeps the frame it was shown last, and is drawn
            // from its own seat, at its own size.
            let (width, height) = self.shared.screen.sizes.borrow().get(&client).copied().unwrap_or_else(|| {
                let grid = self.shared.screen.grid.borrow();
                (grid.width, grid.height)
            });
            let kept = self.shared.desk.borrow_mut().kept.remove(&client);
            let mut kept = kept.unwrap_or_else(|| Kept { grid: Grid::new(width, height), ..Kept::default() });
            if (kept.grid.width, kept.grid.height) != (width, height) {
                kept.grid.resize(width, height);
            }
            std::mem::swap(&mut *self.shared.screen.grid.borrow_mut(), &mut kept.grid);
            self.shared.screen.bars.swap(&kept.bars);
            let moves_here = moved == Some(client);
            let scrolls_here = scrolled == Some(client);
            let entered = self.shared.screen.seat.get() != client || !(live_only || moves_here || scrolls_here);
            if entered {
                self.enter(client);
            }
            let mut changed = true;
            let mut drawn_live = false;
            let mut drawn_move = false;
            let can_live = {
                let grid = self.shared.screen.grid.borrow();
                live_only && !grid.live.is_empty() && grid.strips.is_empty()
            };
            if (moves_here || scrolls_here) && !crate::lua_heap::full(self.lua) {
                self.shared.screen.cursor.set(kept.cursor);
                drawn_move = self.moved_frame(scrolls_here);
                if !drawn_move && !entered {
                    self.enter(client);
                }
            } else if crate::lua_heap::full(self.lua) {
                self.shared.screen.cursor.set(kept.cursor);
                api::bars_frame(self.shared);
                drawn_live = true;
                changed = self.shared.screen.grid.borrow().live_changed();
            } else if can_live {
                self.shared.screen.cursor.set(kept.cursor);
                match api::live_frame(self.lua, self.shared, lua_asked) {
                    Ok(done) => drawn_live = done,
                    Err(err) => self.report("render_live", err),
                }
                if drawn_live {
                    changed = self.shared.screen.grid.borrow().live_changed();
                }
            }
            let mut frames = self.shared.screen.frames.get();
            if drawn_move {
                frames[3] += 1;
            } else if drawn_live {
                frames[if changed { 1 } else { 2 }] += 1;
            } else {
                frames[0] += 1;
                self.draw_whole(kept.cursor);
            }
            self.shared.screen.frames.set(frames);
            if changed {
                api::give_twins(self.shared);
                let (grid, cursor) = (self.shared.screen.grid.borrow(), self.shared.screen.cursor.get());
                let mut desk = self.shared.desk.borrow_mut();
                let shown = desk.frontends.iter_mut().find(|(id, _)| *id == client);
                if let Some((_, frontend)) = shown
                    && let Err(err) = frontend.present(&grid, cursor)
                {
                    self.shared.log(tracing::Level::WARN, format!("frontend: {err:#}"));
                    // A terminal at the end of a connection that has closed.
                    if client != 0 {
                        gone.push(client);
                    }
                }
                drop(desk);
                drop(grid);
                self.shared.screen.grid.borrow_mut().clear_written();
            }
            self.shared.inbox.frame_shown(client);
            kept.cursor = self.shared.screen.cursor.get();
            std::mem::swap(&mut *self.shared.screen.grid.borrow_mut(), &mut kept.grid);
            self.shared.screen.bars.swap(&kept.bars);
            self.shared.desk.borrow_mut().kept.insert(client, kept);
        }
        if self.shared.screen.seat.get() != 0 {
            self.enter(0);
        }
        let moves = self.shared.moves();
        self.shared.screen.ticker.borrow_mut().wake(moves, self.shared.clock.now());
        for client in gone {
            self.detach(client);
        }
        self.end_frame();
    }
}
