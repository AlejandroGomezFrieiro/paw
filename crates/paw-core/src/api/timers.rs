//! `paw.api`: timers, the schedule clock, one turn of the loop, time
//! limits, and the kernel's quit, reload and log.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use mlua::{Function, Lua, Table};
use serde::Serialize;

use crate::clock::ScheduleTime;
use crate::kernel::Reactor;
use crate::watchdog::Watchdog;

use super::{LuaResult, Shared};

pub(crate) struct Timer {
    pub id: u64,
    /// When it fires, on the schedule clock (`Shared::clock`).
    pub due: ScheduleTime,
    pub repeat: Option<Duration>,
    /// Idle work (a job of `paw.slices` with `idle`, as the index of
    /// help): when it is due, it is not work that a wait of a test
    /// waits for (`paw.api.settle`, `paw.api.pending().quiet`).
    pub idle: bool,
    pub fire: Fire,
}

/// What a timer does when it fires.
#[derive(Clone)]
pub(crate) enum Fire {
    /// Run a Lua function. In the registry, not held as a `Function`: each
    /// Lua value that Rust holds takes a slot of a stack that has room for
    /// about 8000, and a script that never lets the timers fire can start
    /// more than that.
    Lua(Rc<mlua::RegistryKey>),
    /// Stop the note `pitch` that the kernel played on the part `part`.
    NoteOff { part: crate::model::Id, pitch: u8 },
    /// Draw the whole screen when the keys that `seat` typed still wait
    /// and their hint is due: the list of the keys that can follow shows.
    /// Keys that ran before the hint was due ask for no frame.
    Hint { seat: crate::view_state::SeatId },
}

/// The timers that Lua started, and the id of the next one.
#[derive(Default)]
pub(crate) struct Timers {
    pub queue: RefCell<Vec<Timer>>,
    pub next_id: Cell<u64>,
    /// One-shot timers that the cap of the Lua heap refused: they wait,
    /// with their ids, until the heap is under its cap ([`hold_timer`]).
    pub held: RefCell<Vec<Timer>>,
    /// The waits that hold every timer until they end (`paw.api.wait`
    /// with `timers` false): none fires, and the time passes.
    paused: Cell<u32>,
}

impl Timers {
    /// Hold every timer until the guard drops.
    pub(crate) fn pause(&self) -> Paused<'_> {
        self.paused.set(self.paused.get() + 1);
        Paused(self)
    }

    /// Whether a wait holds the timers.
    pub(crate) fn paused(&self) -> bool {
        self.paused.get() > 0
    }
}

/// The timers wait while it lives ([`Timers::pause`]).
pub(crate) struct Paused<'a>(&'a Timers);

impl Drop for Paused<'_> {
    fn drop(&mut self) {
        self.0.paused.set(self.0.paused.get() - 1);
    }
}

/// Start a timer that runs `func` after `ms` milliseconds, and again each
/// `ms` with `repeat`. Gives its id.
fn push_timer(sh: &Shared, ms: f64, repeat: bool, idle: bool, fire: Fire) -> u64 {
    let id = sh.timers.next_id.get() + 1;
    sh.timers.next_id.set(id);
    let period = super::millis(ms);
    // A repeating timer with no period would starve everything else.
    let repeat = repeat.then(|| period.max(Duration::from_millis(1)));
    sh.timers.queue.borrow_mut().push(Timer { id, due: sh.clock.now() + period, repeat, idle, fire });
    id
}

/// Start a timer of the kernel that does `fire` once after `ms`
/// milliseconds.
pub(crate) fn start_timer(sh: &Shared, ms: f64, fire: Fire) {
    push_timer(sh, ms, false, false, fire);
}

/// The most sound that one `wait_blocks` plays: a count past it is a
/// mistake, which would keep the main loop busy for ever.
const MOST_BLOCKS_TIME: Duration = Duration::from_secs(60);

/// The timers due at `now`, with one-shot timers removed and repeating
/// ones moved on.
pub(crate) fn due_timers(shared: &Shared, now: ScheduleTime) -> Vec<Timer> {
    if shared.timers.paused() {
        return Vec::new();
    }
    let mut timers = shared.timers.queue.borrow_mut();
    let mut due = Vec::new();
    timers.retain_mut(|timer| {
        if timer.due > now {
            return true;
        }
        due.push(Timer { fire: timer.fire.clone(), ..*timer });
        match timer.repeat {
            Some(period) => {
                // Skip missed periods rather than firing in a burst.
                timer.due = (timer.due + period).max(now);
                true
            }
            None => false,
        }
    });
    due
}

/// A one-shot timer that the cap of the Lua heap refused waits, with its id,
/// until [`release_held_timers`]. A repeating timer comes again anyway.
pub(crate) fn hold_timer(shared: &Shared, timer: Timer) {
    if timer.repeat.is_none() {
        shared.timers.held.borrow_mut().push(timer);
    }
}

/// Whether held timers wait for a Lua heap that is no longer full
/// ([`release_held_timers`]).
pub(crate) fn held_timers_ready(shared: &Shared, lua: &mlua::Lua) -> bool {
    !shared.timers.held.borrow().is_empty() && !crate::lua_heap::of(lua).is_some_and(|heap| heap.still_full())
}

/// The held timers are due at `now` again, when the Lua heap of `lua` is
/// no longer full.
pub(crate) fn release_held_timers(shared: &Shared, lua: &mlua::Lua, now: ScheduleTime) {
    if !held_timers_ready(shared, lua) {
        return;
    }
    let held = std::mem::take(&mut *shared.timers.held.borrow_mut());
    shared.timers.queue.borrow_mut().extend(held.into_iter().map(|timer| Timer { due: now, ..timer }));
}

/// The work that is not done yet (`paw.api.pending`): what the next turn
/// does, what other threads and processes do now, and what waits for the
/// schedule clock.
#[derive(Clone, Debug, Default, PartialEq, Serialize, schemars::JsonSchema)]
pub(crate) struct Pending {
    /// The next turn has work: a timer is due, a message came, a delay
    /// ended. An idle timer is not work.
    pub ready: bool,
    /// Nothing is in flight, no helper process is at work, no plugin works
    /// or owes its new state (`plugins_busy`, `plugins_owe`), and the engine
    /// plays nothing that changes the state: only the timers are left, the
    /// ones due now (`ready`) and the ones that wait for the clock
    /// (`next_ms`). After `settle`, a timer due now is a job that looks
    /// again and again at no delay.
    pub quiet: bool,
    /// Milliseconds of schedule time until the next timer or settle delay
    /// is due; none when nothing waits for the clock.
    pub next_ms: Option<f64>,
    /// The work in flight on other threads and in other processes, by
    /// kind: `bakes`, `hashes`, `loads` (plugins), `renders`, `takes`
    /// (their writers), `preview`, `measures`. A kind with none is left out.
    pub in_flight: BTreeMap<&'static str, u32>,
    /// Timers due now that are work: the next turn fires them. An idle
    /// timer is not counted, as in `ready`.
    pub timers_due: usize,
    /// All the timers, also the ones that wait for the clock.
    pub timers: usize,
    /// Bakes that wait for their settle on the schedule clock.
    pub bakes_waiting: usize,
    /// Files changed outside paw that wait for their settle.
    pub files: usize,
    /// MIDI that came in from ports and is not heard yet.
    pub midi: usize,
    /// Helper processes at work: piped ones that have not closed their
    /// output, and others that still run.
    pub helpers: usize,
    /// The helpers that paw waits for: a program that has not answered
    /// what paw wrote to it, or one that works on its own until it ends.
    /// A language server that answered and waits for more is not counted.
    pub helpers_busy: usize,
    /// Plugins with a thread of their own at work now (a model that loads,
    /// an analysis): what it makes comes in a later block, so the stepped
    /// engine waits for it.
    pub plugins_busy: usize,
    /// Plugins that took a request (a model, a preset of their own) and
    /// have not shown their new state yet: their next blocks show it.
    pub plugins_owe: usize,
    /// How many times a turn found the result of a worker that did not
    /// ring the loop: it waited for the safety tick. A bug of that worker;
    /// the log names its kind.
    pub missed_wakes: u64,
}

impl Shared {
    /// The work that is not done yet.
    pub(crate) fn pending(&self, lua: &Lua) -> Pending {
        let now = self.clock.now();
        let (timers_due, timers) = {
            let timers = self.timers.queue.borrow();
            (timers.iter().filter(|t| !t.idle && t.due <= now).count(), timers.len())
        };
        let agenda = Reactor::new(self, lua).agenda(now);
        // To ask an attachment whether its plugin works takes the session
        // mutably. A caller that holds the session (a callback inside a
        // session call) gets the count of the plugins' threads only.
        let plugins_busy = match self.session.try_borrow_mut() {
            Ok(mut session) => session.plugins_busy(),
            Err(_) => self.session.borrow().plugin_threads_busy(),
        };
        let (in_flight, waiting, plays, plugins_owe) = {
            let session = self.session.borrow();
            (session.in_flight(now), session.waiting(), session.plays(), session.plugins_owe())
        };
        let mut in_flight: BTreeMap<&'static str, u32> = in_flight.into_iter().collect();
        let measures = u32::try_from(self.measures.count()).unwrap_or(u32::MAX);
        if measures > 0 {
            in_flight.insert("measures", measures);
        }
        // One borrow each: a struct literal keeps its temporaries to the end,
        // so two `borrow_mut` calls in it would clash.
        let midi = self.inbox.midi_waiting();
        let (helpers, helpers_busy) = {
            let mut io = self.io.borrow_mut();
            (io.working(), io.awaited())
        };
        Pending {
            ready: agenda.ready,
            quiet: agenda.in_flight == 0 && helpers == 0 && !plays && plugins_busy == 0 && plugins_owe == 0,
            next_ms: agenda.next_due.map(|due| super::as_ms(due - now)),
            in_flight,
            timers_due,
            timers,
            bakes_waiting: waiting.bakes,
            files: waiting.files,
            midi,
            helpers,
            helpers_busy,
            plugins_busy,
            plugins_owe,
            missed_wakes: self.waiter.missed.count(),
        }
    }
}

/// The records that the doc lines of this area name (`types.Pending`).
pub(super) fn named_types(generator: &mut schemars::SchemaGenerator) {
    generator.subschema_for::<crate::logging::Files>();
    generator.subschema_for::<Pending>();
}

pub(super) fn install(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    define! { lua, api, shared;
        // --- timers ---

        /// Start a timer: `func` runs after `ms` milliseconds, and again
        /// each `ms` when `repeat` is true. An `idle` timer is idle work (the
        /// collector): when it is due, a wait of a test
        /// (`settle`) does not wait for it, and `pending().quiet` holds.
        /// @return integer
        /// @param func function()
        fn timer_start(lua, sh, (ms, repeat, func, idle) => (f64, bool, Function, Option<bool>)) {
            let func = Rc::new(lua.create_registry_value(func)?);
            Ok(push_timer(&sh, ms, repeat, idle.unwrap_or(false), Fire::Lua(func)))
        }
        /// @return nil
        fn timer_stop(_, sh, id => u64) {
            sh.timers.queue.borrow_mut().retain(|t| t.id != id);
            sh.timers.held.borrow_mut().retain(|t| t.id != id);
            Ok(())
        }
        /// The schedule time in milliseconds since paw started: the time
        /// that timers, delays and throttles wait for. In a test that runs
        /// with `paw --clock manual`, it moves only when the test waits. To
        /// measure how long work takes, use `real_ms`.
        /// @return number
        fn now(_, sh, () => ()) { Ok(sh.clock.now().as_ms()) }
        /// The time on the wall in milliseconds since paw started, for a
        /// budget of work or a deadline for another process. It moves also
        /// in a test. For a delay or a throttle, use `now`.
        /// @return number
        fn real_ms(_, sh, () => ()) { Ok(super::as_ms(sh.started.elapsed())) }
        /// @return nil
        fn sleep(_, _sh, ms => f64) {
            std::thread::sleep(super::millis(ms));
            Ok(())
        }
        /// Let `ms` milliseconds pass. Timers fire and events come, as between the
        /// key presses of a person. `sleep` stops all of that. A script that waits
        /// for the result of a timer uses `wait`. With `paw --clock manual`, the
        /// time passes at once: each timer fires in its order, at its own time.
        /// With `timers` false, no timer fires until the wait ends, so that
        /// nothing changes the project while a render in the foreground waits.
        /// Inside a key or a command, the wait leaves its undo step open.
        /// @param timers? boolean
        /// @return nil
        fn wait(lua, sh, (ms, timers) => (f64, Option<bool>)) {
            let _paused = (timers == Some(false)).then(|| sh.timers.pause());
            Reactor::new(&sh, lua).wait_for(super::millis(ms)).lua()
        }
        /// Whether the turn that runs now is nested in another: a key, a
        /// command or a timer that waits (`wait`). The end of a nested turn
        /// leaves the undo step to the outer turn.
        /// @return boolean
        fn turn_nested(_, sh, () => ()) { Ok(sh.nested_turn.get()) }
        /// Do one turn of the loop and return at once: fire the timers that are
        /// due, look after the plugins, take in MIDI and the output of helper
        /// processes, and close the undo step. No time passes.
        /// @return nil
        fn step(lua, sh, () => ()) {
            let _ = Reactor::new(&sh, lua).turn(sh.clock.now());
            Ok(())
        }
        /// On the stepped audio backend (`paw --audio step --clock manual`,
        /// the tests), let the time of `blocks` audio blocks pass: the clock
        /// moves to the end of the last of them, the timers due on the way
        /// fire, and the engine plays exactly that many blocks. Gives the
        /// number of blocks. On another backend or clock, and for more than
        /// 60 seconds of blocks, it is an error.
        /// @return integer
        fn wait_blocks(lua, sh, blocks => u64) {
            let end = sh.session.borrow().stepped_end_of(blocks);
            let Some(end) = end.filter(|_| sh.clock.is_manual()) else {
                return Err(mlua::Error::runtime(
                    "wait_blocks needs the stepped audio backend and the manual clock (paw --audio step --clock manual)",
                ));
            };
            let time = end - sh.clock.now();
            if time > MOST_BLOCKS_TIME {
                return Err(mlua::Error::runtime(format!(
                    "wait_blocks plays at most {} s of blocks, not {blocks} blocks",
                    MOST_BLOCKS_TIME.as_secs()
                )));
            }
            Reactor::new(&sh, lua).advance(time);
            Ok(blocks)
        }
        /// The work that is not done yet: whether the next turn has work
        /// (`ready`), whether only due times are left (`quiet`), the time
        /// until the next timer or delay is due (`next_ms`), the work in
        /// flight on other threads and processes by kind (`in_flight`), the
        /// timers, the bakes and changed files that wait for their settle,
        /// MIDI that came in, helper processes, the plugins that work on
        /// their own threads or owe their new state (`plugins_busy`,
        /// `plugins_owe`), and the wakes that a worker missed (`missed_wakes`).
        /// @return types.Pending
        fn pending(lua, sh, () => ()) { super::to_lua(lua, &sh.pending(lua)) }
        /// Turn the loop until nothing is ready and no work is in flight:
        /// the timers due now fire, and the loop waits for the bakes, the
        /// hashes, the plugin loads, the renders and the other work of
        /// threads and processes to end. No schedule time passes, and an
        /// idle timer is not waited for. Gives what `pending` gives then. It
        /// fails when work is still in flight after 30 seconds.
        /// @return types.Pending
        fn settle(lua, sh, () => ()) {
            let _ = Reactor::new(&sh, lua).settle().lua()?;
            super::to_lua(lua, &sh.pending(lua))
        }
        /// The schedule clock of the process: "manual" when it moves only
        /// when a script waits (`paw --clock manual`, the tests), else "wall".
        /// @return string
        fn clock(_, sh, () => ()) { Ok(if sh.clock.is_manual() { "manual" } else { "wall" }) }

        // --- kernel ---
        /// @return nil
        fn quit(_, sh, code => Option<i32>) {
            sh.quit.set(Some(code.unwrap_or(0)));
            Ok(())
        }
        /// @return nil
        fn reload(_, sh, () => ()) {
            sh.reload.set(true);
            Ok(())
        }
        /// Write a line to the log (`:log`) at `level`: "error", "warn",
        /// "info" (when not given), "debug" or "trace". Its target is `lua`.
        /// `paw.api.log_get` keeps the last 1000 lines too.
        /// @param level? string
        /// @return nil
        fn log(_, sh, (line, level) => (String, Option<String>)) {
            let word = level.as_deref().unwrap_or("info");
            let Some(level) = crate::logging::level_of(word) else {
                return Err(mlua::Error::runtime(format!(
                    "{word:?} is not a level: error, warn, info, debug or trace"
                )));
            };
            crate::logging::lua(level, &line);
            // The ring of `log_get` keeps what the log file takes by
            // default: a stream of detail does not push the rest out.
            if level <= tracing::Level::INFO {
                sh.keep(line);
            }
            Ok(())
        }
        /// Set the levels of the log, as `paw.opt.loglevel` holds them:
        /// `"info"`, or a level for each target, `"info,plugin=debug"`.
        /// Returns nil, or the levels that `PAW_LOG` set for this run and
        /// that stay. An error when the text is not a list of levels.
        /// @return string
        fn log_level(_, _sh, spec => String) {
            match crate::logging::set_levels(&spec).map_err(mlua::Error::runtime)? {
                crate::logging::LevelChange::Set => Ok(None),
                crate::logging::LevelChange::KeptEnv(kept) => Ok(Some(kept)),
            }
        }
        /// Whether `spec` is a list of levels for `paw.api.log_level`: nil,
        /// or what is wrong with it.
        /// @return string
        fn log_level_check(_, _sh, spec => String) {
            Ok(crate::logging::check_levels(&spec).err())
        }
        /// The files of the log: `current` (`paw.log` of this run),
        /// `previous` (the run before) and `stderr` (what plugins and
        /// libraries printed in this run). Each is nil in a run with no log
        /// file: a script writes none.
        /// @return types.LogFiles
        fn log_files(lua, _sh, () => ()) {
            super::to_lua(lua, &crate::logging::files())
        }
        /// Write the events of the flight recorder that the log file left
        /// out to it (`:log dump`). Returns how many, or nil in a run with
        /// no log file.
        /// @return integer
        fn log_dump(_, _sh, () => ()) {
            Ok(crate::logging::dump(":log dump"))
        }
    }
    install_limit(lua, api, shared)
}

/// The clock and the deadline of the time limit on Lua (`paw.limit`), and
/// the stall report.
fn install_limit(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    define! { lua, api, shared;
        /// The processor time in milliseconds that the thread of the kernel,
        /// which runs Lua, has used: the clock of the time limit on Lua
        /// (`paw.limit`). A wait of the kernel doesn't move it, and other
        /// programs on the computer change it much less than the time on the
        /// wall. On a system with no such clock, it's the time on the wall.
        /// @return number
        fn cpu_ms(_, sh, () => ()) { Ok(super::as_ms(sh.watchdog.now())) }
        /// The time limit on Lua (`paw.limit`). The arguments are the function to
        /// call when a callback runs too long, and the time when the current
        /// callback must return (on the clock of `cpu_ms`, nil when it returned).
        /// `limit_async` tells if paw finds an overrun inside compiled code too.
        /// @param func function()
        /// @return nil
        fn limit_hook(lua, _sh, func => Function) { Watchdog::set_hook(lua, func) }
        /// The function of `paw.limit` that runs each call of the kernel into
        /// Lua that is not free (`paw.api.kernel_entries`). It gets the name of
        /// the callback, true when the error goes to the caller, the handler
        /// of `paw._kernel`, and the arguments.
        /// @param func function(string, boolean, function)
        /// @return nil
        fn limit_runner(lua, _sh, func => Function) { lua.set_named_registry_value(super::calls::RUNNER_KEY, func) }
        /// A name starts a new callback, and a stall report gives that name
        /// (`limit_stall`).
        /// @param name? string
        /// @return nil
        fn limit_watch(_, sh, (deadline, name) => (Option<f64>, Option<mlua::LuaString>)) {
            match name {
                Some(name) => sh.watchdog.watch(deadline, Some(&name.to_str()?)),
                None => sh.watchdog.watch(deadline, None),
            }
            Ok(())
        }
        /// Report a callback that waits in the kernel for `ms` milliseconds
        /// on the wall and uses no processor time (`paw.opt.stall_ms`). 0
        /// turns the report off.
        /// @return nil
        fn limit_stall(_, sh, ms => f64) {
            sh.watchdog.set_stall(super::millis(ms));
            Ok(())
        }
        /// The stall report that the message line didn't show yet, once, or
        /// nil.
        /// @return string
        fn limit_stalled(_, sh, () => ()) { Ok(sh.watchdog.take_stall()) }
        /// When the current callback must return, on the clock of `cpu_ms`, or
        /// nil when no callback is watched. Work of the kernel inside a
        /// callback (a turn that it asks for, a job, a plugin) moves it on by
        /// the time that the work used.
        /// @return number
        fn limit_deadline(_, sh, () => ()) { Ok(sh.watchdog.deadline().map(super::as_ms)) }
    }
    Ok(())
}
