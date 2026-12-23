//! The LV2 worker: non-real-time work for a plugin, on a thread of its own.

#![expect(clippy::borrow_as_ptr, reason = "debt: pay down")]
#![expect(clippy::redundant_clone, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]

use std::cell::UnsafeCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;


use super::*;

// --- the worker --------------------------------------------------------------

/// Runs a plugin's non-real-time work on its own thread. Requests travel from
/// the audio thread and responses back to it through lock-free byte queues,
/// each message framed by its length.
///
/// In a render the device waits after each `run` until the work it asked
/// for is done: its response then reaches the plugin after the very `run`
/// that asked for it, so a file loaded on a state lane's point plays from
/// that point, the same in every render. (LV2 also lets a host that does
/// not play in real time do the work inside `schedule_work`; Neural Amp
/// Modeler then played some renders differently.)
pub(super) struct Worker {
    /// Written by `schedule_work`, which the plugin calls from its `run`.
    requests: UnsafeCell<rtrb::Producer<u8>>,
    /// Read by the device after each `run`.
    pub(super) responses: UnsafeCell<rtrb::Consumer<u8>>,
    /// Rendering: the device waits after each block for the work it asked.
    pub(super) offline: AtomicBool,
    /// Pieces of work asked for and not done yet.
    pub(super) pending: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

unsafe extern "C" fn respond(queue: *mut c_void, size: u32, data: *const c_void) -> u32 {
    // SAFETY: `queue` is the `*mut Producer<u8>` that the worker thread passed to `work` (below), alive
    // for the call and used only through this callback; the plugin gives `data` and `size` as a
    // readable region it owns for the call, as the LV2 worker interface requires.
    unsafe {
        let queue = &mut *(queue as *mut rtrb::Producer<u8>);
        let data = std::slice::from_raw_parts(data as *const u8, size as usize);
        if write_message(queue, data) { 0 } else { 2 }
    }
}

struct SendPtr<T>(*mut T);
// SAFETY: The pointers sent are the plugin's static worker interface and the instance handle. LV2
// allows `work` to run on a thread other than the one that runs the plugin, and `Worker`'s Drop
// joins the thread before the instance is freed.
unsafe impl<T> Send for SendPtr<T> {}

/// Queue one message, all of it at once: the reader on the other thread must
/// not see its length before its bytes.
pub(super) fn write_message(queue: &mut rtrb::Producer<u8>, data: &[u8]) -> bool {
    let Ok(chunk) = queue.write_chunk_uninit(data.len() + 4) else {
        return false;
    };
    let length = (data.len() as u32).to_le_bytes();
    chunk.fill_from_iter(length.iter().chain(data).copied());
    true
}

pub(super) fn read_message(queue: &mut rtrb::Consumer<u8>, into: &mut Vec<u8>) -> bool {
    if queue.slots() < 4 {
        return false;
    }
    let mut size = [0u8; 4];
    for byte in &mut size {
        *byte = queue.pop().unwrap_or(0);
    }
    into.clear();
    for _ in 0..u32::from_le_bytes(size) {
        // The writer queues a whole message at once, so the bytes are there.
        if into.len() < into.capacity() {
            into.push(queue.pop().unwrap_or(0));
        } else {
            let _ = queue.pop();
        }
    }
    true
}

impl Worker {
    pub(super) fn start(interface: *const WorkerInterface, handle: *mut c_void) -> Self {
        let (requests, mut incoming) = rtrb::RingBuffer::new(WORK_CAPACITY);
        let (outgoing, responses) = rtrb::RingBuffer::new(WORK_CAPACITY);
        let outgoing = Arc::new(std::sync::Mutex::new(outgoing));
        let stop = Arc::new(AtomicBool::new(false));
        let (raw_interface, raw_handle) = (interface as *mut WorkerInterface, handle);
        let pending = Arc::new(AtomicU32::new(0));
        let done = pending.clone();
        let (stopped, to_ui, interface, handle) = (
            stop.clone(),
            outgoing.clone(),
            SendPtr(raw_interface),
            SendPtr(raw_handle),
        );
        let thread = std::thread::spawn(move || {
            let (interface, handle) = (interface, handle);
            let mut message = Vec::with_capacity(WORK_CAPACITY);
            while !stopped.load(Relaxed) {
                while read_message(&mut incoming, &mut message) {
                    let mut outgoing = to_ui.lock().unwrap_or_else(|e| e.into_inner());
                    // SAFETY: `interface` and `handle` belong to the plugin instance, which `Shared::drop` keeps alive
                    // until this thread is joined (the worker is dropped before `lilv_instance_free`); `respond`
                    // is the callback type `work` expects and `outgoing` lives through the call (the guard is held);
                    // `message` is a live buffer of `message.len()` bytes.
                    unsafe {
                        ((*interface.0).work)(
                            handle.0,
                            respond,
                            &mut *outgoing as *mut _ as *mut c_void,
                            message.len() as u32,
                            message.as_ptr().cast(),
                        );
                    }
                    done.fetch_sub(1, std::sync::atomic::Ordering::Release);
                }
                std::thread::park();
            }
        });
        Self {
            requests: UnsafeCell::new(requests),
            responses: UnsafeCell::new(responses),
            offline: AtomicBool::new(false),
            pending,
            stop,
            thread: Some(thread),
        }
    }

    /// Wake the thread to do the work in its queue. The thread sleeps
    /// until then, also when the plugin plays.
    fn wake(&self) {
        if let Some(thread) = &self.thread {
            thread.thread().unpark();
        }
    }

    /// In a render, wait (at most ten seconds) until the worker has done
    /// what was asked of it, so that its responses reach the plugin after
    /// the very block that asked.
    pub(super) fn finish(&self) {
        if !self.offline.load(Relaxed) {
            return;
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while self.pending.load(std::sync::atomic::Ordering::Acquire) > 0
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_micros(200));
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

pub(super) unsafe extern "C" fn schedule_work(handle: *mut c_void, size: u32, data: *const c_void) -> u32 {
    // SAFETY: `handle` is the `OnceLock<Worker>` slot that `host_data` gave the plugin as the schedule
    // handle, which lives in the boxed HostData for as long as the plugin; the plugin calls this
    // from `run` (the audio thread), the only user of `requests`, so the producer is unique, and
    // `data`/`size` are a region it owns for the call.
    unsafe {
        // The handle is the slot the worker is put in once the plugin exists.
        let Some(worker) = (*(handle as *const OnceLock<Worker>)).get() else {
            return 1;
        };
        let data = std::slice::from_raw_parts(data as *const u8, size as usize);
        // Counted before the worker can see it, so the count never goes below 0.
        worker.pending.fetch_add(1, Relaxed);
        if write_message(&mut *worker.requests.get(), data) {
            worker.wake();
            0
        } else {
            worker.pending.fetch_sub(1, Relaxed);
            2
        }
    }
}



#[cfg(test)]
mod tests {
    use super::{read_message, write_message};

    #[test]
    fn a_reader_on_another_thread_never_sees_a_part_of_a_message() {
        const MESSAGES: u32 = 20_000;
        let (mut to, mut from) = rtrb::RingBuffer::new(1 << 12);
        let message = |n: u32| -> Vec<u8> { std::iter::repeat_n(n.to_le_bytes(), 64).flatten().collect() };
        let writer = std::thread::spawn(move || {
            for n in 0..MESSAGES {
                while !write_message(&mut to, &message(n)) {
                    std::thread::yield_now();
                }
            }
        });
        let mut read = Vec::with_capacity(1 << 12);
        for n in 0..MESSAGES {
            while !read_message(&mut from, &mut read) {
                std::hint::spin_loop();
            }
            assert_eq!(read, message(n), "message {n}");
        }
        writer.join().expect("the writer thread ends");
    }
}
