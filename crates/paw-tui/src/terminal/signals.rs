//! The signals that would leave the terminal as paw set it: raw mode, the
//! alternate screen, the pointer and pasting reported. A handler gives the
//! terminal back before the signal does what it does by default. A stop
//! gives it back too, and the continue after it takes it again.
//!
//! The handlers run in signal context, so they stay async-signal-safe:
//! they write only bytes made beforehand and make plain system calls, with
//! no allocation and no lock. The stop and the continue go to a thread of
//! their own, and the next frame enters the alternate screen again.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use paw_raster::kitty;
use rustix::termios::{self, OptionalActions, Termios};
use signal_hook::consts::{SIGCONT, SIGHUP, SIGTERM, SIGTSTP};

use crate::stdio;

/// What [`super::restore`] sends, as plain bytes for a signal handler to
/// write: the pointer, pasting and focus reported no more (crossterm's
/// `DisableMouseCapture` turns off 1006, 1015, 1003, 1002 and 1000; and
/// pixels, 1016), the normal screen back, the cursor shown.
const RESTORE: &[u8] =
    b"\x1b[?1004l\x1b[?2004l\x1b[?1016l\x1b[?1006l\x1b[?1015l\x1b[?1003l\x1b[?1002l\x1b[?1000l\x1b[?1049l\x1b[?25h";

/// The signals of a crash. Their default action ends the program with a
/// core dump.
const CRASHES: [libc::c_int; 5] = [libc::SIGSEGV, libc::SIGBUS, libc::SIGABRT, libc::SIGILL, libc::SIGFPE];

/// Images were shown: leaving deletes them, or they stay in the pane.
pub(super) static IMAGES: AtomicBool = AtomicBool::new(false);

/// The terminal's settings before raw mode, for a handler to put back.
static COOKED: OnceLock<Termios> = OnceLock::new();

/// The terminal's settings in raw mode, to take again after a stop.
static RAW: OnceLock<Termios> = OnceLock::new();

/// paw shows its frame on the terminal: from [`watch_stops`] until
/// [`let_go`]. A continue after that does not take the terminal again.
static HELD: AtomicBool = AtomicBool::new(false);

/// The program continued after a stop: the next frame enters the
/// alternate screen again and writes each cell.
static RESUMED: AtomicBool = AtomicBool::new(false);

/// The handlers of the crash signals that were there before, in the order
/// of [`CRASHES`].
static PREVIOUS: [OnceLock<libc::sigaction>; CRASHES.len()] = [const { OnceLock::new() }; CRASHES.len()];

/// Give the terminal back: delete the images, write [`RESTORE`] and put the
/// settings before raw mode back. Async-signal-safe.
fn give_back() {
    if IMAGES.load(Ordering::Relaxed) {
        stdio::write_from_signal(kitty::DELETE_ALL);
    }
    stdio::write_from_signal(RESTORE);
    if let Some(cooked) = COOKED.get() {
        let _ = termios::tcsetattr(rustix::stdio::stdin(), OptionalActions::Now, cooked);
    }
}

/// Killed (`kill`, a multiplexer closing the pane), the program would leave
/// the terminal reporting every move of the pointer to the shell. The
/// handler gives it back, then lets the signal end the program as it would
/// have.
fn on_end(signal: i32) {
    give_back();
    let _ = signal_hook::low_level::emulate_default_handler(signal);
}

/// A crash: a fault in paw or in a plugin in this process, or an abort.
/// The handler gives the terminal back, then calls the handler that was
/// there before (the standard library's tells a stack overflow and
/// aborts), then ends the program with the signal's default action.
extern "C" fn on_crash(signal: libc::c_int, info: *mut libc::siginfo_t, context: *mut libc::c_void) {
    give_back();
    if let Some(previous) = CRASHES.iter().position(|&s| s == signal).and_then(|i| PREVIOUS[i].get()) {
        // SAFETY: `previous` is what `sigaction` gave back for this signal, called with this call's arguments.
        unsafe { call_previous(previous, signal, info, context) };
    }
    // SAFETY: async-signal-safe calls; the raised signal waits until the handler returns, then ends the program.
    unsafe {
        libc::signal(signal, libc::SIG_DFL);
        libc::raise(signal);
    }
}

/// Call the handler of `previous`, when it is a function and not the
/// default action or ignore.
///
/// # Safety
///
/// `previous` is an action that `sigaction` gave back, and `info` and
/// `context` are the arguments of a signal handler.
unsafe fn call_previous(previous: &libc::sigaction, signal: libc::c_int, info: *mut libc::siginfo_t, context: *mut libc::c_void) {
    let handler = previous.sa_sigaction;
    if handler == libc::SIG_DFL || handler == libc::SIG_IGN {
        return;
    }
    if previous.sa_flags & libc::SA_SIGINFO != 0 {
        // SAFETY: with SA_SIGINFO the handler takes three arguments.
        let handler: extern "C" fn(libc::c_int, *mut libc::siginfo_t, *mut libc::c_void) =
            unsafe { std::mem::transmute(handler) };
        handler(signal, info, context);
    } else {
        // SAFETY: without SA_SIGINFO the handler takes the signal only.
        let handler: extern "C" fn(libc::c_int) = unsafe { std::mem::transmute(handler) };
        handler(signal);
    }
}

/// Put [`on_crash`] on each signal of [`CRASHES`], on the alternate signal
/// stack where a thread has one, so that a stack overflow reaches it too.
fn guard_crashes() {
    for (index, &signal) in CRASHES.iter().enumerate() {
        // SAFETY: a zeroed sigaction is valid; `on_crash` is async-signal-safe with the SA_SIGINFO signature.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = on_crash as *const () as libc::sighandler_t;
            action.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
            libc::sigemptyset(&raw mut action.sa_mask);
            let mut previous: libc::sigaction = std::mem::zeroed();
            if libc::sigaction(signal, &raw const action, &raw mut previous) == 0
                && previous.sa_sigaction != on_crash as *const () as libc::sighandler_t
            {
                let _ = PREVIOUS[index].set(previous);
            }
        }
    }
}

/// Before raw mode: keep the terminal's settings, and give the terminal
/// back on each signal that ends the program.
pub(super) fn guard() {
    if let Ok(cooked) = termios::tcgetattr(rustix::stdio::stdin()) {
        let _ = COOKED.set(cooked);
    }
    for signal in [SIGTERM, SIGHUP] {
        // SAFETY: on_end is async-signal-safe (see there).
        let _ = unsafe { signal_hook::low_level::register(signal, move || on_end(signal)) };
    }
    guard_crashes();
}

/// In raw mode: keep its settings, and from now on give the terminal back
/// at a stop (`SIGTSTP`) and take it again at the continue after a stop
/// (`SIGCONT`). After a continue, `wake` asks for a frame; it says whether
/// anyone still listens.
pub(super) fn watch_stops(wake: impl Fn() -> bool + Send + 'static) {
    if let Ok(raw) = termios::tcgetattr(rustix::stdio::stdin()) {
        let _ = RAW.set(raw);
    }
    HELD.store(true, Ordering::Release);
    let Ok(mut signals) = signal_hook::iterator::Signals::new([SIGTSTP, SIGCONT]) else {
        return;
    };
    std::thread::spawn(move || {
        for signal in signals.forever() {
            if signal == SIGTSTP {
                if HELD.load(Ordering::Acquire) {
                    give_back();
                }
                let _ = signal_hook::low_level::raise(libc::SIGSTOP);
            } else if HELD.load(Ordering::Acquire) {
                if let Some(raw) = RAW.get() {
                    let _ = termios::tcsetattr(rustix::stdio::stdin(), OptionalActions::Now, raw);
                }
                RESUMED.store(true, Ordering::Release);
                if !wake() {
                    return;
                }
            }
        }
    });
}

/// The terminal is given back: a continue does not take it again.
pub(super) fn let_go() {
    HELD.store(false, Ordering::Release);
}

/// Whether the program continued after a stop since the last call.
pub(super) fn take_resumed() -> bool {
    RESUMED.swap(false, Ordering::AcqRel)
}
