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
//!
//! The cap of the Lua heap (`crate::lua_heap`) uses the same hook. An
//! allocation past the cap sets it at once ([`arm`]). The hook stops the
//! callback only while one is watched. So the start of each callback reads
//! the heap (`paw.api.lua_heap_over`), and the end of each scope of
//! [`outside`] in a callback sets the hook again when an allocation in it
//! passed the limit.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::cell::RefCell;
use std::ffi::c_int;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

use mlua::{Function, Lua, ffi};

use crate::lua_heap::LuaHeap;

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
    /// The counts and the cap of the heap of `state`, or `None` between
    /// states and for a state with the allocator of `mlua`.
    heap: Option<Arc<LuaHeap>>,
}

impl Watched {
    /// Set the hook on the state, which calls the Lua function of
    /// [`Watchdog::set_hook`] at the next instruction of Lua. Only where
    /// LuaJIT looks for a hook in compiled code: else the hook of `paw.limit`
    /// is a count hook of Lua, which this hook would replace.
    fn set_hook(&self) {
        if ASYNC && !self.state.0.is_null() {
            // SAFETY: the state is not null and the caller holds the lock, so `detach` cannot
            // clear it and the state cannot go away before the call returns; `hook` has the
            // signature that LuaJIT calls.
            unsafe { ffi::lua_sethook(self.state.0, Some(hook), ffi::LUA_MASKCOUNT, 1 as c_int) };
        }
    }

    /// Take the hook off the state.
    fn clear_hook(&self) {
        if !self.state.0.is_null() {
            // SAFETY: as in `set_hook`: the state is alive while the lock is held.
            unsafe { ffi::lua_sethook(self.state.0, None, 0, 0) };
        }
    }

    /// Set the hook when an allocation passed the limit of the heap and no
    /// stop took the reserve yet.
    fn hook_when_over(&self) {
        if self.heap.as_ref().is_some_and(|heap| heap.passed_limit()) {
            self.set_hook();
        }
    }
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
    name: Mutex<Arc<str>>,
    /// The name of the callback whose deadline kernel work holds back: a
    /// callback inside the work gives it back to [`Inner::name`] when it
    /// returns.
    held_name: Mutex<Arc<str>>,
    /// The function of `paw.api` that runs (null: none), from
    /// [`kernel_call`]. Each pointer is to a `'static` name.
    place: AtomicPtr<&'static str>,
    /// The stall time in microseconds (`paw.opt.stall_ms`), 0: off.
    stall: AtomicU64,
    /// The stall report that the message line did not show yet.
    report: Mutex<Option<String>>,
    /// The count of [`Inner::callbacks`] at the last stop at the cap of
    /// the Lua heap: a callback gets one report of a stop.
    stopped: AtomicU64,
    /// How many turns of the loop that a callback asked for began
    /// ([`nested_turn`]): a call of the kernel that holds one waits by design.
    turns: AtomicU64,
    /// The count of [`Inner::callbacks`] at the last stall report: a
    /// callback gets one report, from the thread or from the end of the call.
    reported: AtomicU64,
    /// The processor time in microseconds when the running callback began,
    /// from [`Watchdog::watch`]: an upper bound of what a call in it used.
    callback_cpu: AtomicU64,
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
    fn name(&self) -> std::sync::MutexGuard<'_, Arc<str>> {
        self.inner.name.lock().expect("a thread panicked while it held the lock")
    }

    /// The name of the callback that kernel work holds ([`Inner::held_name`]).
    fn held_name(&self) -> std::sync::MutexGuard<'_, Arc<str>> {
        self.inner.held_name.lock().expect("a thread panicked while it held the lock")
    }

    /// The state that the watchdog interrupts. Never allocate Lua memory
    /// while you hold it: the allocator takes it too ([`arm`]).
    fn watched(&self) -> std::sync::MutexGuard<'_, Watched> {
        self.inner.watched.lock().expect("a thread panicked while it held the lock")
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
    outer: Arc<str>,
}

/// Set the hook on the state that this thread runs, now: the heap passed
/// its cap (`crate::lua_heap`). The allocator calls it, inside an
/// allocation of LuaJIT. The hook stops the callback at its next
/// instruction of Lua, or does nothing when no callback is watched.
///
/// It runs inside an `extern "C"` function, where a panic aborts: it does
/// not panic, also on a poisoned lock or after the thread-local is gone.
/// The rule for the rest of this file: never allocate Lua memory while you
/// hold [`Link::watched`], because this lock is not reentrant.
pub(crate) fn arm() {
    let _ = WATCHING.try_with(|watching| {
        if let Ok(link) = watching.try_borrow()
            && let Some(link) = link.as_ref()
        {
            link.inner.watched.lock().unwrap_or_else(std::sync::PoisonError::into_inner).set_hook();
        }
    });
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
    if !watch_stall {
        link.inner.turns.fetch_add(1, Ordering::SeqCst);
    }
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
            held.link.watched().hook_when_over();
        }
        held.link.set_held(held.was_held);
    }
}

/// A call of the kernel into Lua ([`Watchdog::call_scope`]): its end puts
/// back the deadline and the name of the callback around it, and the end
/// of the outermost call takes the hook off.
pub(crate) struct CallScope {
    link: Link,
    deadline: u64,
    name: Arc<str>,
}

impl Drop for CallScope {
    fn drop(&mut self) {
        if self.link.inner.deadline.load(Ordering::SeqCst) == GONE {
            return;
        }
        *self.link.name() = self.name.clone();
        self.link.set_deadline(self.deadline);
        if self.deadline == 0 && !self.link.inner.held.load(Ordering::SeqCst) {
            self.link.watched().clear_hook();
        }
    }
}

/// A function of `paw.api` that runs: while the guard lives, a stall report
/// names it. The guard puts back the function that ran before. A call that
/// waited the stall time and used no processor time is reported when it
/// returns, if the thread of the watchdog did not report it first: a thread
/// that the machine ran late sees the wait too late, or sees processor time
/// that the callback used before the wait.
pub(crate) struct KernelCall {
    was: Option<*mut &'static str>,
    entered: Option<Entered>,
}

/// The time on the wall when a watched call began, and the callback and
/// turns around it. It reads no processor clock: that is a system call.
struct Entered {
    wall: Instant,
    callback: u64,
    turns: u64,
}

/// Whether a call of the kernel stalled the callback: it took `stall` or
/// more on the wall and used less than [`WAITS_BELOW`]th of that in
/// processor time. No stall time (`paw.opt.stall_ms = 0`) is no stall.
fn stalled_in_call(wall: Duration, cpu: Duration, stall: Duration) -> bool {
    !stall.is_zero() && wall >= stall && cpu.saturating_mul(WAITS_BELOW) < wall
}

/// The time on the wall now, for the length of a call.
#[expect(clippy::disallowed_methods, reason = "a stall is a time on the wall with no processor time")]
fn began() -> Instant {
    Instant::now()
}

/// The function of `paw.api` named `place` starts (see [`KernelCall`]).
pub(crate) fn kernel_call(place: &'static &'static str) -> KernelCall {
    let pointer = std::ptr::from_ref(place).cast_mut();
    WATCHING.with(|watching| {
        let watching = watching.borrow();
        let Some(link) = watching.as_ref() else { return KernelCall { was: None, entered: None } };
        let was = link.inner.place.swap(pointer, Ordering::Relaxed);
        let watched = link.inner.stall.load(Ordering::Relaxed) != 0
            && (link.inner.deadline.load(Ordering::Relaxed) != 0 || link.inner.held.load(Ordering::Relaxed));
        let entered = watched.then(|| Entered {
            wall: began(),
            callback: link.inner.callbacks.load(Ordering::SeqCst),
            turns: link.inner.turns.load(Ordering::SeqCst),
        });
        KernelCall { was: Some(was), entered }
    })
}

impl Drop for KernelCall {
    fn drop(&mut self) {
        let Some(was) = self.was else { return };
        WATCHING.with(|watching| {
            if let Some(link) = watching.borrow().as_ref() {
                if let Some(entered) = &self.entered {
                    report_call_stall(link, entered);
                }
                link.inner.place.store(was, Ordering::Relaxed);
            }
        });
    }
}

/// Report a call that stalled its callback ([`stalled_in_call`]) at its end.
/// The wall time is the call's own. The processor time is the most that the
/// call can have used: all that the callback used since it began. The
/// processor clock is read only for a call that waited the stall time.
fn report_call_stall(link: &Link, entered: &Entered) {
    let inner = &link.inner;
    let wall = entered.wall.elapsed();
    let stall = Duration::from_micros(inner.stall.load(Ordering::SeqCst));
    if wall < stall
        || inner.callbacks.load(Ordering::SeqCst) != entered.callback
        || inner.turns.load(Ordering::SeqCst) != entered.turns
    {
        return;
    }
    let began = inner.callback_cpu.load(Ordering::SeqCst);
    let Some(now) = link.micros() else { return };
    let cpu = Duration::from_micros(now.saturating_sub(began));
    if stalled_in_call(wall, cpu, stall) {
        report_stall(inner, wall);
    }
}

impl Watchdog {
    pub(crate) fn new() -> Self {
        let inner = Arc::new(Inner {
            watched: Mutex::new(Watched { state: StatePtr(std::ptr::null_mut()), clock: None, heap: None }),
            deadline: AtomicU64::new(0),
            fired: AtomicU64::new(0),
            parked: AtomicBool::new(false),
            napping: AtomicU64::new(0),
            held: AtomicBool::new(false),
            callbacks: AtomicU64::new(0),
            name: Mutex::new(Arc::from("")),
            held_name: Mutex::new(Arc::from("")),
            place: AtomicPtr::new(std::ptr::null_mut()),
            stall: AtomicU64::new(micros_of(STALL)),
            report: Mutex::new(None),
            stopped: AtomicU64::new(u64::MAX),
            turns: AtomicU64::new(0),
            reported: AtomicU64::new(u64::MAX),
            callback_cpu: AtomicU64::new(0),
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
        let clock = Some(LimitClock::of_this_thread());
        *self.link.watched() = Watched { state: StatePtr(main), clock, heap: crate::lua_heap::of(lua) };
        WATCHING.with(|watching| *watching.borrow_mut() = Some(self.link.clone()));
        Ok(())
    }

    /// Stop watching, before the Lua state goes away.
    pub(crate) fn detach(&self) {
        self.link.set_deadline(0);
        self.link.set_held(false);
        *self.link.watched() = Watched { state: StatePtr(std::ptr::null_mut()), clock: None, heap: None };
        WATCHING.with(|watching| *watching.borrow_mut() = None);
    }

    /// The Lua function to call when a callback has overrun.
    pub(crate) fn set_hook(lua: &Lua, func: Function) -> mlua::Result<()> {
        lua.set_named_registry_value(HOOK_KEY.to_str().expect("the key is UTF-8"), func)
    }

    /// A call of the kernel into Lua starts (`api::call_kernel`). Its end,
    /// by an error or not, puts back the deadline and the name of the
    /// callback around it, and the end of the outermost call takes the
    /// hook off. So a stop that leaves `paw.limit` before its end leaves no
    /// deadline and no hook behind.
    pub(crate) fn call_scope(&self) -> CallScope {
        let deadline = self.link.inner.deadline.load(Ordering::SeqCst);
        CallScope { link: self.link.clone(), deadline, name: self.link.name().clone() }
    }

    /// The name of the running callback, and whether this is the first stop
    /// at the cap of the Lua heap in it: a callback gets one report.
    pub(crate) fn first_stop(&self) -> (String, bool) {
        let callback = self.link.inner.callbacks.load(Ordering::SeqCst);
        let first = self.link.inner.stopped.swap(callback, Ordering::SeqCst) != callback;
        (self.link.name().to_string(), first)
    }

    /// The running callback must return by `ms` (on the clock of
    /// [`Watchdog::now`]), or `None` when it has returned. A `name` starts
    /// a new callback: the stall report gives the name. When a callback
    /// inside kernel work returns, the name of the held callback comes back.
    pub(crate) fn watch(&self, ms: Option<f64>, name: Option<&str>) {
        if let Some(name) = name {
            *self.link.name() = Arc::from(name);
            self.link.inner.callbacks.fetch_add(1, Ordering::SeqCst);
            self.link.inner.callback_cpu.store(self.link.micros().unwrap_or(0), Ordering::SeqCst);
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
    let callback = inner.callbacks.load(Ordering::SeqCst);
    if inner.reported.swap(callback, Ordering::SeqCst) == callback {
        return;
    }
    let name = inner.name.lock().expect("a thread panicked while it held the lock").clone();
    let name = if name.is_empty() { "a callback" } else { &*name };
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
    if inner.fired.swap(deadline, Ordering::SeqCst) != deadline {
        inner.watched.lock().expect("a thread panicked while it held the lock").set_hook();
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

    /// A call that began `wall` ago, in a callback whose processor time began
    /// `cpu_back` microseconds before now.
    fn call_since(link: &Link, wall: Duration, cpu_back: u64) -> Entered {
        link.inner.callback_cpu.store(link.micros().expect("a clock").saturating_sub(cpu_back), Ordering::SeqCst);
        Entered {
            wall: began().checked_sub(wall).expect("the clock is older than the call"),
            callback: link.inner.callbacks.load(Ordering::SeqCst),
            turns: link.inner.turns.load(Ordering::SeqCst),
        }
    }

    #[test]
    fn a_call_that_waited_is_reported_when_it_returns_even_if_the_thread_did_not() {
        let short = Duration::from_millis(20);
        let long = Duration::from_secs(60);
        let cases: [(&str, Duration, Duration, u64, bool, bool, bool); 5] = [
            ("a wait of the stall time", short, Duration::from_millis(30), 0, false, false, true),
            ("a wait of less than the stall time", long, Duration::ZERO, 0, false, false, false),
            ("a call that used processor time", short, Duration::from_millis(30), 5_000, false, false, false),
            ("a turn that the callback asked for", short, Duration::from_millis(30), 0, true, false, false),
            ("a callback inside the call", short, Duration::from_millis(30), 0, false, true, false),
        ];
        for (what, stall, wall, cpu_back, turn, callback, reported) in cases {
            let lua = Lua::new();
            let watchdog = Watchdog::new();
            watchdog.attach(&lua).expect("attach");
            watchdog.set_stall(stall);
            let link = &watchdog.link;
            let entered = call_since(link, wall, cpu_back);
            if turn {
                link.inner.turns.fetch_add(1, Ordering::SeqCst);
            }
            if callback {
                link.inner.callbacks.fetch_add(1, Ordering::SeqCst);
            }
            *link.name() = Arc::from("the key gS");
            let _call = kernel_call(&"paw.api.sleep");
            report_call_stall(link, &entered);
            let want = reported.then(|| "stall: the key gS waited ".to_string());
            let got = watchdog.take_stall();
            assert_eq!(got.as_deref().map(|text| &text[..text.len().min(25)]), want.as_deref(), "{what}: {got:?}");
            if reported {
                let text = got.expect("a report");
                assert!(text.ends_with(" s in paw.api.sleep and used no processor time"), "{what}: {text}");
                report_call_stall(link, &entered);
                assert_eq!(watchdog.take_stall(), None, "{what}: a callback gets one report");
            }
            watchdog.detach();
        }
    }

    #[test]
    fn a_call_stalls_by_its_wall_and_its_processor_time() {
        let stall = Duration::from_millis(20);
        let ms = Duration::from_millis;
        for (what, wall, cpu, stall, want) in [
            ("a wait", ms(20), ms(0), stall, true),
            ("a shorter wait", ms(19), ms(0), stall, false),
            ("under a hundredth of the wall in processor time", ms(200), ms(1), stall, true),
            ("a hundredth of the wall in processor time", ms(200), ms(2), stall, false),
            ("no stall time", ms(200), ms(0), Duration::ZERO, false),
        ] {
            assert_eq!(stalled_in_call(wall, cpu, stall), want, "{what}");
        }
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

    #[cfg(lua_checkhook)]
    /// A watched Lua state with paw's allocator, its collector stopped, and
    /// a cap 1 MiB over its heap. Its hook counts its calls in `hooked`.
    fn capped_and_watched() -> (Lua, Watchdog) {
        let lua = Lua::new();
        let heap = crate::lua_heap::install(&lua).expect("the allocator goes on");
        lua.gc_stop();
        let watchdog = Watchdog::new();
        watchdog.attach(&lua).expect("attach");
        lua.load("hooked = 0").exec().unwrap();
        let count: Function = lua.load("function() hooked = hooked + 1 end").eval().unwrap();
        Watchdog::set_hook(&lua, count).unwrap();
        heap.set_cap(Some(heap.in_use() + (1 << 20)));
        (lua, watchdog)
    }

    #[cfg(lua_checkhook)]
    /// Keep a string of 2 MiB: past the cap of [`capped_and_watched`].
    const PAST_THE_CAP: &str = "keep = string.rep('x', 2 * 1024 * 1024)";

    #[cfg(lua_checkhook)]
    fn hooked(lua: &Lua) -> i64 {
        lua.globals().get("hooked").unwrap()
    }

    #[cfg(lua_checkhook)]
    #[test]
    fn an_allocation_past_the_cap_sets_the_hook_at_once() {
        let (lua, watchdog) = capped_and_watched();
        lua.load(PAST_THE_CAP).exec().unwrap();
        assert_eq!(hooked(&lua), 1, "the hook comes at the next instruction after the allocation");
        watchdog.detach();
    }

    #[cfg(lua_checkhook)]
    #[test]
    fn the_end_of_kernel_work_in_a_callback_sets_the_hook_again_while_the_heap_is_over_its_cap() {
        let (lua, watchdog) = capped_and_watched();
        watchdog.watch(Some(1e9), Some("a key"));
        {
            let _outside = outside();
            lua.load(PAST_THE_CAP).exec().unwrap();
        }
        lua.load("local again = 1").exec().unwrap();
        assert_eq!(hooked(&lua), 2, "the hook comes in the work, and again in the callback after it");
        watchdog.detach();
    }

    #[test]
    fn the_end_of_a_call_into_lua_puts_back_the_deadline_from_before_it() {
        let lua = Lua::new();
        let watchdog = Watchdog::new();
        watchdog.attach(&lua).expect("attach");
        {
            let _call = watchdog.call_scope();
            watchdog.watch(Some(1e9), Some("a key"));
        }
        assert_eq!(watchdog.deadline(), None, "a callback that did not take its deadline off leaves none");
        watchdog.watch(Some(1e9), Some("a key"));
        let outer = watchdog.deadline();
        {
            let _call = watchdog.call_scope();
            watchdog.watch(Some(2e9), Some("a timer"));
        }
        assert_eq!(watchdog.deadline(), outer, "a call inside a callback gives the deadline of the callback back");
        watchdog.detach();
    }

    #[cfg(lua_checkhook)]
    #[test]
    fn the_end_of_the_outermost_call_into_lua_takes_the_hook_off() {
        let (lua, watchdog) = capped_and_watched();
        {
            let _call = watchdog.call_scope();
            watchdog.link.watched().set_hook();
        }
        lua.load("local after = 1").exec().unwrap();
        assert_eq!(hooked(&lua), 0, "a hook set in the call does not fire after it");
        watchdog.detach();
    }

    const SECOND: u64 = 1_000_000;
    const STALL: Duration = Duration::from_secs(10);

    /// A look at `wall` seconds, with `cpu` microseconds of processor time,
    /// at the deadline `deadline` (0: held back) of the callback `callback`.
    fn look(callback: u64, wall: u64, cpu: u64, deadline: u64) -> Look {
        Look { deadline, fired: false, cpu, wall: Duration::from_secs(wall), callback }
    }

    /// Each row is a series of looks of the thread, each with the decision
    /// it gives, or `None` where the decision is no part of the rule. The
    /// series of a row share their progress.
    #[test]
    fn each_series_of_looks_gives_its_decisions() {
        let fired = Look { fired: true, ..look(1, 0, 3_000, 2_500) };
        let nap = || Some(Decision::Nap(LONGEST_NAP));
        let report = || Some(Decision::Report(Duration::from_secs(10)));
        type Series = Vec<(Look, Option<Decision>)>;
        let cases: Vec<(&str, Duration, Series)> = vec![
            ("the thread fires at the deadline", STALL, vec![(look(1, 0, 2_500, 2_500), Some(Decision::Fire))]),
            ("once", STALL, vec![(look(1, 0, 2_500, 2_500), None), (fired, nap())]),
            ("and naps until a near deadline", STALL, vec![(look(1, 0, 1_000, 2_500), Some(Decision::Nap(Duration::from_micros(1_500))))]),
            ("and as long as it can before a far one", STALL, vec![(look(1, 0, 0, GONE - 1), nap())]),
            (
                "less than a hundredth of the wall in processor time is a wait, reported once at the stall time",
                STALL,
                vec![
                    (look(1, 0, 0, 2 * SECOND), nap()),
                    (look(1, 9, 5_000, 2 * SECOND), Some(Decision::Nap(Duration::from_secs(1)))),
                    (look(1, 10, 5_000, 2 * SECOND), report()),
                    (look(1, 30, 5_000, 2 * SECOND), nap()),
                ],
            ),
            (
                "a hundredth of the wall in processor time is work, and a new callback starts the stall time again",
                STALL,
                vec![
                    (look(1, 0, 0, 2 * SECOND), None),
                    (look(1, 5, SECOND / 10, 2 * SECOND), None),
                    (look(1, 12, SECOND / 10, 2 * SECOND), nap()),
                    (look(2, 16, SECOND / 10, 2 * SECOND), nap()),
                    (look(2, 26, SECOND / 10, 2 * SECOND), report()),
                ],
            ),
            ("a deadline held back by kernel work is a stall", STALL, vec![(look(1, 0, 0, 0), None), (look(1, 10, 0, 0), report())]),
            (
                "no stall time reports nothing (paw.opt.stall_ms = 0)",
                Duration::ZERO,
                vec![(look(1, 0, 0, 2 * SECOND), None), (look(1, 60, 0, 2 * SECOND), nap())],
            ),
        ];
        for (what, stall, looks) in cases {
            let mut progress = None;
            for (at, (look, want)) in looks.into_iter().enumerate() {
                let got = decide(look, &mut progress, stall);
                if let Some(want) = want {
                    assert_eq!(got, want, "{what}: look {at}");
                }
            }
        }
    }
}
