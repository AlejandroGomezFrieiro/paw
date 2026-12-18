//! What the host gives the plugin: the host application and component
//! handler, the frame of an editor, and the run loop of timers and file
//! descriptors that both offer.
//!
//! A plugin can call these from any thread, though VST3 says the UI
//! thread: a bridge such as yabridge calls from a thread of its own, and a
//! plugin can call `performEdit` or `restartComponent` from `process`. So
//! a call only records what the plugin asked for, and the main thread does
//! the work. The component handler and the frame record with atomic
//! operations only (no lock, no allocation, no wait), which the audio
//! thread can also do. The run loop keeps its handlers under a lock:
//! VST3 gives it to the UI only, never to the audio thread.
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::Ordering::{Relaxed, SeqCst};
use std::sync::atomic::{AtomicBool, AtomicI32};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use paw_engine::Bell;
use vst3::Steinberg::Linux::*;
use vst3::Steinberg::Vst::*;
use vst3::Steinberg::*;
use vst3::{Class, ComPtr, ComRef, Interface};

use super::edits::{Edit, Edits};
use super::{FALSE, NO_INTERFACE, OK};
use crate::echo::Blocks;
use crate::window::{PendingSize, Watches};

bitflags::bitflags! {
    /// The flags of `IComponentHandler::restartComponent`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) struct RestartFlags: i32 {
        const PARAM_VALUES_CHANGED = 1 << 2;
    }
}

/// The host application and component handler handed to every plugin.
#[derive(Default)]
pub(super) struct Host {
    /// The parameter edits that the plugin told, set once on the main
    /// thread when the parameters are known. Edits told before are lost:
    /// the host reads the first values of the parameters after it.
    edits: OnceLock<Edits>,
    /// The flags of each `restartComponent` since the main thread took
    /// them.
    restart: AtomicI32,
    /// The plugin recorded an edit or a restart that the main thread has
    /// not taken.
    news: AtomicBool,
    /// Tells the main loop that the plugin recorded something. Set once,
    /// on the main thread, as the device goes into the session.
    bell: OnceLock<Bell>,
    /// The processor has to be run again, though its tail has gone by: it
    /// was given a state, which some plugins (JUCE ones, Surge XT) only
    /// take on in their next block.
    pub(super) wake: AtomicBool,
    /// Blocks the processor has run, to tell when it has taken on a state.
    pub(super) blocks: Blocks,
    pub(super) watches: RunLoop,
}

impl Host {
    /// Keep the edits of the parameters `ids`, in the plugin's order. Main
    /// thread, once.
    pub(super) fn set_params(&self, ids: &[ParamID]) {
        let _ = self.edits.set(Edits::new(ids));
    }

    /// Mark `bell` when the plugin records something. Main thread, once.
    pub(super) fn set_bell(&self, bell: Bell) {
        let _ = self.bell.set(bell);
    }

    /// Whether the plugin recorded something that the main thread has not
    /// taken.
    pub(super) fn has_news(&self) -> bool {
        self.news.load(Relaxed)
    }

    /// Read the values of all parameters again at the next take, as after
    /// `restartComponent(kParamValuesChanged)`. Main thread.
    pub(super) fn ask_rescan(&self) {
        self.restart(RestartFlags::PARAM_VALUES_CHANGED.bits());
    }

    /// Move the edits that wait into `out`, and give the restart flags
    /// since the last take. Main thread.
    pub(super) fn take(&self, out: &mut Vec<Edit>) -> RestartFlags {
        // Sequentially consistent with `note`: an edit or a restart that
        // this take does not see leaves `news` set.
        self.news.store(false, SeqCst);
        let flags = RestartFlags::from_bits_retain(self.restart.swap(0, SeqCst));
        if let Some(edits) = self.edits.get() {
            edits.take_into(out);
        }
        flags
    }

    /// Forget the edits that wait and came outside a gesture: the echo of
    /// a state. Main thread.
    pub(super) fn drop_echoes(&self) {
        if let Some(edits) = self.edits.get() {
            edits.drop_echoes();
        }
    }

    fn restart(&self, flags: i32) {
        self.restart.fetch_or(flags, SeqCst);
        self.note();
    }

    /// Tell the main thread that the plugin recorded something: an atomic
    /// store and a mark, which the audio thread can make.
    fn note(&self) {
        self.news.store(true, SeqCst);
        if let Some(bell) = self.bell.get() {
            bell.mark();
        }
    }
}

impl Class for Host {
    type Interfaces = (IHostApplication, IComponentHandler, IRunLoop);
}

impl IHostApplicationTrait for Host {
    unsafe fn getName(&self, name: *mut String128) -> tresult {
        // SAFETY: The plugin passes a non-null `String128` to write into, as the VST3 ABI requires.
        unsafe {
            for (slot, unit) in (*name).iter_mut().zip("paw\0".encode_utf16()) {
                *slot = unit as TChar;
            }
        }
        OK
    }

    unsafe fn createInstance(
        &self,
        _cid: *mut TUID,
        _iid: *mut TUID,
        obj: *mut *mut c_void,
    ) -> tresult {
        // SAFETY: The plugin passes a non-null `obj` to write the result to, as the VST3 ABI requires.
        unsafe { *obj = ptr::null_mut() };
        NO_INTERFACE
    }
}

impl IComponentHandlerTrait for Host {
    unsafe fn beginEdit(&self, id: ParamID) -> tresult {
        if let Some(edits) = self.edits.get() {
            edits.begin(id);
        }
        OK
    }

    unsafe fn performEdit(&self, id: ParamID, value: ParamValue) -> tresult {
        if self.edits.get().is_some_and(|edits| edits.perform(id, value)) {
            self.note();
        }
        OK
    }

    unsafe fn endEdit(&self, id: ParamID) -> tresult {
        if let Some(edits) = self.edits.get() {
            edits.end(id);
        }
        OK
    }

    unsafe fn restartComponent(&self, flags: i32) -> tresult {
        self.restart(flags);
        OK
    }
}

/// A callback object the plugin registered, compared by identity.
struct Handler<I: Interface>(ComPtr<I>);

impl<I: Interface> Clone for Handler<I> {
    fn clone(&self) -> Self {
        Handler(self.0.clone())
    }
}

impl<I: Interface> PartialEq for Handler<I> {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_ptr() == other.0.as_ptr()
    }
}

/// The timers and file descriptors a plugin wants called back for. Plugins
/// look for the run loop on the editor's frame or on the host itself, so both
/// offer it and both lead here. A plugin can register from any thread, and
/// the main thread calls the handlers back.
#[derive(Clone, Default)]
pub(super) struct RunLoop(Arc<Mutex<Watches<Handler<IEventHandler>, Handler<ITimerHandler>>>>);

impl RunLoop {
    fn watches(&self) -> MutexGuard<'_, Watches<Handler<IEventHandler>, Handler<ITimerHandler>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add_fd(&self, handler: *mut IEventHandler, fd: i32) -> tresult {
        // SAFETY: The plugin passes a pointer to an `IEventHandler` it owns, or null (handled by `from_raw`);
        // `to_com_ptr` takes a counted reference, so the handler lives until it is unregistered.
        match unsafe { ComRef::from_raw(handler) } {
            Some(handler) => {
                self.watches().fds.push((fd, Handler(handler.to_com_ptr())));
                OK
            }
            None => FALSE,
        }
    }

    fn remove_fd(&self, handler: *mut IEventHandler) -> tresult {
        self.watches().fds.retain(|(_, known)| known.0.as_ptr() != handler);
        OK
    }

    fn add_timer(&self, handler: *mut ITimerHandler, milliseconds: u64) -> tresult {
        // SAFETY: The plugin passes a pointer to an `ITimerHandler` it owns, or null (handled by `from_raw`);
        // `to_com_ptr` takes a counted reference, so the handler lives until it is unregistered.
        match unsafe { ComRef::from_raw(handler) } {
            Some(handler) => {
                self.watches().add_timer(milliseconds, Handler(handler.to_com_ptr()));
                OK
            }
            None => FALSE,
        }
    }

    fn remove_timer(&self, handler: *mut ITimerHandler) -> tresult {
        self.watches().timers_retain(|known| known.0.as_ptr() != handler);
        OK
    }

    /// Call back whatever has come due. Main thread.
    pub(super) fn run(&self) {
        // Collect first, and let the lock go: a handler may register or
        // remove others while it runs.
        let (due, ready) = {
            let mut watches = self.watches();
            (watches.due_timers(), watches.ready_fds())
        };
        // SAFETY: The handlers were registered by the plugin and are held by counted references, so they
        // are live; no lock is held while they run. Main thread.
        unsafe {
            for handler in due {
                handler.0.onTimer();
            }
            for (fd, handler) in ready {
                handler.0.onFDIsSet(fd);
            }
        }
    }
}

macro_rules! run_loop_interface {
    ($class:ty) => {
        impl IRunLoopTrait for $class {
            unsafe fn registerEventHandler(&self, handler: *mut IEventHandler, fd: i32) -> tresult {
                self.watches.add_fd(handler, fd)
            }

            unsafe fn unregisterEventHandler(&self, handler: *mut IEventHandler) -> tresult {
                self.watches.remove_fd(handler)
            }

            unsafe fn registerTimer(
                &self,
                handler: *mut ITimerHandler,
                milliseconds: u64,
            ) -> tresult {
                self.watches.add_timer(handler, milliseconds)
            }

            unsafe fn unregisterTimer(&self, handler: *mut ITimerHandler) -> tresult {
                self.watches.remove_timer(handler)
            }
        }
    };
}

run_loop_interface!(Host);
run_loop_interface!(Frame);

/// What a plugin's editor is given as its frame: somewhere to ask for a new
/// size, and the run loop.
pub(super) struct Frame {
    pub(super) resize: PendingSize,
    pub(super) watches: RunLoop,
}

impl Class for Frame {
    type Interfaces = (IPlugFrame, IRunLoop);
}

impl IPlugFrameTrait for Frame {
    unsafe fn resizeView(&self, _view: *mut IPlugView, size: *mut ViewRect) -> tresult {
        // SAFETY: The plugin passes a pointer to a live `ViewRect` it owns for the call, or null.
        let Some(size) = (unsafe { size.as_ref() }) else {
            return FALSE;
        };
        self.resize.ask(
            (size.right - size.left).max(1) as u32,
            (size.bottom - size.top).max(1) as u32,
        );
        OK
    }
}
