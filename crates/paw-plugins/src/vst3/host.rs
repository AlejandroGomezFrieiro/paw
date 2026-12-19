//! What the host gives the plugin: the host application and component
//! handler (with `IComponentHandler2`), the frame of an editor, and the run loop of timers and file
//! descriptors that both offer.
//!
//! A plugin can call these from any thread, though VST3 says the UI
//! thread: a bridge such as yabridge calls from a thread of its own, and a
//! plugin can call `performEdit` or `restartComponent` from `process`. So
//! a call only records what the plugin asked for, and the main thread does
//! the work. The component handler and the frame record with atomic
//! operations and a lock-free queue only (no lock, no allocation, no
//! wait), which the audio thread can also do. The run loop keeps its handlers under a lock:
//! VST3 gives it to the UI only, never to the audio thread.
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicBool, AtomicI32};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use paw_engine::Bell;
use vst3::Steinberg::Linux::*;
use vst3::Steinberg::Vst::*;
use vst3::Steinberg::*;
use vst3::{Class, ComPtr, ComRef, Interface};

use super::edits::{Edits, Told};
use super::{FALSE, NO_INTERFACE, OK};
use crate::echo::Blocks;
use crate::window::{PendingSize, Watches};

bitflags::bitflags! {
    /// The flags of `IComponentHandler::restartComponent`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) struct RestartFlags: i32 {
        const RELOAD_COMPONENT = 1 << 0;
        const IO_CHANGED = 1 << 1;
        const PARAM_VALUES_CHANGED = 1 << 2;
        const LATENCY_CHANGED = 1 << 3;
        /// The flags after which the host deactivates the component and
        /// activates it again.
        const ACTIVATE_AGAIN = Self::RELOAD_COMPONENT.bits() | Self::IO_CHANGED.bits() | Self::LATENCY_CHANGED.bits();
    }
}

/// The host application and component handler handed to every plugin.
#[derive(Default)]
pub(super) struct Host {
    /// What the plugin told of its parameters, in its order.
    pub(super) edits: Edits,
    /// The flags of each `restartComponent` since the main thread took
    /// them.
    restart: AtomicI32,
    /// The plugin said with `IComponentHandler2::setDirty` that its state
    /// changed, since the main thread took the mark. A plugin that shows
    /// no parameter to the host (MODO BASS 2) tells a change in its
    /// window only so.
    dirty: AtomicBool,
    /// A full queue lost an edit since the main thread took the edits:
    /// the end of a gesture can be lost with it.
    lost: AtomicBool,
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
    /// Mark `bell` when the plugin records something. Main thread, once.
    pub(super) fn set_bell(&self, bell: Bell) {
        let _ = self.bell.set(bell);
    }

    /// Whether the plugin recorded something that the main thread has not
    /// taken.
    pub(super) fn has_news(&self) -> bool {
        !self.edits.is_empty() || self.restart.load(Relaxed) != 0 || self.dirty.load(Relaxed)
    }

    /// Whether the plugin marked its state as changed since the last take.
    /// Main thread.
    pub(super) fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Relaxed)
    }

    /// Read the values of all parameters again at the next take, as after
    /// `restartComponent(kParamValuesChanged)`. Any thread.
    pub(super) fn ask_rescan(&self) {
        self.restart(RestartFlags::PARAM_VALUES_CHANGED.bits());
    }

    /// Whether a full queue lost an edit since the last take. Main thread.
    pub(super) fn take_lost(&self) -> bool {
        self.lost.swap(false, Relaxed)
    }

    /// The restart flags since the last take. Main thread.
    pub(super) fn take_restart(&self) -> RestartFlags {
        RestartFlags::from_bits_retain(self.restart.swap(0, Relaxed))
    }

    fn restart(&self, flags: i32) {
        self.restart.fetch_or(flags, Relaxed);
        self.mark();
    }

    /// Record what the plugin told of a parameter. A full queue loses it,
    /// and the main thread then reads all values again.
    fn tell(&self, told: Told) {
        if self.edits.push(told) {
            self.mark();
        } else {
            self.lost.store(true, Relaxed);
            self.ask_rescan();
        }
    }

    /// Tell the main loop that the plugin recorded something: a mark,
    /// which the audio thread can make.
    fn mark(&self) {
        if let Some(bell) = self.bell.get() {
            bell.mark();
        }
    }
}

impl Class for Host {
    type Interfaces = (IHostApplication, IComponentHandler, IComponentHandler2, IRunLoop);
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
        self.tell(Told::Begin(id));
        OK
    }

    unsafe fn performEdit(&self, id: ParamID, value: ParamValue) -> tresult {
        self.tell(Told::Value(id, value));
        OK
    }

    unsafe fn endEdit(&self, id: ParamID) -> tresult {
        self.tell(Told::End(id));
        OK
    }

    unsafe fn restartComponent(&self, flags: i32) -> tresult {
        self.restart(flags);
        OK
    }
}

impl IComponentHandler2Trait for Host {
    unsafe fn setDirty(&self, state: TBool) -> tresult {
        if state != 0 {
            self.dirty.store(true, Relaxed);
            self.mark();
        }
        OK
    }

    unsafe fn requestOpenEditor(&self, _name: FIDString) -> tresult {
        FALSE
    }

    unsafe fn startGroupEdit(&self) -> tresult {
        OK
    }

    unsafe fn finishGroupEdit(&self) -> tresult {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_that_a_full_queue_loses_asks_for_a_read_of_all_values() {
        let host = Host::default();
        // SAFETY: The calls take plain values.
        unsafe {
            while host.edits.push(Told::Value(1, 0.5)) {}
            assert_eq!(host.take_restart(), RestartFlags::empty());
            host.performEdit(1, 0.6);
        }
        assert_eq!(host.take_restart(), RestartFlags::PARAM_VALUES_CHANGED);
    }
}
