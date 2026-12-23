//! The DAW's side: the main thread's stand-in (parameters, state, editor).
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_possible_wrap, reason = "debt: pay down")]

use std::os::unix::net::UnixStream;
use std::process::Child;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use paw_engine::Waker;
use paw_engine::device::{Change, Controller, HiddenParams, ParamInfo, Ports, test_deadline};
use rustix::process::Signal;
use super::*;
use super::shm::*;
use super::wire::*;
use super::device::*;

// --- the DAW's side: the main thread ---------------------------------------------

/// The main-thread half of the stand-in.
pub(super) struct RemoteController {
    pub(super) name: String,
    /// The plugin's kind, which a test's `sandbox.hang` names ([`KindTest`]).
    pub(super) kind: String,
    pub(super) link: Arc<Link>,
    pub(super) stream: UnixStream,
    pub(super) child: Child,
    pub(super) params: Vec<ParamInfo>,
    pub(super) values: Vec<f64>,
    pub(super) has_editor: bool,
    pub(super) follows_state: bool,
    /// A question stops the blocks of the device in the helper.
    pub(super) question_holds_audio: bool,
    pub(super) ports: Ports,
    /// The parameters that `params` does not give, by the reason.
    pub(super) hidden: HiddenParams,
    pub(super) pending: Vec<Change>,
    /// Why the helper is gone, once it is.
    pub(super) ended: Option<HelperError>,
    pub(super) late_seen: u32,
    /// Blocks answered when last looked at, and since when none have been
    /// while some came late.
    pub(super) answered_seen: u32,
    pub(super) stall: Option<Stall>,
    /// The plugin was given a state or a call when this was the last
    /// block asked of it: its values are read again once it has answered
    /// a later one, as some plugins take a state on only in their next
    /// block. A block under way at that time may have begun before the
    /// state came, so its answer does not count.
    pub(super) reread: Option<u32>,
    /// The engine the device is in ([`Controller::set_waker`]).
    pub(super) engine: Option<Waker>,
    /// The answers that the helper still owes to questions that nobody
    /// waits for any more. They come before the next answer.
    pub(super) owed: usize,
}

impl RemoteController {
    /// Read the values again once the plugin has answered a block that
    /// began after now (see [`reread`](Self::reread)).
    fn reread_after_next_block(&mut self) {
        self.reread = Some(self.link.shm.header().request.load(Ordering::Acquire));
    }

    /// Have the plugin run in the next block, though it said it was at
    /// rest and the engine may rest.
    fn wake(&self) {
        self.link.wake.store(true, Ordering::Relaxed);
        if let Some(engine) = &self.engine {
            engine.wake();
        }
    }

    /// Note that the helper is gone and why, once.
    pub(super) fn end(&mut self, why: HelperError) {
        if self.ended.is_none() {
            self.link.dead.store(true, Ordering::Relaxed);
            // Whatever is waiting for it gives up now.
            futex_wake(&self.link.shm.header().done);
            self.kill();
            self.ended = Some(why);
        }
    }

    /// End the helper and whatever it started.
    fn kill(&mut self) {
        // The helper leads a process group of its own (see `spawn`).
        let _ = rustix::process::kill_process_group(
            rustix::process::Pid::from_child(&self.child),
            rustix::process::Signal::KILL,
        );
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    /// The id of the process of the helper, which is also the id of its
    /// process group.
    pub(super) fn pid(&self) -> i32 {
        self.child.id() as i32
    }

    /// How the process of the helper ended, if it has.
    pub(super) fn exit_status(&mut self) -> Option<std::process::ExitStatus> {
        self.child.try_wait().ok().flatten()
    }

    /// How the helper ended, if it has: the reason it gave, or how its
    /// process ended.
    pub(super) fn exited(&mut self) -> Option<HelperError> {
        match self.child.try_wait() {
            Ok(Some(status)) => Some(HelperError::Exited(
                self.link
                    .shm
                    .header()
                    .reason()
                    .unwrap_or_else(|| describe(status)),
            )),
            _ => None,
        }
    }

    /// Why the helper stopped, when the socket said `heard`: how its process
    /// ended, or `heard` when it runs on. A socket that broke closes a
    /// moment before the end of the process can be read, so this then waits
    /// for the end, but not for long.
    pub(super) fn why_after(&mut self, heard: HelperError) -> HelperError {
        if matches!(heard, HelperError::Broken(_) | HelperError::Disconnected) {
            ends_within(&self.child, END_AFTER_BREAK);
        }
        self.exited().unwrap_or(heard)
    }

    /// Ask the helper for something and wait for its answer, but not
    /// longer than `limit`.
    fn ask(&mut self, request: &Request, limit: Duration) -> Result<Vec<u8>> {
        if let Some(why) = &self.ended {
            bail!("{} is not running: {why}", self.name);
        }
        let outcome = (|| {
            send(&mut self.stream, request)?;
            self.stream.set_read_timeout(Some(limit))?;
            while self.owed > 0 {
                let _ = receive(&mut self.stream)?;
                self.owed -= 1;
            }
            receive(&mut self.stream)
        })();
        match outcome {
            Ok(Ok(answer)) => Ok(answer),
            Ok(Err(reason)) => bail!("{reason}"),
            Err(err) => Err(self.broken(&err, limit)),
        }
    }

    /// End the helper after `err` on its socket: a part of a frame can be
    /// lost, so nothing after it can be read.
    fn broken(&mut self, err: &std::io::Error, limit: Duration) -> anyhow::Error {
        let why = self.why_after(HelperError::of_io(err, HelperError::Silent(limit)));
        self.end(why.clone());
        anyhow::anyhow!("{} stopped: {why}", self.name)
    }

    /// Whether an answer of the helper can be read within `limit`.
    fn has_answer_within(&self, limit: Duration) -> bool {
        use rustix::event::{PollFd, PollFlags, Timespec, poll};
        let Ok(limit) = Timespec::try_from(limit) else { return false };
        let mut answer = [PollFd::new(&self.stream, PollFlags::IN)];
        matches!(poll(&mut answer, Some(&limit)), Ok(ready) if ready > 0)
    }

    /// The answer to a question, when it comes within `limit`.
    pub(super) fn question_within(&mut self, method: &str, data: &[u8], limit: Duration) -> Result<Vec<u8>> {
        if let Some(why) = &self.ended {
            bail!("{} is not running: {why}", self.name);
        }
        if self.owed > 0 && !self.has_answer_within(Duration::ZERO) {
            bail!("{} has not answered an earlier question yet", self.name);
        }
        self.stream.set_read_timeout(Some(QUICK_LIMIT))?;
        send(&mut self.stream, &Request::Call { method: method.into(), data }).map_err(|err| self.broken(&err, QUICK_LIMIT))?;
        self.owed += 1;
        let until = Instant::now() + limit;
        while self.has_answer_within(until.saturating_duration_since(Instant::now())) {
            let answer = receive(&mut self.stream).map_err(|err| self.broken(&err, QUICK_LIMIT))?;
            self.owed -= 1;
            if self.owed == 0 {
                return answer.map_err(anyhow::Error::msg);
            }
        }
        tracing::warn!("{} did not answer `{method}` in {limit:?}", self.name);
        bail!("{} did not answer `{method}` in {limit:?}", self.name)
    }

    /// Tell the helper something that needs no answer.
    fn tell(&mut self, request: &Request) {
        if self.ended.is_none() && send(&mut self.stream, request).is_err() {
            let why = self.why_after(HelperError::Disconnected);
            self.end(why);
        }
    }

    /// Read the values of the plugin again, and give the values that the
    /// read replaced. The helper reads the values, then puts each change
    /// that the plugin made by itself in the ring, then answers. Those
    /// changes are taken first: each keeps the value before it, and a value
    /// that the ring told is newer than the answer.
    pub(super) fn refresh_values(&mut self) -> Vec<f64> {
        let mut replaced = self.values.clone();
        if let Ok(answer) = self.ask(&Request::Values, QUICK_LIMIT)
            && let Some(values) = read_values(&answer)
        {
            let from = self.pending.len();
            self.take_ring_changes();
            replaced.clone_from(&self.values);
            for (index, (slot, value)) in self.values.iter_mut().zip(values).enumerate() {
                if !self.pending[from..].iter().any(|change| change.index == index) {
                    *slot = value.unwrap_or(*slot);
                }
            }
        }
        replaced
    }

    /// Take the changes that the plugin made by itself from the ring.
    fn take_ring_changes(&mut self) {
        let shm = &self.link.shm;
        let header = shm.header();
        let head = header.change_head.load(Ordering::Acquire);
        let mut tail = header.change_tail.load(Ordering::Relaxed);
        while tail != head {
            let change = shm.change(tail);
            if let Some(slot) = self.values.get_mut(change.index as usize) {
                let known = std::mem::replace(slot, change.value);
                let before = if change.before.is_nan() { known } else { change.before };
                self.pending.push(Change {
                    index: change.index as usize,
                    value: change.value,
                    edit: change.flags & ChangeSlot::EDIT != 0,
                    gesture: change.flags & ChangeSlot::GESTURE != 0,
                    before: Some(before),
                });
            }
            tail = tail.wrapping_add(1);
        }
        header.change_tail.store(tail, Ordering::Release);
    }
}

/// Whether a thread of a process runs now or waits for the disk, apart
/// from the thread that runs the plugin's blocks: the plugin's own work.
/// None when the process's threads cannot be read.
fn threads_working(pid: u32) -> Option<bool> {
    let tasks = std::fs::read_dir(format!("/proc/{pid}/task")).ok()?;
    let working = tasks.flatten().any(|task| {
        let Ok(stat) = std::fs::read_to_string(task.path().join("stat")) else {
            // The thread ended after the folder was read.
            return false;
        };
        // `tid (name) state ...`: the name may hold spaces and parentheses.
        let (Some(open), Some(close)) = (stat.find('('), stat.rfind(')')) else {
            return false;
        };
        let name = &stat[open + 1..close];
        let state = stat[close + 1..].trim_start().chars().next();
        name != super::serve::AUDIO_THREAD && matches!(state, Some('R' | 'D'))
    });
    Some(working)
}

fn describe(status: std::process::ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt;
    match (status.signal(), status.code()) {
        (Some(signal), _) if signal == Signal::SEGV.as_raw() => "it crashed (a memory fault)".into(),
        (Some(signal), _) if signal == Signal::ABORT.as_raw() => "it crashed (it aborted)".into(),
        (Some(signal), _) if signal == Signal::KILL.as_raw() => "it was killed".into(),
        (Some(signal), _) => format!("it crashed (signal {signal})"),
        (None, Some(code)) => format!("its process ended with code {code}"),
        _ => "its process ended".into(),
    }
}

impl Controller for RemoteController {
    fn params(&self) -> Vec<ParamInfo> {
        self.params.clone()
    }

    fn hidden_params(&self) -> Option<&HiddenParams> {
        Some(&self.hidden).filter(|hidden| !hidden.is_empty())
    }

    fn value(&self, index: usize) -> Option<f64> {
        self.values.get(index).copied()
    }

    fn set_value(&mut self, index: usize, value: f64) {
        if let Some(slot) = self.values.get_mut(index) {
            *slot = value;
        }
        self.tell(&Request::SetValue {
            index: index as u32,
            value,
        });
    }

    fn save_state(&mut self) -> Result<Option<Vec<u8>>> {
        Ok(from_optional(self.ask(&Request::SaveState, STATE_LIMIT)?))
    }

    fn load_state(&mut self, state: &[u8]) -> Result<()> {
        self.ask(&Request::LoadState(state), STATE_LIMIT)?;
        // The mark comes first: a block that the wake starts counts.
        self.reread_after_next_block();
        self.wake();
        self.refresh_values();
        Ok(())
    }

    fn question_holds_audio(&self) -> bool {
        self.question_holds_audio
    }

    fn follows_state(&self) -> bool {
        self.follows_state
    }

    fn state_pending(&self) -> bool {
        self.reread.is_some() && self.ended.is_none()
    }

    fn ports(&self) -> Ports {
        self.ports.clone()
    }

    #[expect(clippy::float_cmp, reason = "a value is sent when it differs from the known one at all")]
    fn idle(&mut self) {
        if self.ended.is_none()
            && let Some(how) = self.exited()
        {
            self.end(how);
        }
        self.take_ring_changes();
        let header = self.link.shm.header();
        // The plugin asked for a block in its helper.
        if header.wake.swap(0, Ordering::Acquire) != 0 {
            self.wake();
        }
        // The values of a state the plugin has taken on since.
        if let Some(asked) = self.reread
            && (header.done.load(Ordering::Acquire).wrapping_sub(asked) as i32) > 0
        {
            self.reread = None;
            let before = self.refresh_values();
            // Read back by the host: the echo of the state.
            for (index, (old, new)) in before.iter().zip(&self.values).enumerate() {
                if old != new {
                    self.pending.push(Change::echo(index, *new));
                }
            }
        }
    }

    fn take_changes(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.pending)
    }

    fn gesture_held(&self) -> bool {
        self.ended.is_none() && self.link.shm.header().gesture_held.load(Ordering::Acquire) != 0
    }

    fn take_dirty(&mut self) -> bool {
        self.ended.is_none() && self.link.shm.header().dirty.swap(0, Ordering::AcqRel) != 0
    }

    fn value_text(&mut self, index: usize, value: f64) -> Option<String> {
        let request = Request::ValueText {
            index: index as u32,
            value,
        };
        let answer = self.ask(&request, QUICK_LIMIT).ok()?;
        (!answer.is_empty()).then(|| String::from_utf8_lossy(&answer).into_owned())
    }

    fn text_value(&mut self, index: usize, text: &str) -> Option<f64> {
        let request = Request::TextValue {
            index: index as u32,
            text: text.into(),
        };
        crate::bytes::le_f64(&self.ask(&request, QUICK_LIMIT).ok()?, 0)
    }

    fn has_editor(&self) -> bool {
        self.has_editor
    }

    fn editor_open(&self) -> bool {
        self.ended.is_none() && self.link.shm.header().editor_open.load(Ordering::Relaxed) != 0
    }

    fn open_editor(&mut self, title: &str) -> Result<()> {
        self.ask(&Request::OpenEditor(title.into()), STATE_LIMIT)
            .map(|_| ())
    }

    fn close_editor(&mut self) {
        self.tell(&Request::CloseEditor);
        self.link.shm.header().editor_open.store(0, Ordering::Relaxed);
    }

    fn latency(&self) -> u32 {
        self.link.shm.header().latency.load(Ordering::Relaxed)
    }

    fn set_waker(&mut self, waker: Waker) {
        self.engine = Some(waker);
    }

    fn set_offline(&mut self, offline: bool) {
        self.link
            .shm
            .header()
            .offline
            .store(offline as u32, Ordering::Relaxed);
        self.tell(&Request::SetOffline(offline));
    }

    fn call(&mut self, method: &str, data: &[u8]) -> Result<Vec<u8>> {
        // What the stand-in knows itself: the helper's process, and how
        // many blocks it did not answer in time.
        match method {
            "sandbox.pid" => return Ok(self.child.id().to_string().into_bytes()),
            // For tests: this helper, and those of its kind started from
            // now on, stop answering blocks, until "0" ([`KindTest`]).
            "sandbox.hang" => {
                set_kind_test(&self.kind, |test| test.hang = data != b"0");
                if self.ended.is_some() {
                    return Ok(Vec::new());
                }
            }
            // For tests: a render waits this many milliseconds for a block
            // of the plugins of this kind made from now on ("0": as long
            // as for any plugin).
            "sandbox.deadline" => {
                let deadline = test_deadline(data)?;
                set_kind_test(&self.kind, |test| test.deadline = deadline);
                return Ok(Vec::new());
            }
            "sandbox.late" => {
                return Ok(self
                    .link
                    .late
                    .load(Ordering::Relaxed)
                    .to_string()
                    .into_bytes());
            }
            _ => {}
        }
        let request = Request::Call {
            method: method.into(),
            data,
        };
        let answer = self.ask(&request, STATE_LIMIT)?;
        self.reread_after_next_block();
        self.wake();
        // A preset sets the plugin's parameters anew.
        if method == paw_engine::device::method::PRESET_LOAD {
            self.refresh_values();
        }
        Ok(answer)
    }

    fn missing_files(&mut self) -> Result<Option<paw_engine::device::MissingFiles>> {
        let method = paw_engine::device::method::MISSING_FILES.into();
        match self.ask(&Request::Call { method, data: &[] }, QUICK_LIMIT) {
            Ok(answer) => Ok(paw_engine::device::MissingFiles::of_answer(&answer)),
            Err(err) if self.ended.is_some() => Err(err),
            Err(_) => Ok(None),
        }
    }

    /// The helper runs on when it does not answer in [`QUESTION_LIMIT`]:
    /// the log tells it, and the late answer goes unread. Until it comes,
    /// each further question fails at once.
    fn question(&mut self, method: &str, data: &[u8]) -> Result<Vec<u8>> {
        self.question_within(method, data, QUESTION_LIMIT)
    }

    fn late_blocks(&self) -> u64 {
        self.link.late.load(Ordering::Relaxed) as u64
    }

    fn prepare(&mut self, method: &str, data: &[u8]) -> Result<Option<Vec<u8>>> {
        let request = Request::Prepare {
            method: method.into(),
            data,
        };
        Ok(from_optional(self.ask(&request, STATE_LIMIT)?))
    }

    fn threads_working(&self) -> Option<bool> {
        if self.ended.is_some() {
            return None;
        }
        threads_working(self.child.id())
    }

    fn health(&mut self) -> Option<String> {
        let late = self.link.late.load(Ordering::Relaxed);
        let answered = self.link.answered.load(Ordering::Relaxed);
        let late_before = std::mem::replace(&mut self.late_seen, late);
        let answered_before = std::mem::replace(&mut self.answered_seen, answered);
        // Late now and then is a slow plugin; late every time for a while,
        // with no answer in between, is a plugin that has hung.
        if self.ended.is_none() && self.link.dead.load(Ordering::Relaxed) {
            // Given up on by the audio side: a render it did not answer, or
            // one it stopped in, saying why.
            let why = self.link.shm.header().reason();
            self.end(why.map_or(HelperError::LateInRender, HelperError::Exited));
        } else if answered != answered_before {
            self.stall = None;
        } else if late != late_before || self.stall.is_some() {
            let late_ns = self.link.late_ns.load(Ordering::Relaxed);
            let stall = self.stall.get_or_insert_with(|| Stall::new(late_ns));
            if stall.over(late_ns, STALL_LIMIT) {
                self.end(HelperError::Stalled(STALL_LIMIT));
            }
        }
        self.ended.as_ref().map(ToString::to_string)
    }
}

/// A helper that came late and has answered no block since.
pub(super) struct Stall {
    since: Instant,
    /// [`Link::late_ns`] when the stall began.
    late_ns: u64,
}

impl Stall {
    fn new(late_ns: u64) -> Self {
        Self { since: Instant::now(), late_ns }
    }

    /// The stall has gone on for `limit`: on the wall clock, or in the
    /// sound time of the blocks that were late since it began. On a
    /// sound card the two go together. The stepped backend plays blocks
    /// faster than the wall clock, and only the sound time is the same in
    /// each run.
    fn over(&self, late_ns: u64, limit: Duration) -> bool {
        self.since.elapsed() >= limit || late_for(self.late_ns, late_ns, limit)
    }
}

/// The blocks that were late from `from_ns` to `to_ns` of late sound time
/// (see [`Link::late_ns`]) add up to `limit`.
fn late_for(from_ns: u64, to_ns: u64, limit: Duration) -> bool {
    u128::from(to_ns.saturating_sub(from_ns)) >= limit.as_nanos()
}

/// How long the end of a process is waited for after its socket broke.
const END_AFTER_BREAK: Duration = Duration::from_millis(100);

/// Wait at most `limit` for `child` to end, on a descriptor of the process
/// that the system makes readable when it ends. False when it did not end,
/// or when the wait failed.
fn ends_within(child: &std::process::Child, limit: Duration) -> bool {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    use rustix::process::{Pid, PidfdFlags, pidfd_open};
    let Ok(process) = pidfd_open(Pid::from_child(child), PidfdFlags::empty()) else {
        return false;
    };
    let Ok(limit) = Timespec::try_from(limit) else {
        return false;
    };
    let mut ended = [PollFd::new(&process, PollFlags::IN)];
    matches!(poll(&mut ended, Some(&limit)), Ok(ready) if ready > 0)
}

impl Drop for RemoteController {
    fn drop(&mut self) {
        if self.ended.is_none() {
            self.link.shm.header().quit.store(1, Ordering::Release);
            futex_wake(&self.link.shm.header().request);
            let _ = send(&mut self.stream, &Request::Quit);
            // Most plugins are gone in a moment; none is waited for long.
            if ends_within(&self.child, Duration::from_millis(1500)) && matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
        }
        self.link.dead.store(true, Ordering::Relaxed);
        self.kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stepped backend plays late blocks faster than the wall clock:
    /// their sound time alone ends a stall.
    #[test]
    fn a_stall_is_over_after_its_limit_of_late_sound() {
        let limit = Duration::from_secs(2);
        assert!(!late_for(1_000, 1_000 + 1_999_999_999, limit));
        assert!(late_for(1_000, 1_000 + 2_000_000_000, limit));
    }
}
