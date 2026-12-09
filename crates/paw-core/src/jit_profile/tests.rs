use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};

use mlua::Lua;

use super::{Relay, install, relay_signal, this_thread};

/// SIGPROF stays pending on this thread while the value lives, and the old
/// mask comes back at its drop.
struct Blocked(libc::sigset_t);

impl Blocked {
    fn sigprof() -> Self {
        // SAFETY: an all-zero `sigset_t` is a valid value that `sigemptyset` then fills.
        let mut set: libc::sigset_t = unsafe { std::mem::zeroed() };
        // SAFETY: see above.
        let mut old: libc::sigset_t = unsafe { std::mem::zeroed() };
        // SAFETY: the pointers point to valid sets on this stack.
        unsafe {
            libc::sigemptyset(&raw mut set);
            libc::sigaddset(&raw mut set, libc::SIGPROF);
            libc::pthread_sigmask(libc::SIG_BLOCK, &raw const set, &raw mut old);
        }
        Self(old)
    }

    /// Whether a SIGPROF waits for this thread. Takes it when it waits.
    fn take(&self) -> bool {
        // SAFETY: see `sigprof`.
        let mut pending: libc::sigset_t = unsafe { std::mem::zeroed() };
        // SAFETY: the pointer points to a valid set on this stack.
        let waits = unsafe {
            libc::sigpending(&raw mut pending) == 0 && libc::sigismember(&raw const pending, libc::SIGPROF) == 1
        };
        if waits {
            // SAFETY: see `sigprof`.
            let mut only: libc::sigset_t = unsafe { std::mem::zeroed() };
            let mut taken = 0;
            // SAFETY: the pointers point to valid values on this stack; SIGPROF waits, so `sigwait` returns at once.
            unsafe {
                libc::sigemptyset(&raw mut only);
                libc::sigaddset(&raw mut only, libc::SIGPROF);
                libc::sigwait(&raw const only, &raw mut taken);
            }
        }
        waits
    }
}

impl Drop for Blocked {
    fn drop(&mut self) {
        // SAFETY: the pointer points to the mask that `sigprof` saved.
        unsafe {
            libc::pthread_sigmask(libc::SIG_SETMASK, &raw const self.0, std::ptr::null_mut());
        }
    }
}

/// Give a signal to `relay` on a thread of its own.
fn signal_on_another_thread(relay: &Relay) {
    std::thread::scope(|scope| {
        scope.spawn(|| relay.on_signal(libc::SIGPROF, this_thread()));
    });
}

static CALLS: AtomicUsize = AtomicUsize::new(0);
static CALLED_ON: AtomicI32 = AtomicI32::new(0);

extern "C" fn counted(_signal: libc::c_int) {
    CALLS.fetch_add(1, Ordering::SeqCst);
    CALLED_ON.store(this_thread(), Ordering::SeqCst);
}

#[test]
fn the_relay_calls_the_profiler_only_on_the_thread_that_started_it() {
    let blocked = Blocked::sigprof();
    let owner = this_thread();
    let relay = Relay::new();
    relay.adopt(counted, owner);

    signal_on_another_thread(&relay);
    assert_eq!(CALLS.load(Ordering::SeqCst), 0, "no call on the other thread");
    assert!(blocked.take(), "the other thread sends the signal to the thread of the profiler");

    relay.on_signal(libc::SIGPROF, owner);
    assert_eq!(CALLS.load(Ordering::SeqCst), 1, "one call on the thread of the profiler");
    assert_eq!(CALLED_ON.load(Ordering::SeqCst), owner, "the thread of the call");
}

static CALLS_AFTER_STOP: AtomicUsize = AtomicUsize::new(0);

extern "C" fn counted_after_stop(_signal: libc::c_int) {
    CALLS_AFTER_STOP.fetch_add(1, Ordering::SeqCst);
}

#[test]
fn after_the_stop_a_signal_reaches_no_thread() {
    let blocked = Blocked::sigprof();
    let owner = this_thread();
    let relay = Relay::new();
    relay.adopt(counted_after_stop, owner);
    relay.release_on(owner);

    signal_on_another_thread(&relay);
    relay.on_signal(libc::SIGPROF, owner);

    assert!(!blocked.take(), "no signal sent to the thread of the profiler");
    assert_eq!(CALLS_AFTER_STOP.load(Ordering::SeqCst), 0, "no call");
}

fn kernel_lua() -> Lua {
    let lua = Lua::new();
    install(&lua).expect("the wrappers of jit.profile");
    lua
}

fn sigprof_handler() -> libc::sighandler_t {
    // SAFETY: an all-zero `sigaction` is a valid value for `sigaction` to fill.
    let mut now: libc::sigaction = unsafe { std::mem::zeroed() };
    // SAFETY: a null new action only reads the handler into `now`, a valid value on this stack.
    unsafe { libc::sigaction(libc::SIGPROF, std::ptr::null(), &raw mut now) };
    now.sa_sigaction
}

#[test]
fn a_sigprof_after_the_stop_does_not_stop_the_process() {
    let lua = kernel_lua();
    lua.load("local p = require('jit.profile') p.start('i1', function() end) p.stop()").exec().expect("start and stop");

    assert_eq!(sigprof_handler(), relay_signal as super::Handler as libc::sighandler_t, "the relay handles SIGPROF");
    // SAFETY: `raise` sends SIGPROF to this thread; the relay keeps no handler, so it returns.
    unsafe { libc::raise(libc::SIGPROF) };
}

#[test]
fn the_profiler_starts_and_stops_many_times_while_other_threads_run() {
    let lua = kernel_lua();
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let mut sum = 0u64;
                while !done.load(Ordering::Relaxed) {
                    sum = std::hint::black_box(sum.wrapping_mul(31).wrapping_add(7));
                }
            });
        }
        let ran = lua
            .load(
                "local p = require('jit.profile') \
                 for _ = 1, 3000 do \
                   p.start('i1', function() end) \
                   local x = 0 for i = 1, 2000 do x = x + i end \
                   p.stop() \
                 end",
            )
            .exec();
        done.store(true, Ordering::Relaxed);
        ran.expect("3000 starts and stops of the profiler");
    });
}
