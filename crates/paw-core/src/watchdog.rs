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
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::cell::RefCell;
use std::ffi::c_int;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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
        self.now().map(|time| u64::try_from(time.as_micros()).unwrap_or(GONE - 1))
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
    /// it wakes the thread.
    napping: AtomicU64,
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

/// The deadline that a guard of [`outside`] holds back.
struct Held {
    link: Link,
    deadline: u64,
    start: u64,
}

/// Start kernel work that is not Lua (see [`Outside`]).
pub(crate) fn outside() -> Outside {
    let Some(link) = WATCHING.with(|watching| watching.borrow().clone()) else {
        return Outside { held: None };
    };
    let deadline = link.inner.deadline.load(Ordering::SeqCst);
    if deadline == 0 || deadline == GONE {
        return Outside { held: None };
    }
    let Some(start) = link.micros() else { return Outside { held: None } };
    link.inner.deadline.store(0, Ordering::SeqCst);
    Outside { held: Some(Held { link, deadline, start }) }
}

impl Drop for Outside {
    fn drop(&mut self) {
        let Some(held) = self.held.take() else { return };
        let used = held.link.micros().unwrap_or(held.start).saturating_sub(held.start);
        held.link.set_deadline(held.deadline.saturating_add(used).min(GONE - 1));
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
        *self.link.inner.watched.lock().expect("a thread panicked while it held the lock") =
            Watched { state: StatePtr(main), clock: Some(LimitClock::of_this_thread()) };
        WATCHING.with(|watching| *watching.borrow_mut() = Some(self.link.clone()));
        Ok(())
    }

    /// Stop watching, before the Lua state goes away.
    pub(crate) fn detach(&self) {
        self.link.set_deadline(0);
        *self.link.inner.watched.lock().expect("a thread panicked while it held the lock") =
            Watched { state: StatePtr(std::ptr::null_mut()), clock: None };
        WATCHING.with(|watching| *watching.borrow_mut() = None);
    }

    /// The Lua function to call when a callback has overrun.
    pub(crate) fn set_hook(lua: &Lua, func: Function) -> mlua::Result<()> {
        lua.set_named_registry_value(HOOK_KEY.to_str().expect("the key is UTF-8"), func)
    }

    /// The running callback must return by `ms` (on the clock of
    /// [`Watchdog::now`]), or `None` when it has returned.
    pub(crate) fn watch(&self, ms: Option<f64>) {
        self.link.set_deadline(deadline_micros(ms));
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

/// How long the thread sleeps while a deadline is ahead: until it, or
/// [`LONGEST_NAP`] if that comes first. The processor time of one thread
/// does not move faster than the wall, so the deadline cannot pass in the
/// nap.
fn nap(deadline: u64, now: u64) -> Duration {
    Duration::from_micros(deadline.saturating_sub(now)).min(LONGEST_NAP)
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        self.link.inner.deadline.store(GONE, Ordering::SeqCst);
        self.link.thread.unpark();
    }
}

/// Whether the thread has a deadline to watch: one is set, and the hook
/// was not set for it yet.
fn to_watch(inner: &Inner, deadline: u64) -> bool {
    deadline != 0 && deadline != inner.fired.load(Ordering::SeqCst)
}

fn watch(inner: &Inner) {
    loop {
        let deadline = inner.deadline.load(Ordering::SeqCst);
        if deadline == GONE {
            return;
        }
        if !to_watch(inner, deadline) {
            inner.parked.store(true, Ordering::SeqCst);
            // A deadline set between the look and the flag would be missed.
            let again = inner.deadline.load(Ordering::SeqCst);
            if again != GONE && !to_watch(inner, again) {
                thread::park();
            }
            inner.parked.store(false, Ordering::SeqCst);
            continue;
        }
        let clock = inner.watched.lock().expect("a thread panicked while it held the lock").clock;
        let Some(now) = clock.and_then(LimitClock::micros) else {
            thread::sleep(LONGEST_NAP);
            continue;
        };
        if now < deadline {
            // Callbacks come and go many times before one overruns: nap
            // through them and look at whichever is running afterwards.
            inner.napping.store(deadline, Ordering::SeqCst);
            if inner.deadline.load(Ordering::SeqCst) == deadline {
                thread::park_timeout(nap(deadline, now));
            }
            inner.napping.store(0, Ordering::SeqCst);
            continue;
        }
        // Its time is up: the hook once for this deadline. The Lua side
        // reads the deadline again, so a deadline that moved since is safe.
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
        watchdog.watch(Some(1e9));
        let before = watchdog.deadline().expect("the deadline of the callback");
        {
            let _outside = outside();
            assert_eq!(watchdog.deadline(), None, "no deadline while the kernel works");
            watchdog.watch(Some(2e9));
            work();
            watchdog.watch(None);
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
    fn the_thread_looks_again_within_a_second_of_a_far_deadline() {
        assert_eq!(nap(GONE - 1, 0), LONGEST_NAP, "a deadline far in the future");
        assert_eq!(nap(2_500, 1_000), Duration::from_micros(1_500), "a near deadline");
    }
}
