//! Stops Lua that runs away, from outside it.
//!
//! A hook set in Lua for the length of every callback would do, but LuaJIT
//! does not call hooks from compiled code, so the code that needs watching
//! would have to be kept out of the compiler. Instead nothing is set while a
//! callback runs. A thread here knows when the callback must have returned
//! (`paw.limit` tells it), and only when that time has passed does it set a
//! hook, from outside, which LuaJIT is built to allow
//! (`LUAJIT_ENABLE_CHECKHOOK`, see `.cargo/config.toml`: compiled loops look
//! for a hook and leave to the interpreter when there is one). The hook calls
//! the Lua function `paw.limit` registered, which raises the error.
//!
//! The time is the processor time of the thread that runs Lua
//! ([`LimitClock`]), not the time on the wall. A wait of the kernel thread
//! (for a worker, a render, a helper process) costs it nothing, and other
//! processes on the machine change it much less than the wall clock. Kernel
//! work that is not Lua (a stepped job, a turn that a callback asks for, a
//! plugin host call) runs inside [`outside`]: its processor time does not
//! count either. This module keeps the only copy of the deadline:
//! `paw.limit` sets it and reads it.
//!
//! A callback that waits in the kernel (a lock, a pipe, a plugin that does
//! not return) uses no processor time, so its limit never passes, and a hook
//! cannot stop a thread that does not run. The thread here also keeps the
//! time on the wall: when the callback used no processor time for
//! `paw.opt.stall_ms`, it writes one stall report to the log (the callback,
//! the function of `paw.api` in which it waits, the time on the wall) and
//! keeps it for the message line ([`Watchdog::take_stall`]). It stops
//! nothing.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::cell::RefCell;
use std::ffi::c_int;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

use mlua::{Function, Lua, ffi};

/// LuaJIT was built to look for hooks in compiled code (`build.rs`).
pub(crate) const ASYNC: bool = cfg!(lua_checkhook);

/// The registry key of the Lua function the hook calls.
const HOOK_KEY: &std::ffi::CStr = c"paw.limit.hook";

/// In `deadline`: the kernel is gone and the thread should end.
const GONE: u64 = u64::MAX;

/// The longest the thread sleeps before it looks at the deadline again. A
/// deadline set later than the one it sleeps for is then seen in time, and a
/// deadline far in the future (`paw.api.limit_watch(2^53)`) does not keep
/// the thread asleep after it is taken away.
const LONGEST_NAP: Duration = Duration::from_secs(1);

/// The stall time before `paw.opt.stall_ms` sets it.
const STALL: Duration = Duration::from_secs(10);

/// A callback that uses less processor time than this share of the time on
/// the wall uses none: it waits.
const WAITS_BELOW: u32 = 100;

thread_local! {
    /// The watchdog of the Lua state that this thread runs, from `attach`
    /// to `detach`: what [`outside`] holds back.
    static WATCHING: RefCell<Option<Link>> = const { RefCell::new(None) };
}

struct StatePtr(*mut ffi::lua_State);
// SAFETY: only ever passed to `lua_sethook`, which LuaJIT allows from another thread, and
// only while the mutex around it is held and `detach` has not cleared it (so the state is
// alive).
unsafe impl Send for StatePtr {}

/// The clock of the time limit.
#[derive(Clone, Copy)]
enum LimitClock {
    /// The processor time of the thread that runs Lua, as a clock that
    /// another thread can read.
    Thread(libc::clockid_t),
    /// The time on the wall since `attach`: on a system that gives another
    /// thread no processor clock of the thread that runs Lua.
    Wall(Instant),
}

impl LimitClock {
    /// The clock of the calling thread: its processor time, else the time
    /// on the wall, with one line in the log.
    #[expect(
        clippy::disallowed_methods,
        reason = "the wall clock is the clock of the time limit where no processor clock is"
    )]
    fn of_this_thread() -> Self {
        if let Some(clock) = own_clock().filter(|&clock| time_of(clock).is_some()) {
            return Self::Thread(clock);
        }
        tracing::warn!(
            target: "kernel",
            "no processor clock of the Lua thread: the time limit on Lua counts the time on the wall"
        );
        Self::Wall(Instant::now())
    }

    /// The time of the clock, or `None` when it cannot be read (the thread
    /// of the clock is gone).
    fn now(self) -> Option<Duration> {
        match self {
            Self::Thread(clock) => time_of(clock),
            Self::Wall(start) => Some(start.elapsed()),
        }
    }

    /// The time of the clock in microseconds, as the deadline keeps it.
    fn micros(self) -> Option<u64> {
        self.now().map(micros_of)
    }
}

/// The Lua state that the watchdog interrupts, and the clock of the limit.
struct Watched {
    /// The Lua state to interrupt, or null between states.
    state: StatePtr,
    /// The clock of the thread that runs `state`, or `None` between states.
    clock: Option<LimitClock>,
}

struct Inner {
    watched: Mutex<Watched>,
    /// When the running callback must have returned, in microseconds of the
    /// clock of the limit, or 0 while nothing is being watched.
    deadline: AtomicU64,
    /// The deadline for which the thread set the hook: it does not set it
    /// again for the same deadline.
    fired: AtomicU64,
    /// The thread is parked with nothing to watch.
    parked: AtomicBool,
    /// The deadline for which the thread naps, or 0: a deadline set before
    /// it wakes the thread. [`GONE`] while it naps with no deadline.
    napping: AtomicU64,
    /// A callback runs, and kernel work ([`outside`]) holds its deadline
    /// back: the thread watches for a stall, not for the deadline.
    held: AtomicBool,
    /// How many callbacks started: a new one starts a new watch of a stall.
    callbacks: AtomicU64,
    /// The name of the running callback, for the stall report.
    name: Mutex<String>,
    /// The name of the callback whose deadline kernel work holds back: a
    /// callback inside the work gives it back to [`Inner::name`] when it
    /// returns.
    held_name: Mutex<String>,
    /// The function of `paw.api` that runs (null: none), from
    /// [`kernel_call`]. Each pointer is to a `'static` name.
    place: AtomicPtr<&'static str>,
    /// The stall time in microseconds (`paw.opt.stall_ms`), 0: off.
    stall: AtomicU64,
    /// The stall report that the message line did not show yet.
    report: Mutex<Option<String>>,
}

/// The state of a watchdog and its thread, which the thread that runs Lua
/// keeps too ([`WATCHING`]).
#[derive(Clone)]
struct Link {
    inner: Arc<Inner>,
    thread: Thread,
}

impl Link {
    /// The time of the clock of the limit in microseconds.
    fn micros(&self) -> Option<u64> {
        self.clock().and_then(LimitClock::micros)
    }

    /// The clock of the limit, or `None` between states.
    fn clock(&self) -> Option<LimitClock> {
        self.inner.watched.lock().expect("a thread panicked while it held the lock").clock
    }

    /// Watch for `micros` (0: nothing to watch), from the start. The
    /// thread wakes when it is parked, or naps for a later deadline (a
    /// shorter limit, `paw.limit.within`).
    fn set_deadline(&self, micros: u64) {
        self.inner.fired.store(0, Ordering::SeqCst);
        self.inner.deadline.store(micros, Ordering::SeqCst);
        if micros == 0 {
            return;
        }
        let napping = self.inner.napping.load(Ordering::SeqCst);
        if self.inner.parked.swap(false, Ordering::SeqCst) || (napping != 0 && micros < napping) {
            self.thread.unpark();
        }
    }

    /// Set whether kernel work holds the deadline of a callback back. The
    /// thread wakes when it is parked and has a callback to watch again.
    fn set_held(&self, held: bool) {
        self.inner.held.store(held, Ordering::SeqCst);
        if held && self.inner.parked.swap(false, Ordering::SeqCst) {
            self.thread.unpark();
        }
    }

    /// The name of the running callback, which the stall report gives.
    fn name(&self) -> std::sync::MutexGuard<'_, String> {
        self.inner.name.lock().expect("a thread panicked while it held the lock")
    }

    /// The name of the callback that kernel work holds ([`Inner::held_name`]).
    fn held_name(&self) -> std::sync::MutexGuard<'_, String> {
        self.inner.held_name.lock().expect("a thread panicked while it held the lock")
    }
}

pub(crate) struct Watchdog {
    link: Link,
}

unsafe extern "C-unwind" fn hook(state: *mut ffi::lua_State, _ar: *mut ffi::lua_Debug) {
    // SAFETY: LuaJIT calls this hook with the state that runs, on its own thread, so every
    // call below is on a live state with the stack it is allowed to use.
    unsafe {
        // Once is enough: the Lua side asks again if it wants watching on.
        ffi::lua_sethook(state, None, 0, 0);
        ffi::lua_getfield(state, ffi::LUA_REGISTRYINDEX, HOOK_KEY.as_ptr());
        if ffi::lua_type(state, -1) == ffi::LUA_TFUNCTION {
            // Raises when the callback has had its time; the error leaves
            // through here.
            ffi::lua_call(state, 0, 0);
        } else {
            ffi::lua_pop(state, 1);
        }
    }
}

/// The processor time of the calling thread, as a clock that another
/// thread can read. `None` where the system has no such clock.
#[cfg(any(target_os = "linux", target_os = "android", target_os = "freebsd"))]
fn own_clock() -> Option<libc::clockid_t> {
    let mut clock: libc::clockid_t = 0;
    // SAFETY: `pthread_self` is the calling thread, which is alive, and `clock` is a valid
    // place for the result.
    let failed = unsafe { libc::pthread_getcpuclockid(libc::pthread_self(), &raw mut clock) };
    (failed == 0).then_some(clock)
}

/// The processor time of the calling thread, as a clock that another
/// thread can read. `None` where the system has no such clock.
#[cfg(not(any(target_os = "linux", target_os = "android", target_os = "freebsd")))]
fn own_clock() -> Option<libc::clockid_t> {
    None
}

/// The time of `clock`, or `None` when it cannot be read (the thread of the
/// clock is gone).
fn time_of(clock: libc::clockid_t) -> Option<Duration> {
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `time` is a valid place for the result, and a clock that is not valid gives an
    // error, not a fault.
    let failed = unsafe { libc::clock_gettime(clock, &raw mut time) };
    let seconds = u64::try_from(time.tv_sec).ok()?;
    let nanos = u32::try_from(time.tv_nsec).ok()?;
    (failed == 0).then(|| Duration::new(seconds, nanos))
}

/// Kernel work that is not Lua, inside a Lua callback: while the guard
/// lives, the time of the limit does not count against the callback, and a
/// callback that runs inside it has a limit of its own. When the guard
/// goes, the deadline of the callback moves on by the time that the work
/// used. With no callback watched, or on a thread with no watchdog, it does
/// nothing.
#[must_use = "the work is outside the limit while the guard lives"]
pub(crate) struct Outside {
    held: Option<Held>,
}

/// The deadline that a guard of [`outside`] or [`nested_turn`] holds back,
/// and what it puts back.
struct Held {
    link: Link,
    /// The deadline of the callback, or 0 when kernel work held it already.
    deadline: u64,
    start: u64,
    was_held: bool,
    /// The name of the callback that held work around this one held, put
    /// back at the end.
    outer: String,
}

/// Start kernel work that is not Lua (see [`Outside`]). A stall in the work
/// is a stall of the callback.
pub(crate) fn outside() -> Outside {
    hold(true)
}

/// Start a turn of the loop that a callback asks for (`paw.wait`, `step`):
/// as [`outside`], but the turn waits for news by design, so its waits are
/// no stall. Each callback in it is watched as its own.
pub(crate) fn nested_turn() -> Outside {
    hold(false)
}

fn hold(watch_stall: bool) -> Outside {
    let Some(link) = WATCHING.with(|watching| watching.borrow().clone()) else {
        return Outside { held: None };
    };
    let deadline = link.inner.deadline.load(Ordering::SeqCst);
    let was_held = link.inner.held.load(Ordering::SeqCst);
    if deadline == GONE || (deadline == 0 && !was_held) {
        return Outside { held: None };
    }
    let start = if deadline == 0 {
        0
    } else {
        let Some(start) = link.micros() else { return Outside { held: None } };
        start
    };
    link.set_held(watch_stall);
    link.inner.deadline.store(0, Ordering::SeqCst);
    let name = link.name().clone();
    let outer = std::mem::replace(&mut *link.held_name(), name);
    Outside { held: Some(Held { link, deadline, start, was_held, outer }) }
}

impl Drop for Outside {
    fn drop(&mut self) {
        let Some(held) = self.held.take() else { return };
        let name = std::mem::replace(&mut *held.link.held_name(), held.outer);
        *held.link.name() = name;
        if held.deadline != 0 {
            let used = held.link.micros().unwrap_or(held.start).saturating_sub(held.start);
            held.link.set_deadline(held.deadline.saturating_add(used).min(GONE - 1));
        }
        held.link.set_held(held.was_held);
    }
}

/// A function of `paw.api` that runs: while the guard lives, a stall report
/// names it. The guard puts back the function that ran before.
pub(crate) struct KernelCall {
    was: Option<*mut &'static str>,
}

/// The function of `paw.api` named `place` starts (see [`KernelCall`]).
pub(crate) fn kernel_call(place: &'static &'static str) -> KernelCall {
    let pointer = std::ptr::from_ref(place).cast_mut();
    let was = WATCHING
        .with(|watching| watching.borrow().as_ref().map(|link| link.inner.place.swap(pointer, Ordering::Relaxed)));
    KernelCall { was }
}

impl Drop for KernelCall {
    fn drop(&mut self) {
        let Some(was) = self.was else { return };
        WATCHING.with(|watching| {
            if let Some(link) = watching.borrow().as_ref() {
                link.inner.place.store(was, Ordering::Relaxed);
            }
        });
    }
}

impl Watchdog {
    pub(crate) fn new() -> Self {
        let inner = Arc::new(Inner {
            watched: Mutex::new(Watched { state: StatePtr(std::ptr::null_mut()), clock: None }),
            deadline: AtomicU64::new(0),
            fired: AtomicU64::new(0),
            parked: AtomicBool::new(false),
            napping: AtomicU64::new(0),
            held: AtomicBool::new(false),
            callbacks: AtomicU64::new(0),
            name: Mutex::new(String::new()),
            held_name: Mutex::new(String::new()),
            place: AtomicPtr::new(std::ptr::null_mut()),
            stall: AtomicU64::new(micros_of(STALL)),
            report: Mutex::new(None),
        });
        let theirs = inner.clone();
        let handle = thread::Builder::new()
            .name("lua-watchdog".into())
            .spawn(move || watch(&theirs))
            .expect("starting the watchdog thread");
        Self { link: Link { inner, thread: handle.thread().clone() } }
    }

    /// Watch this Lua state from now on. Call on the thread that runs it,
    /// outside any coroutine.
    pub(crate) fn attach(&self, lua: &Lua) -> mlua::Result<()> {
        let mut main = std::ptr::null_mut();
        // SAFETY: the closure only copies the pointer of the state out; it touches nothing.
        unsafe { lua.exec_raw::<()>((), |state| main = state)? };
        self.link.set_deadline(0);
        self.link.set_held(false);
        *self.link.inner.watched.lock().expect("a thread panicked while it held the lock") =
            Watched { state: StatePtr(main), clock: Some(LimitClock::of_this_thread()) };
        WATCHING.with(|watching| *watching.borrow_mut() = Some(self.link.clone()));
        Ok(())
    }

    /// Stop watching, before the Lua state goes away.
    pub(crate) fn detach(&self) {
        self.link.set_deadline(0);
        self.link.set_held(false);
        *self.link.inner.watched.lock().expect("a thread panicked while it held the lock") =
            Watched { state: StatePtr(std::ptr::null_mut()), clock: None };
        WATCHING.with(|watching| *watching.borrow_mut() = None);
    }

    /// The Lua function to call when a callback has overrun.
    pub(crate) fn set_hook(lua: &Lua, func: Function) -> mlua::Result<()> {
        lua.set_named_registry_value(HOOK_KEY.to_str().expect("the key is UTF-8"), func)
    }

    /// The running callback must return by `ms` (on the clock of
    /// [`Watchdog::now`]), or `None` when it has returned. A `name` starts
    /// a new callback: the stall report gives the name. When a callback
    /// inside kernel work returns, the name of the held callback comes back.
    pub(crate) fn watch(&self, ms: Option<f64>, name: Option<&str>) {
        if let Some(name) = name {
            let mut kept = self.link.name();
            kept.clear();
            kept.push_str(name);
            drop(kept);
            self.link.inner.callbacks.fetch_add(1, Ordering::SeqCst);
        } else if ms.is_none() && self.link.inner.held.load(Ordering::SeqCst) {
            let held = self.link.held_name().clone();
            *self.link.name() = held;
        }
        self.link.set_deadline(deadline_micros(ms));
    }

    /// Report a callback that uses no processor time for `stall` on the
    /// wall (`paw.opt.stall_ms`). Zero turns the report off. The thread
    /// wakes, because it can nap for the stall time that it had before.
    pub(crate) fn set_stall(&self, stall: Duration) {
        self.link.inner.stall.store(micros_of(stall), Ordering::SeqCst);
        self.link.thread.unpark();
    }

    /// The stall report that the message line did not show yet, once.
    pub(crate) fn take_stall(&self) -> Option<String> {
        self.link.inner.report.lock().expect("a thread panicked while it held the lock").take()
    }

    /// When the running callback must return, on the clock of
    /// [`Watchdog::now`], or `None` when no callback is watched.
    pub(crate) fn deadline(&self) -> Option<Duration> {
        let micros = self.link.inner.deadline.load(Ordering::SeqCst);
        (micros != 0 && micros != GONE).then(|| Duration::from_micros(micros))
    }

    /// The time of the clock of the limit (`paw.api.cpu_ms`): the processor
    /// time of the thread that runs Lua, or the time on the wall where the
    /// system has no such clock. Zero before `attach`.
    pub(crate) fn now(&self) -> Duration {
        self.link.clock().and_then(LimitClock::now).unwrap_or_default()
    }
}

/// A deadline in milliseconds as the thread keeps it: microseconds, 0 for
/// none, and at least 1 for a time that passed. A huge or infinite time
/// stays below [`GONE`], so that no deadline ends the thread.
fn deadline_micros(ms: Option<f64>) -> u64 {
    ms.map_or(0, |ms| ((ms.max(0.0) * 1000.0) as u64).clamp(1, GONE - 1))
}

/// Microseconds as the thread keeps a time.
fn micros_of(time: Duration) -> u64 {
    u64::try_from(time.as_micros()).unwrap_or(GONE - 1)
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        self.link.inner.deadline.store(GONE, Ordering::SeqCst);
        self.link.thread.unpark();
    }
}

/// What the thread sees at one look at a running callback.
#[derive(Clone, Copy, Debug)]
struct Look {
    /// The deadline in microseconds of the clock of the limit, or 0 while
    /// kernel work holds it back.
    deadline: u64,
    /// The hook was set for this deadline already.
    fired: bool,
    /// The clock of the limit in microseconds.
    cpu: u64,
    /// The time on the wall since the thread started.
    wall: Duration,
    /// The count of callbacks that started, from [`Inner::callbacks`].
    callback: u64,
}

/// The last look at which the callback used processor time: a stall is
/// counted from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Progress {
    callback: u64,
    cpu: u64,
    wall: Duration,
    /// The stall since this look is reported.
    reported: bool,
}

impl Progress {
    fn at(look: Look) -> Self {
        Self { callback: look.callback, cpu: look.cpu, wall: look.wall, reported: false }
    }
}

/// What the thread does after a look.
#[derive(Debug, PartialEq, Eq)]
enum Decision {
    /// The deadline passed: set the hook.
    Fire,
    /// The callback used no processor time for this time on the wall:
    /// report it once.
    Report(Duration),
    /// Sleep this long, and look again.
    Nap(Duration),
}

/// The decision of the thread at `look`, with `progress` from the looks
/// before (`None` after the thread parked). `stall` is
/// `paw.opt.stall_ms`, zero for off. A callback that used at least one
/// [`WAITS_BELOW`]th of the time on the wall in processor time moves
/// `progress` on. The nap ends at the deadline, at the stall time, or after
/// [`LONGEST_NAP`]: the processor time of one thread does not move faster
/// than the wall, so the deadline cannot pass in the nap.
fn decide(look: Look, progress: &mut Option<Progress>, stall: Duration) -> Decision {
    if look.deadline != 0 && !look.fired && look.cpu >= look.deadline {
        return Decision::Fire;
    }
    let mut since = match *progress {
        Some(since) if since.callback == look.callback => since,
        _ => Progress::at(look),
    };
    let waited = look.wall.saturating_sub(since.wall);
    let used = Duration::from_micros(look.cpu.saturating_sub(since.cpu));
    if used.saturating_mul(WAITS_BELOW) >= waited {
        since = Progress::at(look);
    }
    let waited = look.wall.saturating_sub(since.wall);
    let watch_stall = !stall.is_zero() && !since.reported;
    if watch_stall && waited >= stall {
        since.reported = true;
        *progress = Some(since);
        return Decision::Report(waited);
    }
    *progress = Some(since);
    let mut nap = LONGEST_NAP;
    if look.deadline != 0 && !look.fired {
        nap = nap.min(Duration::from_micros(look.deadline - look.cpu));
    }
    if watch_stall {
        nap = nap.min(stall - waited);
    }
    Decision::Nap(nap)
}

/// Whether the thread has a callback to watch: a deadline is set, or kernel
/// work holds it back.
fn active(inner: &Inner, deadline: u64) -> bool {
    deadline != 0 || inner.held.load(Ordering::SeqCst)
}

/// The stall report: one line in the log now, and the text for the
/// message line when the callback returns.
fn report_stall(inner: &Inner, waited: Duration) {
    let name = inner.name.lock().expect("a thread panicked while it held the lock").clone();
    let name = if name.is_empty() { "a callback" } else { name.as_str() };
    let place = inner.place.load(Ordering::Relaxed);
    let place = if place.is_null() {
        "the kernel"
    } else {
        // SAFETY: `kernel_call` stores only pointers to `'static` names, and null.
        unsafe { *place }
    };
    let text = format!(
        "stall: {name} waited {:.1} s in {place} and used no processor time",
        waited.as_secs_f64()
    );
    tracing::warn!(target: "kernel", "{text}");
    *inner.report.lock().expect("a thread panicked while it held the lock") = Some(text);
}

#[expect(clippy::disallowed_methods, reason = "a stall is a time on the wall with no processor time")]
fn watch(inner: &Inner) {
    let born = Instant::now();
    let mut progress = None;
    loop {
        let deadline = inner.deadline.load(Ordering::SeqCst);
        if deadline == GONE {
            return;
        }
        if !active(inner, deadline) {
            inner.parked.store(true, Ordering::SeqCst);
            // A deadline set between the look and the flag would be missed.
            let again = inner.deadline.load(Ordering::SeqCst);
            if again != GONE && !active(inner, again) {
                thread::park();
            }
            inner.parked.store(false, Ordering::SeqCst);
            progress = None;
            continue;
        }
        let clock = inner.watched.lock().expect("a thread panicked while it held the lock").clock;
        let Some(cpu) = clock.and_then(LimitClock::micros) else {
            thread::sleep(LONGEST_NAP);
            continue;
        };
        let look = Look {
            deadline,
            fired: inner.fired.load(Ordering::SeqCst) == deadline,
            cpu,
            wall: born.elapsed(),
            callback: inner.callbacks.load(Ordering::SeqCst),
        };
        let stall = Duration::from_micros(inner.stall.load(Ordering::SeqCst));
        match decide(look, &mut progress, stall) {
            Decision::Fire => fire(inner, deadline),
            Decision::Report(waited) => report_stall(inner, waited),
            Decision::Nap(nap) => {
                // Callbacks come and go many times before one overruns: nap
                // through them and look at whichever is running afterwards.
                inner.napping.store(if deadline == 0 { GONE } else { deadline }, Ordering::SeqCst);
                if inner.deadline.load(Ordering::SeqCst) == deadline {
                    thread::park_timeout(nap);
                }
                inner.napping.store(0, Ordering::SeqCst);
            }
        }
    }
}

/// The time of `deadline` is up: the hook once for it. The Lua side reads
/// the deadline again, so a deadline that moved since is safe.
fn fire(inner: &Inner, deadline: u64) {
    if inner.fired.swap(deadline, Ordering::SeqCst) != deadline && ASYNC {
        let watched = inner.watched.lock().expect("a thread panicked while it held the lock");
        if !watched.state.0.is_null() {
            // SAFETY: the state is not null and the lock is held, so `detach` cannot clear
            // it and the state cannot go away before the call returns; `hook` has the
            // signature that LuaJIT calls.
            unsafe { ffi::lua_sethook(watched.state.0, Some(hook), ffi::LUA_MASKCOUNT, 1 as c_int) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_deadline_ends_the_thread() {
        for ms in [1e300, f64::INFINITY, 2f64.powi(64)] {
            assert_ne!(deadline_micros(Some(ms)), GONE, "{ms} ms");
        }
        assert_eq!(deadline_micros(None), 0, "no deadline");
        assert_eq!(deadline_micros(Some(-1.0)), 1, "a time that passed is still a deadline");
        assert_eq!(deadline_micros(Some(f64::NAN)), 1, "so is a time that is not a number");
    }

    /// Work on the thread that runs Lua, as much as a few milliseconds.
    fn work() {
        let mut sum = 0u64;
        for i in 0..10_000_000u64 {
            sum = sum.wrapping_add(std::hint::black_box(i));
        }
        std::hint::black_box(sum);
    }

    #[test]
    fn work_outside_the_limit_hides_the_deadline_and_moves_it_on() {
        let lua = Lua::new();
        let watchdog = Watchdog::new();
        watchdog.attach(&lua).expect("attach");
        watchdog.watch(Some(1e9), Some("a key"));
        let before = watchdog.deadline().expect("the deadline of the callback");
        {
            let _outside = outside();
            assert_eq!(watchdog.deadline(), None, "no deadline while the kernel works");
            watchdog.watch(Some(2e9), Some("a timer"));
            work();
            watchdog.watch(None, None);
        }
        let after = watchdog.deadline().expect("the deadline of the callback again");
        assert!(after > before, "the deadline moves on by the work: {before:?} to {after:?}");
        assert!(after < Duration::from_secs(2_000_000), "the deadline of a callback inside does not stay");
        watchdog.detach();
    }

    #[test]
    fn work_outside_a_callback_sets_no_deadline() {
        let lua = Lua::new();
        let watchdog = Watchdog::new();
        watchdog.attach(&lua).expect("attach");
        {
            let _outside = outside();
            work();
        }
        assert_eq!(watchdog.deadline(), None, "no callback, no deadline");
        watchdog.detach();
    }

    #[test]
    fn a_stall_in_kernel_work_names_the_callback_and_the_function_once() {
        let lua = Lua::new();
        let watchdog = Watchdog::new();
        watchdog.attach(&lua).expect("attach");
        watchdog.watch(Some(1e9), Some("the key j"));
        {
            let _outside = outside();
            let _call = kernel_call(&"paw.api.device_add");
            report_stall(&watchdog.link.inner, Duration::from_secs(12));
        }
        assert_eq!(
            watchdog.take_stall().as_deref(),
            Some("stall: the key j waited 12.0 s in paw.api.device_add and used no processor time"),
            "the report of the stall"
        );
        assert_eq!(watchdog.take_stall(), None, "the message line shows a report once");
        watchdog.detach();
    }

    #[test]
    fn a_callback_that_returns_inside_kernel_work_gives_the_name_back() {
        let lua = Lua::new();
        let watchdog = Watchdog::new();
        watchdog.attach(&lua).expect("attach");
        watchdog.watch(Some(1e9), Some("the key j"));
        {
            let _outside = outside();
            watchdog.watch(Some(2e9), Some("a timer"));
            watchdog.watch(None, None);
            report_stall(&watchdog.link.inner, Duration::from_secs(12));
        }
        assert_eq!(
            watchdog.take_stall().as_deref(),
            Some("stall: the key j waited 12.0 s in the kernel and used no processor time"),
            "a stall after the timer names the key"
        );
        watchdog.detach();
    }

    const SECOND: u64 = 1_000_000;
    const STALL: Duration = Duration::from_secs(10);

    /// A look at `wall` seconds, with `cpu` microseconds of processor time,
    /// at the deadline `deadline` (0: held back) of the callback `callback`.
    fn look(callback: u64, wall: u64, cpu: u64, deadline: u64) -> Look {
        Look { deadline, fired: false, cpu, wall: Duration::from_secs(wall), callback }
    }

    #[test]
    fn the_thread_fires_once_at_the_deadline_and_naps_until_it() {
        let mut progress = None;
        assert_eq!(decide(look(1, 0, 2_500, 2_500), &mut progress, STALL), Decision::Fire, "at the deadline");
        let fired = Look { fired: true, ..look(1, 0, 3_000, 2_500) };
        assert_eq!(decide(fired, &mut progress, STALL), Decision::Nap(LONGEST_NAP), "fired already");
        assert_eq!(
            decide(look(1, 0, 1_000, 2_500), &mut progress, STALL),
            Decision::Nap(Duration::from_micros(1_500)),
            "a near deadline"
        );
        assert_eq!(decide(look(1, 0, 0, GONE - 1), &mut progress, STALL), Decision::Nap(LONGEST_NAP), "a far deadline");
    }

    #[test]
    fn a_callback_that_waits_is_reported_once_at_the_stall_time() {
        let mut progress = None;
        let deadline = 2 * SECOND;
        assert_eq!(decide(look(1, 0, 0, deadline), &mut progress, STALL), Decision::Nap(LONGEST_NAP), "the start");
        assert_eq!(
            decide(look(1, 9, 5_000, deadline), &mut progress, STALL),
            Decision::Nap(Duration::from_secs(1)),
            "less than a hundredth of the wall in processor time is a wait: the nap ends at the stall time"
        );
        assert_eq!(
            decide(look(1, 10, 5_000, deadline), &mut progress, STALL),
            Decision::Report(Duration::from_secs(10)),
            "the stall time"
        );
        assert_eq!(
            decide(look(1, 30, 5_000, deadline), &mut progress, STALL),
            Decision::Nap(LONGEST_NAP),
            "one report for one stall"
        );
    }

    #[test]
    fn processor_time_or_a_new_callback_starts_the_stall_time_again() {
        let mut progress = None;
        decide(look(1, 0, 0, 2 * SECOND), &mut progress, STALL);
        decide(look(1, 5, SECOND / 10, 2 * SECOND), &mut progress, STALL);
        assert_eq!(
            decide(look(1, 12, SECOND / 10, 2 * SECOND), &mut progress, STALL),
            Decision::Nap(LONGEST_NAP),
            "a hundredth of the wall in processor time is work: no stall at 12 s"
        );
        assert_eq!(
            decide(look(2, 16, SECOND / 10, 2 * SECOND), &mut progress, STALL),
            Decision::Nap(LONGEST_NAP),
            "a new callback"
        );
        assert_eq!(
            decide(look(2, 26, SECOND / 10, 2 * SECOND), &mut progress, STALL),
            Decision::Report(Duration::from_secs(10)),
            "the stall of the new callback"
        );
    }

    #[test]
    fn a_wait_in_kernel_work_is_a_stall_and_no_stall_time_reports_nothing() {
        let mut progress = None;
        decide(look(1, 0, 0, 0), &mut progress, STALL);
        assert_eq!(
            decide(look(1, 10, 0, 0), &mut progress, STALL),
            Decision::Report(Duration::from_secs(10)),
            "a deadline held back by kernel work"
        );
        let mut progress = None;
        decide(look(1, 0, 0, 2 * SECOND), &mut progress, Duration::ZERO);
        assert_eq!(
            decide(look(1, 60, 0, 2 * SECOND), &mut progress, Duration::ZERO),
            Decision::Nap(LONGEST_NAP),
            "paw.opt.stall_ms = 0"
        );
    }
}
