//! Keeps the signals of LuaJIT's profiler (`jit.profile`) on the thread of
//! the Lua state that started it.
//!
//! On Linux, LuaJIT samples with `ITIMER_PROF` and a SIGPROF handler, and
//! it has no lock. The kernel sends the SIGPROF of the timer to any thread
//! of the process, and paw has many threads. So LuaJIT's handler can run on
//! another thread while the Lua thread stops the profiler and clears its
//! state, and the handler then reads a null pointer. It can also change the
//! hook mask of the Lua state at the same time as the Lua thread.
//!
//! [`install`] puts wrappers on `jit.profile.start` and `jit.profile.stop`:
//!
//! - Before the start, the relay handler ([`relay_signal`]) is the handler
//!   of SIGPROF. LuaJIT keeps it as the handler to put back at its stop.
//! - After the start, the relay is the handler again, and [`RELAY`] keeps
//!   LuaJIT's handler and the thread of the Lua state.
//! - Before the stop, [`RELAY`] forgets LuaJIT's handler. The stop puts the
//!   relay back as the handler.
//!
//! The relay calls LuaJIT's handler only on the Lua thread. On another
//! thread it sends the signal to the Lua thread. When it keeps no handler,
//! it does nothing, so a late SIGPROF does not stop paw.
//!
//! LuaJIT's start arms the timer and then installs its own handler. Between
//! that install and the next install of the relay, a SIGPROF can start
//! LuaJIT's handler on another thread. The kernel can then suspend that
//! thread, and the handler reads the null state after the Lua thread stops
//! the profiler. So the wrapper of the start does these steps:
//!
//! 1. It stops a profiler of this Lua state, blocks SIGPROF on the Lua
//!    thread and takes each SIGPROF that waits ([`drain_sigprof`]).
//! 2. It calls LuaJIT's start with an interval that does not expire
//!    ([`Mode::without_timer`]).
//! 3. It installs the relay, and only then arms the timer with the interval
//!    of the mode ([`arm_timer`]).

use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};

use mlua::{Function, Lua, MultiValue, Table, Value};

/// A handler of a signal without `SA_SIGINFO`, as LuaJIT installs it.
type Handler = extern "C" fn(libc::c_int);

/// The id of a thread for the kernel, as `gettid` gives it.
type ThreadId = libc::pid_t;

/// The handler of a profiler that runs, and the thread that may call it.
///
/// `handler` is 0 or the address of a [`Handler`]. When it is not 0,
/// `owner` holds the thread that started the profiler. Each method is
/// async-signal-safe: atomics only, no lock and no allocation.
struct Relay {
    handler: AtomicUsize,
    owner: AtomicI32,
}

/// The relay that the signal handler of the process reads.
static RELAY: Relay = Relay::new();

impl Relay {
    const fn new() -> Self {
        Self { handler: AtomicUsize::new(0), owner: AtomicI32::new(0) }
    }

    /// Keep `handler` as the handler of the profiler that `owner` started.
    fn adopt(&self, handler: Handler, owner: ThreadId) {
        self.owner.store(owner, Ordering::SeqCst);
        self.handler.store(handler as usize, Ordering::SeqCst);
    }

    /// Forget the handler when `thread` started the profiler. A profiler
    /// that another thread started stays: LuaJIT stops only the profiler
    /// of the state that calls the stop.
    fn release_on(&self, thread: ThreadId) {
        if self.owner.load(Ordering::SeqCst) == thread {
            self.handler.store(0, Ordering::SeqCst);
        }
    }

    /// Handle one `signal` on the thread `here`: call the kept handler on
    /// its own thread, send the signal there from another thread, or do
    /// nothing when no handler is kept.
    fn on_signal(&self, signal: libc::c_int, here: ThreadId) {
        let address = self.handler.load(Ordering::SeqCst);
        if address == 0 {
            return;
        }
        let owner = self.owner.load(Ordering::SeqCst);
        if owner == here {
            // SAFETY: only `adopt` writes a value that is not 0, and that value is the address of a `Handler`.
            let handler = unsafe { std::mem::transmute::<usize, Handler>(address) };
            handler(signal);
        } else {
            send_to(owner, signal);
        }
    }
}

/// The id of the thread that runs, for the kernel.
fn this_thread() -> ThreadId {
    // SAFETY: `gettid` takes no argument and cannot fail; a system call with no lock is async-signal-safe.
    let id = unsafe { libc::syscall(libc::SYS_gettid) };
    ThreadId::try_from(id).unwrap_or(0)
}

/// Send `signal` to the thread `thread` of this process.
fn send_to(thread: ThreadId, signal: libc::c_int) {
    // SAFETY: `getpid` and `tgkill` are system calls with no lock (async-signal-safe); a thread that ended gives ESRCH.
    unsafe {
        libc::syscall(libc::SYS_tgkill, libc::getpid(), thread, signal);
    }
}

/// The SIGPROF handler of the process while paw has Lua: it gives each
/// signal to [`RELAY`], and keeps `errno` as it was.
extern "C" fn relay_signal(signal: libc::c_int) {
    // SAFETY: `__errno_location` is async-signal-safe and gives the `errno` of this thread, valid while it runs.
    let errno = unsafe { libc::__errno_location() };
    // SAFETY: `errno` points to the `errno` of this thread (above).
    let saved = unsafe { *errno };
    RELAY.on_signal(signal, this_thread());
    // SAFETY: `errno` points to the `errno` of this thread (above).
    unsafe { *errno = saved };
}

/// Make [`relay_signal`] the handler of SIGPROF, and give the handler that
/// it replaced.
fn install_relay() -> libc::sigaction {
    // SAFETY: an all-zero `sigaction` is valid: no handler, no flags and an empty mask.
    let mut relay: libc::sigaction = unsafe { std::mem::zeroed() };
    relay.sa_sigaction = relay_signal as Handler as libc::sighandler_t;
    relay.sa_flags = libc::SA_RESTART;
    // SAFETY: see above.
    let mut replaced: libc::sigaction = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers point to valid `sigaction` values on this stack, and `relay_signal` is async-signal-safe.
    unsafe {
        libc::sigemptyset(&raw mut relay.sa_mask);
        libc::sigaction(libc::SIGPROF, &raw const relay, &raw mut replaced);
    }
    replaced
}

/// The handler of LuaJIT's profiler in `replaced`, or `None` when it is not
/// a plain handler of LuaJIT: the default, ignore, the relay itself (the
/// start did nothing), or a handler that takes `siginfo`.
fn profiler_handler(replaced: &libc::sigaction) -> Option<Handler> {
    let address = replaced.sa_sigaction;
    let plain = replaced.sa_flags & libc::SA_SIGINFO == 0;
    let relay = relay_signal as Handler as libc::sighandler_t;
    if !plain || address == libc::SIG_DFL || address == libc::SIG_IGN || address == relay {
        return None;
    }
    // SAFETY: `sigaction` gave this handler without `SA_SIGINFO`, so it is a `void (*)(int)`.
    Some(unsafe { std::mem::transmute::<libc::sighandler_t, Handler>(address) })
}

/// The mode text of `jit.profile.start`: the sample interval of its `i`
/// letters, and its other letters.
#[derive(Debug, PartialEq, Eq)]
struct Mode {
    interval_ms: u32,
    letters: Vec<u8>,
}

impl Mode {
    /// The interval of a mode without `i`, as `LJ_PROFILE_INTERVAL_DEFAULT`
    /// of LuaJIT gives it.
    const DEFAULT_INTERVAL_MS: u32 = 10;

    /// The largest interval that LuaJIT reads: about 24 days of processor
    /// time, so the timer does not expire before [`arm_timer`] replaces it.
    const NEVER_MS: u32 = i32::MAX.unsigned_abs();

    /// Read `text` as `luaJIT_profile_start` reads it: each `i` sets the
    /// interval from the digits after it, and an interval of 0 becomes 1.
    fn parse(text: &[u8]) -> Self {
        let mut interval_ms = Self::DEFAULT_INTERVAL_MS;
        let mut letters = Vec::with_capacity(text.len());
        let mut rest = text.iter().copied().peekable();
        while let Some(letter) = rest.next() {
            if letter != b'i' {
                letters.push(letter);
                continue;
            }
            interval_ms = 0;
            while let Some(digit) = rest.next_if(u8::is_ascii_digit) {
                interval_ms = interval_ms.saturating_mul(10).saturating_add(u32::from(digit - b'0'));
            }
            interval_ms = interval_ms.clamp(1, Self::NEVER_MS);
        }
        Self { interval_ms, letters }
    }

    /// The mode of the first argument of `jit.profile.start`: `nil` is the
    /// empty mode, a number is its text, and another value gives `None`,
    /// which LuaJIT refuses before it starts.
    fn of(lua: &Lua, value: &Value) -> mlua::Result<Option<Self>> {
        if value.is_nil() {
            return Ok(Some(Self::parse(b"")));
        }
        Ok(lua.coerce_string(value.clone())?.map(|text| Self::parse(&text.as_bytes())))
    }

    /// The same mode with an interval that does not expire.
    fn without_timer(&self) -> Vec<u8> {
        let mut text = self.letters.clone();
        text.push(b'i');
        text.extend_from_slice(Self::NEVER_MS.to_string().as_bytes());
        text
    }
}

/// SIGPROF stays pending on this thread while the value lives, and the old
/// mask comes back at its drop.
struct SigprofBlocked(libc::sigset_t);

impl SigprofBlocked {
    fn on_this_thread() -> Self {
        let set = sigprof_set();
        // SAFETY: an all-zero `sigset_t` is a valid value for `pthread_sigmask` to fill.
        let mut old: libc::sigset_t = unsafe { std::mem::zeroed() };
        // SAFETY: both pointers point to valid sets on this stack.
        unsafe { libc::pthread_sigmask(libc::SIG_BLOCK, &raw const set, &raw mut old) };
        Self(old)
    }
}

impl Drop for SigprofBlocked {
    fn drop(&mut self) {
        // SAFETY: the pointer points to the mask that `on_this_thread` saved.
        unsafe { libc::pthread_sigmask(libc::SIG_SETMASK, &raw const self.0, std::ptr::null_mut()) };
    }
}

/// The set that holds only SIGPROF.
fn sigprof_set() -> libc::sigset_t {
    // SAFETY: an all-zero `sigset_t` is a valid value that `sigemptyset` then fills.
    let mut set: libc::sigset_t = unsafe { std::mem::zeroed() };
    // SAFETY: the pointer points to a valid set on this stack.
    unsafe {
        libc::sigemptyset(&raw mut set);
        libc::sigaddset(&raw mut set, libc::SIGPROF);
    }
    set
}

/// Take each SIGPROF that waits for this thread or for the process, and
/// give their count. Call it while SIGPROF is blocked on this thread: a
/// SIGPROF of the process that waits could otherwise start LuaJIT's
/// handler on another thread during the next start.
fn drain_sigprof() -> usize {
    let set = sigprof_set();
    let now = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    let mut taken = 0;
    // SAFETY: the pointers point to valid values on this stack, and a null `siginfo` is allowed; a zero timeout returns at once.
    while unsafe { libc::sigtimedwait(&raw const set, std::ptr::null_mut(), &raw const now) } == libc::SIGPROF {
        taken += 1;
    }
    taken
}

/// Arm the profile timer of the process: one SIGPROF each `interval_ms` of
/// processor time.
fn arm_timer(interval_ms: u32) {
    let every = libc::timeval {
        tv_sec: libc::time_t::from(interval_ms / 1000),
        tv_usec: libc::suseconds_t::from(interval_ms % 1000 * 1000),
    };
    let timer = libc::itimerval { it_interval: every, it_value: every };
    // SAFETY: the pointer points to a valid `itimerval` on this stack, and a null old value is allowed.
    unsafe { libc::setitimer(libc::ITIMER_PROF, &raw const timer, std::ptr::null_mut()) };
}

/// Forget the profiler that this thread started. Call it before the Lua
/// state closes: `lua_close` stops the profiler, and that stop does not
/// pass through the wrapper of `jit.profile.stop`.
pub(crate) fn release() {
    RELAY.release_on(this_thread());
}

/// Put the wrappers of the relay on `jit.profile.start` and
/// `jit.profile.stop` of `lua`. The module table changes in place, so each
/// `require("jit.profile")` gets them.
pub(crate) fn install(lua: &Lua) -> mlua::Result<()> {
    let require: Function = lua.globals().get("require")?;
    let profile: Table = require.call("jit.profile")?;
    let start: Function = profile.get("start")?;
    let stop: Function = profile.get("stop")?;
    let stop_before_start = stop.clone();
    let relayed_start =
        lua.create_function(move |lua, args: MultiValue| start_relayed(lua, &start, &stop_before_start, args))?;
    let relayed_stop = lua.create_function(move |_, args: MultiValue| {
        release();
        stop.call::<MultiValue>(args)
    })?;
    profile.set("start", relayed_start)?;
    profile.set("stop", relayed_stop)
}

/// Start LuaJIT's profiler with `start` so that its handler never runs on
/// another thread: stop the profiler of this state with `stop`, take the
/// signals that wait, start without a timer, put the relay back, and only
/// then arm the timer.
fn start_relayed(lua: &Lua, start: &Function, stop: &Function, mut args: MultiValue) -> mlua::Result<MultiValue> {
    let thread = this_thread();
    release();
    stop.call::<()>(())?;
    install_relay();
    let _blocked = SigprofBlocked::on_this_thread();
    drain_sigprof();
    let given = args.pop_front().unwrap_or(Value::Nil);
    let mode = Mode::of(lua, &given)?;
    let first = match &mode {
        Some(mode) => Value::String(lua.create_string(mode.without_timer())?),
        None => given,
    };
    args.push_front(first);
    let started = start.call::<MultiValue>(args);
    if let (Some(handler), Some(mode)) = (profiler_handler(&install_relay()), mode) {
        RELAY.adopt(handler, thread);
        arm_timer(mode.interval_ms);
    }
    started
}

#[cfg(test)]
#[path = "jit_profile/tests.rs"]
mod tests;
