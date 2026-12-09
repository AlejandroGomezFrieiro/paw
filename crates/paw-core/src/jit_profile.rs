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

use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};

use mlua::{Function, Lua, MultiValue, Table};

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
    let relayed_start = lua.create_function(move |_, args: MultiValue| {
        let thread = this_thread();
        RELAY.release_on(thread);
        install_relay();
        let started = start.call::<MultiValue>(args);
        if let Some(handler) = profiler_handler(&install_relay()) {
            RELAY.adopt(handler, thread);
        }
        started
    })?;
    let relayed_stop = lua.create_function(move |_, args: MultiValue| {
        release();
        stop.call::<MultiValue>(args)
    })?;
    profile.set("start", relayed_start)?;
    profile.set("stop", relayed_stop)
}

#[cfg(test)]
#[path = "jit_profile/tests.rs"]
mod tests;
