//! The helper's side: the plugin-host process.
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_possible_wrap, reason = "debt: pay down")]

use std::io::Read;
use std::ops::ControlFlow;
use std::os::fd::{FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use paw_engine::device::{Controller, Device, Instance, Io, ParamInfo};
use crate::bytes::le_u32;
use paw_engine::priority::{self, Scheduling};
use paw_engine::{MAX_PAIRS, ProcessCtx, Quality, Waker};
use super::*;
use super::shm::*;
use super::wire::*;

// --- the helper ------------------------------------------------------------------

/// The name of the helper's thread that runs the plugin's blocks. The
/// host reads the other threads to see whether the plugin's own work goes on.
pub(super) const AUDIO_THREAD: &str = "plugin-audio";

/// A controller for a plugin that has none: nothing to set, nothing to save.
struct NoController;

impl Controller for NoController {
    fn params(&self) -> Vec<ParamInfo> {
        Vec::new()
    }
    fn value(&self, _index: usize) -> Option<f64> {
        None
    }
    fn save_state(&mut self) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
    fn load_state(&mut self, _state: &[u8]) -> Result<()> {
        Ok(())
    }
}

/// The helper's audio thread: do each block that is asked for.
fn audio_loop(shm: Arc<Shm>, device: Box<dyn Device>) {
    paw_engine::no_denormals();
    let header = shm.header();
    let mut turn = shm.turn();
    let mut audio = AudioSide::new(device, shm.max_block);
    let mut seen = 0u32;
    let mut scheduling = (0u32, 0u32);
    while let Some(asked) = wait_for_block(header, seen) {
        follow_scheduling(header, &mut scheduling);
        audio.run(&mut shm.block(&mut turn));
        seen = asked;
        header.done.store(asked, Ordering::Release);
        futex_wake(&header.done);
    }
}

/// Wait until the DAW asks for a block after `seen`, and return its number;
/// `None` when the DAW says to quit.
fn wait_for_block(header: &Header, seen: u32) -> Option<u32> {
    loop {
        let asked = header.request.load(Ordering::Acquire);
        if header.quit.load(Ordering::Acquire) != 0 {
            return None;
        }
        if asked == seen {
            futex_wait(&header.request, seen, Duration::from_millis(200));
            continue;
        }
        if TEST_HANG.load(Ordering::Relaxed) {
            // As a plugin stuck in its processing would: no answer, ever.
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        return Some(asked);
    }
}

/// Run as the DAW's audio thread does, where the system allows it: take
/// the scheduling policy and priority that the DAW put in the header, when
/// they differ from `current`.
fn follow_scheduling(header: &Header, current: &mut (u32, u32)) {
    let wanted = (
        header.policy.load(Ordering::Relaxed),
        header.priority.load(Ordering::Relaxed),
    );
    if wanted == *current {
        return;
    }
    *current = wanted;
    // A refused change (no right to run real-time) leaves the thread as it
    // is, and the plugin still runs.
    let _ = priority::set(Scheduling {
        policy: wanted.0 as i32,
        priority: wanted.1 as i32,
    });
}

/// The block's transport, as the device reads it.
fn process_ctx(head: &BlockContext) -> ProcessCtx {
    ProcessCtx {
        sample_rate: head.sample_rate,
        tempo: head.tempo,
        sig_num: head.sig_num,
        sig_den: head.sig_den,
        playing: head.playing != 0,
        position: head.position,
        seconds: head.seconds,
        bar: head.bar,
        bar_start: head.bar_start,
        // Only plugins run here, and they do not read it.
        quality: Quality::Full,
    }
}

/// What the helper's audio thread keeps from one block to the next, all
/// made before the first block: a block allocates nothing.
struct AudioSide {
    device: Box<dyn Device>,
    max_block: usize,
    events: paw_engine::EventBuf,
    /// The further output pairs, filled by the plugin and then copied over;
    /// those not asked for are put `aside` while it runs.
    outs: Vec<Option<[Vec<f32>; 2]>>,
    aside: Vec<Option<[Vec<f32>; 2]>>,
}

impl AudioSide {
    fn new(device: Box<dyn Device>, max_block: usize) -> Self {
        Self {
            device,
            max_block,
            events: paw_engine::EventBuf::with_capacity(EVENTS),
            outs: (0..MAX_PAIRS - 1)
                .map(|_| Some([vec![0.0; max_block], vec![0.0; max_block]]))
                .collect(),
            aside: (0..MAX_PAIRS - 1).map(|_| None).collect(),
        }
    }

    /// One block: what came with it in, the plugin's processing, and what
    /// it made out.
    fn run(&mut self, block: &mut Block) {
        let frames = (block.context.frames as usize).min(self.max_block);
        self.take_params(block);
        self.take_events(block);
        self.take_messages(block);
        let ctx = process_ctx(block.context);
        self.process(block, &ctx, frames);
        self.give_events(block);
    }

    fn take_params(&mut self, block: &Block) {
        for mv in &block.params[..(block.context.params_in as usize).min(PARAMS)] {
            self.device.set_param(mv.index, mv.value);
        }
    }

    fn take_events(&mut self, block: &Block) {
        self.events.clear();
        for event in &block.events[..(block.context.events_in as usize).min(EVENTS)] {
            self.events.push(*event);
        }
    }

    /// The block's messages, each its frame and its length in 4 bytes and
    /// then its bytes; a message cut short is passed over.
    fn take_messages(&mut self, block: &Block) {
        let messages = &block.messages[..(block.context.messages_in as usize).min(MESSAGES)];
        let mut at = 0;
        while let (Some(frame), Some(len)) = (le_u32(messages, at), le_u32(messages, at + 4)) {
            let len = len as usize;
            if let Some(data) = messages.get(at + 8..at + 8 + len) {
                self.device.message(frame, data);
            }
            at += 8 + len;
        }
    }

    /// Let the plugin process the block in place, with the side-chain and
    /// the further output pairs that the DAW asked for.
    fn process(&mut self, block: &mut Block, ctx: &ProcessCtx, frames: usize) {
        let keyed = block.context.keyed != 0;
        let wanted = block.context.outs;
        let pairs = (u32::BITS - wanted.leading_zeros()) as usize;
        self.ready_outputs(wanted, frames);
        let Block {
            left, right, key: [key_l, key_r], ..
        } = &mut *block;
        let mut io = Io {
            left: &mut left[..frames],
            right: &mut right[..frames],
            events: &mut self.events,
            sidechain: keyed.then_some([&key_l[..frames], &key_r[..frames]]),
            outputs: &mut self.outs[..pairs.min(MAX_PAIRS - 1)],
        };
        self.device.process(ctx, &mut io);
        for (pair, out) in self.outs.iter().enumerate() {
            if let Some([l, r]) = out {
                block.out(pair, 0)[..frames].copy_from_slice(&l[..frames]);
                block.out(pair, 1)[..frames].copy_from_slice(&r[..frames]);
            }
        }
    }

    /// Put in `outs` the further output pairs that `wanted` asks for, a bit
    /// each, silent; the others aside.
    fn ready_outputs(&mut self, wanted: u32, frames: usize) {
        for (pair, (out, put)) in self.outs.iter_mut().zip(self.aside.iter_mut()).enumerate() {
            // Swapped, not made or freed: what is asked for is in `outs`.
            if (wanted >> pair & 1 != 0) != out.is_some() {
                std::mem::swap(out, put);
            }
            if let Some([l, r]) = out {
                l[..frames].fill(0.0);
                r[..frames].fill(0.0);
            }
        }
    }

    /// The events that the plugin made, and whether it is at rest.
    fn give_events(&mut self, block: &mut Block) {
        let out = self.events.as_slice();
        let count = out.len().min(EVENTS);
        block.events[..count].copy_from_slice(&out[..count]);
        block.context.events_out = count as u32;
        block.context.resting = self.device.resting() as u32;
    }
}

/// Run as a plugin's helper: `args` are the plugin's kind, the socket and
/// the shared memory handed over by the DAW, the sample rate, the largest
/// block, the test word, and where the plugin is ([`crate::PluginSource`],
/// as JSON). The helper makes the plugin from that alone: it does not scan
/// and does not read the plugin cache. `dirs` gives the folders of the
/// libraries and presets that the plugin needs. Returns the process's
/// exit code.
///
/// # Safety
///
/// As for [`serve_with`]: the socket and the shared memory in `args` are
/// file descriptors that this process owns and that nothing else takes,
/// and no other thread is running yet.
pub unsafe fn serve(args: &[String], dirs: &crate::PluginDirs) -> i32 {
    let source = source_of(args);
    let make = |kind: &str, rate: f32, max_block: usize| make_plugin(kind, source?, dirs, rate, max_block);
    // SAFETY: The caller makes the same promises to this function.
    unsafe { serve_with(args, make) }
}

/// Make the plugin `kind` at `source` in this process.
fn make_plugin(
    kind: &str,
    source: crate::PluginSource,
    dirs: &crate::PluginDirs,
    rate: f32,
    max_block: usize,
) -> Result<Instance> {
    source
        .factory(source.helper_info(kind), dirs)
        .with_context(|| format!("`{kind}` has an id that its format cannot use"))?
        .create(rate, max_block)
}

/// Run as the helper of a device that `make` makes from its kind, the
/// sample rate and the largest block, as [`serve`] does for plugins.
///
/// # Safety
///
/// `args[1]` (the socket) and `args[2]` (the shared memory) are the
/// numbers of open file descriptors that this process owns, inherited from
/// the DAW that started it, and that nothing else in the process uses or
/// closes: this takes ownership of them. No other thread is running yet,
/// since it repairs the display's environment ([`crate::repair_display_env`]).
pub unsafe fn serve_with(
    args: &[String],
    make: impl FnOnce(&str, f32, usize) -> Result<Instance>,
) -> i32 {
    // SAFETY: The caller makes the same promises to this function.
    match unsafe { run(args, make) } {
        Ok(()) => 0,
        Err(err) => {
            // The standard error of a helper is the pipe that paw reads
            // into its log (factory.rs).
            tracing::error!("plugin-host: {err:#}");
            1
        }
    }
}

/// Where the plugin is, as the DAW gives it after the test word.
fn source_of(args: &[String]) -> Result<crate::PluginSource> {
    let [_kind, _sock, _shm, _rate, _block, _test, source, ..] = args else {
        bail!("the helper of a plugin was not told where the plugin is");
    };
    serde_json::from_str(source).with_context(|| format!("where the plugin is makes no sense: {source}"))
}

/// The helper from start to end: [`serve_with`] less its exit code.
///
/// # Safety
///
/// As for [`serve_with`].
unsafe fn run(args: &[String], make: impl FnOnce(&str, f32, usize) -> Result<Instance>) -> Result<()> {
    let [kind, sock, shm, rate, block, test, ..] = args else {
        bail!("usage: plugin-host <kind> <socket> <memory> <sample rate> <block> <test> [source]");
    };
    let test = HelperTest::parse(test)?;
    // SAFETY: The caller promised that `sock` names an open file descriptor that this process owns
    // and nothing else takes; it is taken once, here.
    let mut stream = unsafe { UnixStream::from_raw_fd(sock.parse::<RawFd>()?) };
    let max_block: usize = block.parse()?;
    let shm = Arc::new(Shm::map(
        // SAFETY: The caller promised that `shm` names an open file descriptor that this process
        // owns and nothing else takes; it is taken once, here.
        unsafe { OwnedFd::from_raw_fd(shm.parse::<RawFd>()?) },
        max_block,
    )?);
    if shm.header().magic != MAGIC {
        bail!("the shared memory is not the DAW's");
    }
    follow_test(test);
    crate::name_main_thread();
    let instance = match make(kind, rate.parse()?, max_block) {
        Ok(instance) => instance,
        Err(err) => {
            answer(&mut stream, Err(&format!("{err:#}")))?;
            return Ok(());
        }
    };
    let controller = instance
        .controller
        .unwrap_or_else(|| Box::new(NoController));
    let mut helper = Helper::greet(controller, shm, stream)?;
    let audio = {
        let shm = helper.shm.clone();
        let device = instance.device;
        std::thread::Builder::new()
            .name(AUDIO_THREAD.into())
            .spawn(move || audio_loop(shm, device))?
    };
    helper.serve()?;
    let header = helper.shm.header();
    header.quit.store(1, Ordering::Release);
    futex_wake(&header.request);
    let _ = audio.join();
    helper.controller.close_editor();
    Ok(())
}

/// Do what a test asked of the helper (see [`HelperTest`]): make the audio
/// thread stop answering (see [`TEST_HANG`]), or wait, before the plugin
/// is made, until the DAW ends the helper: as a helper whose plugin waits
/// on a dead network mount.
fn follow_test(test: HelperTest) {
    if test.blocks_hang {
        TEST_HANG.store(true, Ordering::Relaxed);
    }
    if test.start_hangs {
        loop {
            std::thread::park();
        }
    }
}

/// The helper's main thread: requests from the DAW, and the plugin's own
/// housekeeping (its editor's events among it) in between.
///
/// The fields drop in this order: the plugin before the shared memory and
/// the socket, so the DAW sees the socket close last.
struct Helper {
    controller: Box<dyn Controller>,
    /// What the plugin wakes when it asks for a block: passed on to the
    /// DAW in the header ([`Header::wake`]).
    waker: Waker,
    shm: Arc<Shm>,
    stream: UnixStream,
    /// How many parameters the plugin said it has in its [`Hello`].
    count: usize,
}

impl Helper {
    /// Tell the DAW what the plugin is: its [`Hello`], and its latency in
    /// the header.
    fn greet(mut controller: Box<dyn Controller>, shm: Arc<Shm>, mut stream: UnixStream) -> Result<Self> {
        let waker = Waker::default();
        controller.set_waker(waker.clone());
        let params = controller.params();
        let values: Vec<f64> = (0..params.len())
            .map(|i| controller.value(i).unwrap_or(0.0))
            .collect();
        let ports = controller.ports();
        let hello = Hello {
            params,
            values,
            has_editor: controller.has_editor(),
            follows_state: controller.follows_state(),
            question_holds_audio: controller.question_holds_audio(),
            sidechain: ports.sidechain,
            outputs: ports.outputs,
            hidden: controller.hidden_params().cloned().unwrap_or_default(),
        };
        shm.header()
            .latency
            .store(controller.latency(), Ordering::Relaxed);
        answer(&mut stream, Ok(&hello.to_vec()?))?;
        Ok(Self {
            count: hello.params.len(),
            controller,
            waker,
            shm,
            stream,
        })
    }

    /// Serve until the DAW quits or goes, or the plugin stops working.
    fn serve(&mut self) -> Result<()> {
        self.stream.set_read_timeout(Some(Duration::from_millis(10)))?;
        let mut pending: Vec<u8> = Vec::new();
        loop {
            if self.read(&mut pending).is_break() {
                return Ok(());
            }
            while let Some(frame) = take_frame(&mut pending) {
                // A request this helper does not know, or one too short to
                // say what it asks, is passed over.
                let Some(request) = frame.split_first().and_then(|(&op, payload)| {
                    Request::decode(Op::from_repr(op)?, payload)
                }) else {
                    continue;
                };
                if self.handle(request)?.is_break() {
                    return Ok(());
                }
            }
            if self.housekeeping().is_break() {
                return Ok(());
            }
        }
    }

    /// Add what the DAW sent to `pending`, waiting up to the read time
    /// limit; break when the socket is closed or broken.
    fn read(&mut self, pending: &mut Vec<u8>) -> ControlFlow<()> {
        let mut chunk = [0u8; 65536];
        match self.stream.read(&mut chunk) {
            Ok(0) => return ControlFlow::Break(()),
            Ok(n) => pending.extend_from_slice(&chunk[..n]),
            Err(err)
                if matches!(
                    err.kind(),
                    std::io::ErrorKind::WouldBlock
                        | std::io::ErrorKind::TimedOut
                        | std::io::ErrorKind::Interrupted
                ) => {}
            Err(_) => return ControlFlow::Break(()),
        }
        ControlFlow::Continue(())
    }

    /// Do what one request asks, and answer it if it has an answer; break
    /// on [`Request::Quit`].
    fn handle(&mut self, request: Request) -> Result<ControlFlow<()>> {
        let controller = &mut self.controller;
        let reply = match request {
            Request::SetValue { index, value } => {
                controller.set_value(index as usize, value);
                return Ok(ControlFlow::Continue(()));
            }
            Request::CloseEditor => {
                controller.close_editor();
                self.publish_editor();
                return Ok(ControlFlow::Continue(()));
            }
            Request::SetOffline(offline) => {
                controller.set_offline(offline);
                return Ok(ControlFlow::Continue(()));
            }
            Request::Quit => return Ok(ControlFlow::Break(())),
            Request::SaveState => controller.save_state().map(optional),
            Request::LoadState(state) => controller.load_state(state).map(|()| Vec::new()),
            Request::OpenEditor(title) => {
                let opened = controller.open_editor(&title).map(|()| Vec::new());
                self.publish_editor();
                opened
            }
            Request::ValueText { index, value } => Ok(controller
                .value_text(index as usize, value)
                .unwrap_or_default()
                .into_bytes()),
            Request::TextValue { index, text } => Ok(controller
                .text_value(index as usize, &text)
                .map(|v| v.to_le_bytes().to_vec())
                .unwrap_or_default()),
            Request::Prepare { method, data } => controller.prepare(&method, data).map(optional),
            Request::Call { method, data } if method == "sandbox.hang" => {
                TEST_HANG.store(data != b"0", Ordering::Relaxed);
                Ok(Vec::new())
            }
            Request::Call { method, data } => controller.call(&method, data),
            Request::Values => {
                let values = self.values();
                self.publish_changes();
                values
            }
        };
        self.reply(reply)?;
        Ok(ControlFlow::Continue(()))
    }

    /// Tell the DAW in the header whether the editor is open. A request
    /// that opens or closes the editor does it before its answer, so the
    /// DAW reads the new state as soon as the request returns.
    fn publish_editor(&self) {
        self.shm
            .header()
            .editor_open
            .store(u32::from(self.controller.editor_open()), Ordering::Relaxed);
    }

    /// The parameters' values, as a JSON array.
    fn values(&self) -> Result<Vec<u8>> {
        let values: Vec<f64> = (0..self.count)
            .map(|i| self.controller.value(i).unwrap_or(0.0))
            .collect();
        Ok(serde_json::to_vec(&values)?)
    }

    /// Answer a request, or say why it failed.
    fn reply(&mut self, reply: Result<Vec<u8>>) -> Result<()> {
        // A blocking write: answers can be large.
        self.stream.set_write_timeout(Some(STATE_LIMIT))?;
        match reply {
            Ok(bytes) => answer(&mut self.stream, Ok(&bytes))?,
            Err(err) => answer(&mut self.stream, Err(&format!("{err:#}")))?,
        }
        Ok(())
    }

    /// The plugin's own work between requests, and what the DAW reads of
    /// it in the header. Break when the plugin has stopped working.
    fn housekeeping(&mut self) -> ControlFlow<()> {
        self.publish_changes();
        let header = self.shm.header();
        // A device that has stopped working by itself (a script that
        // failed) says why, and its helper ends: the DAW shows it as
        // stopped, with that reason.
        if let Some(why) = self.controller.health() {
            header.set_reason(&why);
            return ControlFlow::Break(());
        }
        header
            .latency
            .store(self.controller.latency(), Ordering::Relaxed);
        self.publish_editor();
        header
            .gesture_held
            .store(u32::from(self.controller.gesture_held()), Ordering::Release);
        if self.controller.take_dirty() {
            header.dirty.store(1, Ordering::Release);
        }
        if self.waker.take() {
            header.wake.store(1, Ordering::Release);
        }
        ControlFlow::Continue(())
    }

    /// Put the changes that the plugin made by itself in the ring of the
    /// DAW. A values request reads the values first and then does it, so
    /// each change in a value that the answer holds is in the ring before
    /// the answer.
    fn publish_changes(&mut self) {
        let header = self.shm.header();
        self.controller.idle();
        for change in self.controller.take_changes() {
            let head = header.change_head.load(Ordering::Relaxed);
            // A reader that has fallen a whole ring behind loses the oldest.
            self.shm.put_change(
                head,
                ChangeSlot {
                    index: change.index as u32,
                    flags: (u32::from(change.edit) * ChangeSlot::EDIT) | (u32::from(change.gesture) * ChangeSlot::GESTURE),
                    value: change.value,
                    before: change.before.unwrap_or(f64::NAN),
                },
            );
            header
                .change_head
                .store(head.wrapping_add(1), Ordering::Release);
        }
    }
}

/// Take one whole frame (its length in 4 bytes, then it) from the front of
/// `pending`, without its length; `None` until one has come in full.
fn take_frame(pending: &mut Vec<u8>) -> Option<Vec<u8>> {
    let length = le_u32(pending, 0)? as usize;
    if pending.len() < 4 + length {
        return None;
    }
    Some(pending.drain(..4 + length).skip(4).collect())
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use super::*;
    use super::super::controller::RemoteController;
    use super::super::device::Link;
    use crate::tests::stub;

    #[test]
    fn a_helper_makes_its_plugin_from_the_source_with_no_folder_to_scan() {
        let (dir, library) = stub();
        let source = crate::PluginSource::Clap { library, id: "dev.paw.stub".into() };
        let args: Vec<String> = ["clap:dev.paw.stub", "3", "4", "48000", "512", "-"]
            .into_iter()
            .map(String::from)
            .chain([serde_json::to_string(&source).unwrap()])
            .collect();
        let read = source_of(&args).unwrap();
        assert_eq!(read, source, "the source goes to the helper whole");
        let made = make_plugin("clap:dev.paw.stub", read, &crate::PluginDirs::default(), 48000.0, 512);
        assert!(made.is_ok(), "made with no folder and no cache: {:?}", made.err());
        let left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left, ["stub.clap"], "the helper writes no cache");
    }

    #[test]
    fn a_plugin_in_a_helper_hears_that_its_calls_come_on_the_main_thread() {
        use std::os::fd::IntoRawFd as _;
        let (_dir, library) = stub();
        let source = crate::PluginSource::Clap { library, id: "dev.paw.stub".into() };
        let shm = Shm::create(64).unwrap();
        let (mut ours, theirs) = UnixStream::pair().unwrap();
        let (sock, memory) = (theirs.into_raw_fd(), shm.fd.try_clone().unwrap().into_raw_fd());
        let args = ["clap:dev.paw.stub".into(), sock.to_string(), memory.to_string(), "48000".into(), "64".into(), "-".into(), serde_json::to_string(&source).unwrap()];
        let helper = std::thread::spawn(move || {
            // SAFETY: Both descriptors are open, this test owns them, and only the helper takes them.
            unsafe { serve(&args, &crate::PluginDirs::default()) }
        });
        receive(&mut ours).unwrap().unwrap();
        send(&mut ours, &Request::Call { method: "stub.thread".into(), data: b"" }).unwrap();
        let thread = receive(&mut ours).unwrap().unwrap();
        send(&mut ours, &Request::Quit).unwrap();
        assert_eq!(helper.join().unwrap(), 0, "the helper ends well");
        assert_eq!(String::from_utf8_lossy(&thread), "main");
    }

    #[test]
    fn a_helper_with_no_source_says_so() {
        let args: Vec<String> = ["clap:x", "3", "4", "48000", "512", "-"].into_iter().map(String::from).collect();
        let error = source_of(&args).unwrap_err().to_string();
        assert_eq!(error, "the helper of a plugin was not told where the plugin is");
    }

    /// A plugin with an editor whose one parameter has the value 9 now.
    #[derive(Default)]
    struct Fake {
        /// The changes that it did not tell yet.
        news: Vec<paw_engine::device::Change>,
        open: bool,
    }

    impl Controller for Fake {
        fn params(&self) -> Vec<ParamInfo> {
            Vec::new()
        }
        fn value(&self, _index: usize) -> Option<f64> {
            Some(9.0)
        }
        fn save_state(&mut self) -> Result<Option<Vec<u8>>> {
            Ok(None)
        }
        fn load_state(&mut self, _state: &[u8]) -> Result<()> {
            Ok(())
        }
        fn take_changes(&mut self) -> Vec<paw_engine::device::Change> {
            std::mem::take(&mut self.news)
        }
        fn editor_open(&self) -> bool {
            self.open
        }
        fn open_editor(&mut self, _title: &str) -> Result<()> {
            self.open = true;
            Ok(())
        }
        fn close_editor(&mut self) {
            self.open = false;
        }
    }

    /// The helper's end of a connection, for the thread that serves it.
    struct HelperEnd {
        shm: Arc<Shm>,
        stream: UnixStream,
    }

    impl HelperEnd {
        fn serve(self, plugin: Fake) -> Helper {
            Helper { controller: Box::new(plugin), waker: Waker::default(), shm: self.shm, stream: self.stream, count: 1 }
        }
    }

    /// The DAW's side of a [`Fake`], which knows the value 0 of its
    /// parameter, and the helper's end.
    fn joined() -> (RemoteController, HelperEnd) {
        let shm = Shm::create(64).unwrap();
        let theirs_shm = Arc::new(Shm::map(shm.fd.try_clone().unwrap(), 64).unwrap());
        let (ours, theirs) = UnixStream::pair().unwrap();
        let gone = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--list", "--exact", "no test has this name"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let link = Arc::new(Link {
            shm,
            dead: Default::default(),
            late: Default::default(),
            late_ns: Default::default(),
            answered: Default::default(),
            wake: Default::default(),
        });
        let host = RemoteController {
            name: "Fake".into(),
            kind: "clap:fake".into(),
            link,
            stream: ours,
            child: gone,
            params: Vec::new(),
            values: vec![0.0],
            has_editor: true,
            follows_state: false,
            question_holds_audio: false,
            ports: paw_engine::device::Ports::default(),
            hidden: paw_engine::device::HiddenParams::default(),
            pending: Vec::new(),
            ended: None,
            late_seen: 0,
            answered_seen: 0,
            stall: None,
            reread: None,
            engine: None,
            owed: 0,
        };
        (host, HelperEnd { shm: theirs_shm, stream: theirs })
    }

    /// Do the next request of the DAW, with no housekeeping after it.
    fn serve_one(helper: &mut Helper) {
        let mut pending = Vec::new();
        let frame = loop {
            assert!(helper.read(&mut pending).is_continue(), "the host asks before it goes");
            if let Some(frame) = take_frame(&mut pending) {
                break frame;
            }
        };
        let (&op, payload) = frame.split_first().unwrap();
        let request = Request::decode(Op::from_repr(op).unwrap(), payload).unwrap();
        assert!(helper.handle(request).unwrap().is_continue());
    }

    #[test]
    fn a_read_of_the_values_after_a_block_keeps_the_value_before_a_change_of_the_plugin() {
        use paw_engine::device::Change;
        let edit = |before| Change { index: 0, value: 9.0, edit: true, gesture: true, before };
        let rows = [
            ("the helper knew no value", vec![edit(None)]),
            ("the echo of a read holds the edit already", vec![Change::echo(0, 9.0), edit(Some(0.0))]),
        ];
        for (row, news) in rows {
            let (mut host, end) = joined();
            let helper_side = std::thread::spawn(move || {
                let mut helper = end.serve(Fake { news, ..Fake::default() });
                serve_one(&mut helper);
                assert!(helper.housekeeping().is_continue());
            });
            let _ = host.refresh_values();
            helper_side.join().unwrap();
            host.idle();
            let told: Vec<_> = host.take_changes().iter().filter(|c| c.edit).map(|c| (c.value, c.before)).collect();
            assert_eq!(told, [(9.0, Some(0.0))], "{row}");
            assert_eq!(host.value(0), Some(9.0), "{row}");
        }
    }

    #[test]
    fn an_editor_is_open_for_the_host_when_the_open_returns_and_closed_when_the_helper_closed_it() {
        let (mut host, end) = joined();
        let shm = end.shm.clone();
        let (go_on, told) = std::sync::mpsc::channel();
        let helper_side = std::thread::spawn(move || {
            let mut helper = end.serve(Fake::default());
            serve_one(&mut helper);
            told.recv().unwrap();
            serve_one(&mut helper);
        });
        host.open_editor("Fake").unwrap();
        assert!(host.editor_open(), "open before any housekeeping of the helper");

        host.close_editor();
        shm.header().editor_open.store(1, Ordering::Relaxed);
        go_on.send(()).unwrap();
        helper_side.join().unwrap();
        assert!(!host.editor_open(), "a housekeeping before the close said open: the close says closed");
    }

    #[test]
    fn the_late_answer_to_a_question_is_no_answer_to_the_next_request() {
        let (mut host, HelperEnd { stream: mut theirs, .. }) = joined();
        let asked = |host: &mut RemoteController, method, limit| host.question_within(method, b"", limit).map_err(|err| err.to_string());
        let late = asked(&mut host, "first", Duration::ZERO);
        assert_eq!(late, Err("Fake did not answer `first` in 0ns".into()));
        assert_eq!(asked(&mut host, "second", QUICK_LIMIT), Err("Fake has not answered an earlier question yet".into()));
        answer(&mut theirs, Ok(b"one")).unwrap();
        answer(&mut theirs, Ok(b"three")).unwrap();
        assert_eq!(asked(&mut host, "third", QUICK_LIMIT), Ok(b"three".to_vec()));
        let _ = asked(&mut host, "fourth", Duration::ZERO);
        answer(&mut theirs, Ok(b"four")).unwrap();
        answer(&mut theirs, Ok(b"saved")).unwrap();
        assert_eq!(host.call("save", b"").unwrap(), b"saved", "a call that is no question skips it too");
        assert!(host.ended.is_none(), "the plugin runs on");
    }

    #[test]
    fn an_answer_that_breaks_in_the_middle_ends_the_helper() {
        let (mut host, HelperEnd { stream: mut theirs, .. }) = joined();
        theirs.write_all(&[9, 0]).unwrap();
        theirs.shutdown(std::net::Shutdown::Write).unwrap();
        assert!(host.question_within("first", b"", QUICK_LIMIT).is_err());
        assert!(host.ended.is_some(), "what comes after a part of an answer cannot be read");
    }
}
