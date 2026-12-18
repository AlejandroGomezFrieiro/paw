//! The panic hooks of the program: a safety copy of the project, the log,
//! and the terminal given back.

use paw_core::logging;

use crate::host::say;
use crate::{stdio, terminal};

/// A panic anywhere but inside a device (which the engine catches, bypasses
/// and reports) or a function of `paw.api` (which gives a Lua error) writes a
/// safety copy of the project before the program ends.
pub(crate) fn install_safety_copy_hook() {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if paw_engine::guard::in_device() {
            return;
        }
        // The program goes on: the message goes to stderr, which is the log
        // while the terminal shows paw.
        if paw_core::api::in_call() {
            hook(info);
            return;
        }
        let copy = paw_core::session::panic::write_copy(&info.to_string());
        hook(info);
        if let Some(copy) = copy {
            tracing::warn!("the unsaved project was kept in {}", copy.display());
            say(&format!("the unsaved project was kept in {}; `:recover` opens it at the next start", copy.display()));
        }
    }));
}

/// The outer panic hook: a panic that no part of paw catches goes to the
/// log with its backtrace and the flight recorder, before the hooks under
/// it give the terminal back and print the message. Then the user learns
/// where the log is.
pub(crate) fn install_log_hook() {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // A device's panic is the engine's to report, and one in a function
        // of `paw.api` is a Lua error: both reach the log as reports.
        let caught = paw_engine::guard::in_device() || paw_core::api::in_call();
        if !caught {
            logging::panic(&info.to_string());
        }
        hook(info);
        if !caught && let Some(log) = logging::files().current {
            say(&format!("the log of this run is {}", log.display()));
        }
    }));
}

/// A panic message printed into the alternate screen would be lost: a
/// panic that ends the program gives the terminal and the standard output
/// back first. Only one on the main thread ends it; a device's and one in
/// a function of `paw.api` are caught.
pub(crate) fn give_back_on_panic() {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let caught = paw_engine::guard::in_device() || paw_core::api::in_call();
        if !caught && std::thread::current().name() == Some("main") {
            terminal::restore();
            stdio::release();
        }
        hook(info);
    }));
}
