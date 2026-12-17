use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};

use mlua::Lua;

use super::{Mode, Relay, SigprofBlocked, drain_sigprof, install, relay_signal, this_thread};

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
    let _blocked = SigprofBlocked::on_this_thread();
    let owner = this_thread();
    let relay = Relay::new();
    relay.adopt(counted, owner);

    signal_on_another_thread(&relay);
    assert_eq!(CALLS.load(Ordering::SeqCst), 0, "no call on the other thread");
    assert_eq!(drain_sigprof(), 1, "the other thread sends the signal to the thread of the profiler");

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
    let _blocked = SigprofBlocked::on_this_thread();
    let owner = this_thread();
    let relay = Relay::new();
    relay.adopt(counted_after_stop, owner);
    relay.release_on(owner);

    signal_on_another_thread(&relay);
    relay.on_signal(libc::SIGPROF, owner);

    assert_eq!(drain_sigprof(), 0, "no signal sent to the thread of the profiler");
    assert_eq!(CALLS_AFTER_STOP.load(Ordering::SeqCst), 0, "no call");
}

#[test]
fn a_mode_reads_as_luajit_reads_it() {
    let rows: [(&str, u32, &str); 6] =
        [("", 10, ""), ("i1", 1, ""), ("fi25", 25, "f"), ("i0", 1, ""), ("i5li20", 20, "l"), ("i", 1, "")];
    for (text, interval_ms, letters) in rows {
        let mode = Mode::parse(text.as_bytes());
        assert_eq!(mode.interval_ms, interval_ms, "the interval of {text:?}");
        assert_eq!(mode.letters, letters.as_bytes(), "the letters of {text:?}");
    }
    assert_eq!(Mode::parse(b"fi3").without_timer(), b"fi2147483647", "a mode without a timer");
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

fn profile_timer() -> libc::itimerval {
    // SAFETY: an all-zero `itimerval` is a valid value for `getitimer` to fill.
    let mut timer: libc::itimerval = unsafe { std::mem::zeroed() };
    // SAFETY: the pointer points to a valid `itimerval` on this stack.
    unsafe { libc::getitimer(libc::ITIMER_PROF, &raw mut timer) };
    timer
}

#[test]
fn a_started_profiler_samples_at_the_interval_of_its_mode() {
    let lua = kernel_lua();
    lua.load("jit.off() samples = 0 require('jit.profile').start('i7', function(_, n) samples = samples + n end)")
        .exec()
        .expect("start");

    let every = profile_timer().it_interval;
    assert_eq!((every.tv_sec, every.tv_usec), (0, 7000), "the interval of the timer");
    lua.load("while samples == 0 do local x = 0 for i = 1, 1000 do x = x + i end end require('jit.profile').stop()")
        .exec()
        .expect("a sample, then the stop");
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
