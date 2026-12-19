//! The thread that writes frames to the terminal. A terminal that reads
//! slowly (a `tmux` client with a full buffer, a stopped `ssh`) blocks a
//! write. The kernel thread only puts its newest grid in a slot and
//! continues: keys and the engine never wait for the terminal. When frames
//! come faster than the terminal reads, the thread writes only the newest
//! one, as the difference from the frame that it wrote last.

use std::io::{self, BufWriter, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Instant;

use crossterm::style::{Attribute, SetAttribute};
use crossterm::{cursor, event, queue, terminal};
use paw_core::KeyCount;
use paw_core::grid::Grid;

use super::waiting::{Notice, Waiting, bottom_row, noticed};
use super::{PIXEL_MOUSE, enter, signals, write_cells, write_pen};
use crate::graphics::{self, Graphics};

/// Where the frames go: the terminal, or a double in a test.
pub(crate) trait Tty: Write {
    /// The size of the terminal now, in cells, when it can say.
    fn size(&self) -> Option<(u16, u16)>;
}

/// The rows of the next frame to compare with the screen: the rows that
/// frames wrote since a frame was written, also the rows of a frame that was
/// not written (it came behind a resize, or its write failed).
#[derive(Default)]
struct Owed {
    /// Each row, when `all` is not set.
    rows: Vec<bool>,
    /// A frame of another size, or a frame that did not say its rows.
    all: bool,
}

impl Owed {
    /// Add the `rows` that a frame of `height` rows wrote. No flags for
    /// each row means that each row was written.
    fn add(&mut self, rows: &[bool], height: usize) {
        if rows.len() != height || (self.rows.len() != height && !self.rows.is_empty()) {
            self.all = true;
            return;
        }
        self.rows.resize(height, false);
        for (owed, written) in self.rows.iter_mut().zip(rows) {
            *owed |= written;
        }
    }

    /// The rows to compare, or nothing when each row is to compare.
    fn rows(&self) -> Option<&[bool]> {
        (!self.all).then_some(self.rows.as_slice())
    }

    fn clear(&mut self) {
        if self.all {
            self.rows.clear();
        }
        self.all = false;
        self.rows.fill(false);
    }
}

/// What the terminal shows, and the bytes that change it into the next
/// frame. It belongs to the writer thread.
pub(crate) struct Painter<T: Tty> {
    out: BufWriter<T>,
    /// What is on screen now, to send only the cells that changed.
    shown: Option<Grid>,
    /// Whether the terminal reports the pointer, or keeps it for its own
    /// selection (`paw.opt.mouse` off).
    mouse: bool,
    /// The terminal reports the pointer in pixels when it reports it.
    pixel_mouse: bool,
    /// The terminal shows images under the text, so no strip paints the
    /// backgrounds of the cells.
    under: bool,
    /// Images, when the terminal shows them.
    graphics: Option<Graphics>,
    /// What strips under the text had painted in, where backgrounds hide them.
    backing: graphics::Backing,
    /// The bytes of a frame's cells, kept from one frame to the next.
    cells: Vec<u8>,
    /// The size of the terminal at the last frame.
    size: Option<(u16, u16)>,
    /// The rows that the screen does not show yet.
    owed: Owed,
}

impl<T: Tty> Painter<T> {
    /// A painter for a terminal of `size` that shows no frame of paw yet.
    pub(crate) fn new(out: T, size: (u16, u16), pixel_mouse: bool, under: bool, graphics: Option<Graphics>) -> Self {
        Self {
            out: BufWriter::with_capacity(1 << 16, out),
            shown: None,
            mouse: true,
            pixel_mouse,
            under,
            graphics,
            backing: graphics::Backing::default(),
            cells: Vec::new(),
            size: Some(size),
            owed: Owed::default(),
        }
    }

    /// Write what changes the screen into `frame`, and put the cursor at
    /// `cursor_at`. `rows` has a flag for each row that a frame wrote since
    /// the frame before. The painter compares only these rows, and the rows
    /// of a frame that it did not write. Without flags for each row, it
    /// compares each row. A frame of the old size after a resize is not
    /// written. The painter keeps what it wrote as what the screen shows.
    /// After a write that fails, what the screen shows is not known, and the
    /// buffer can still hold a part of the frame: the next frame clears the
    /// screen and writes each cell. Returns how many cells it compared with
    /// the screen.
    pub(crate) fn paint(&mut self, frame: &Grid, rows: &[bool], cursor_at: Option<(u16, u16)>) -> io::Result<usize> {
        self.owed.add(rows, frame.height as usize);
        if self.behind_a_resize(frame) {
            return Ok(0);
        }
        let (backed, compared) = self.write(frame, cursor_at).inspect_err(|_| self.forget())?;
        match backed {
            Some(backed) => self.shown = Some(backed),
            None => self.keep_shown(frame),
        }
        self.owed.clear();
        Ok(compared)
    }

    /// Keep `frame` as what the screen shows: only the rows that were
    /// compared when the screen showed a frame of the same size.
    fn keep_shown(&mut self, frame: &Grid) {
        let rows = if self.graphics.is_some() { None } else { self.owed.rows() };
        match rows {
            Some(rows) => frame.copy_shown_rows(rows, &mut self.shown),
            None => {
                frame.copy_shown(&mut self.shown);
                false
            }
        };
    }

    /// Write `grid` as [`Painter::paint`] does. The result is the grid that
    /// was written in place of `grid`, when strips under the text paint
    /// the backgrounds of its cells, and how many cells were compared.
    fn write(&mut self, grid: &Grid, cursor_at: Option<(u16, u16)>) -> io::Result<(Option<Grid>, usize)> {
        if signals::take_resumed() {
            enter(&mut self.out, self.mouse, self.pixel_mouse)?;
            self.shown = None;
        }
        let backed = if self.graphics.is_some() && !self.under { self.backing.backed(grid) } else { None };
        let grid = backed.as_ref().unwrap_or(grid);
        let same_size = self
            .shown
            .as_ref()
            .is_some_and(|s| (s.width, s.height) == (grid.width, grid.height));
        let mut images = Vec::new();
        if !same_size {
            self.shown = None;
            if let Some(graphics) = &mut self.graphics {
                graphics.clear(&mut images);
                self.out.write_all(&images)?;
                images.clear();
            }
            queue!(self.out, terminal::Clear(terminal::ClearType::All))?;
        }
        if grid.mouse_off == self.mouse {
            self.mouse = !grid.mouse_off;
            if self.mouse {
                queue!(self.out, event::EnableMouseCapture)?;
                if self.pixel_mouse {
                    self.out.write_all(PIXEL_MOUSE)?;
                }
            } else {
                queue!(self.out, event::DisableMouseCapture)?;
            }
        }
        queue!(self.out, terminal::BeginSynchronizedUpdate, cursor::Hide)?;

        let width = grid.width as usize;
        let part = self.graphics.is_some();
        let mut written = vec![false; if part { grid.cells.len() } else { 0 }];
        let mut cells = std::mem::take(&mut self.cells);
        cells.clear();
        let rows = if self.shown.is_none() || self.graphics.is_some() { None } else { self.owed.rows() };
        let compared = write_cells(&mut cells, self.shown.as_ref(), grid, rows, &mut written, write_pen);
        self.out.write_all(&cells)?;
        self.cells = cells;
        queue!(self.out, SetAttribute(Attribute::Reset))?;
        if let Some(graphics) = &mut self.graphics {
            graphics.frame(&mut images, grid, |x, y| {
                matches!((usize::try_from(x), usize::try_from(y)), (Ok(x), Ok(y)) if x < width && written.get(y * width + x) == Some(&true))
            });
            self.out.write_all(&images)?;
        }
        if let Some((x, y)) = cursor_at
            && !graphics::under_pixels(grid, x, y)
        {
            queue!(self.out, cursor::MoveTo(x, y), cursor::Show)?;
        }
        queue!(self.out, terminal::EndSynchronizedUpdate)?;
        self.out.flush()?;
        Ok((backed, compared))
    }

    /// Whether the terminal took a new size since the last frame and
    /// `grid` is not of that size. Its lines would wrap on the screen. The
    /// kernel hears of the resize and sends a frame of the new size. Only
    /// one frame is not written for each new size, so a kernel that keeps
    /// another size still shows its frames. After a new size, what the
    /// screen shows is not known: the next frame that is written clears it.
    fn behind_a_resize(&mut self, grid: &Grid) -> bool {
        let now = self.out.get_ref().size();
        let behind = now.is_some_and(|now| now != (grid.width, grid.height) && Some(now) != self.size);
        if now.is_some() && now != self.size {
            self.forget();
        }
        self.size = now;
        behind
    }

    /// The next frame clears the terminal and writes each cell.
    fn forget(&mut self) {
        self.shown = None;
    }

    /// Delete the images, also the ones that the terminal never read.
    fn finish(&mut self) {
        if let Some(graphics) = &mut self.graphics {
            let mut bytes = Vec::new();
            graphics.clear(&mut bytes);
            let _ = self.out.write_all(&bytes);
            let _ = self.out.flush();
        }
    }
}

/// What the kernel thread gives the writer thread.
#[derive(Default)]
struct Slot {
    /// The newest frame.
    newest: Newest,
    /// Where the cursor of `grid` goes.
    cursor: Option<(u16, u16)>,
    /// `grid` is a frame that the thread did not take yet.
    fresh: bool,
    /// The next frame writes each cell.
    repaint: bool,
    /// The thread ends.
    closed: bool,
    /// The last write that failed, for the kernel to log.
    failed: Option<io::Error>,
}

/// The newest frame, whole, and the rows of it that the thread did not
/// take yet. The kernel copies only the rows that it wrote into it.
#[derive(Default)]
struct Newest {
    grid: Option<Grid>,
    /// One flag for each row of `grid`.
    rows: Vec<bool>,
    /// Each row of the frame is one that the thread did not take yet.
    all: bool,
    /// `grid` holds an older frame than the thread has, because the thread
    /// took the newest frame by a swap. The next frame is copied whole.
    behind: bool,
}

impl Newest {
    /// Take `grid` as the newest frame. Of the rows that `grid` wrote only
    /// these are copied, and the thread gets them with the rows of the
    /// frames that it did not take.
    fn put(&mut self, grid: &Grid) {
        let flags = grid.written_rows();
        if self.behind {
            grid.copy_shown(&mut self.grid);
            self.behind = false;
        } else {
            grid.copy_shown_rows(flags, &mut self.grid);
        }
        if flags.len() == grid.height as usize {
            self.rows.resize(flags.len(), false);
            for (owed, written) in self.rows.iter_mut().zip(flags) {
                *owed |= written;
            }
        } else {
            self.all = true;
        }
    }

    /// Give the newest frame to `into`, which holds the frame that the
    /// thread took before, and the rows that changed since then. `rows`
    /// stays empty when each row changed. When each row did, the thread
    /// takes the frame itself and this keeps the memory of the older one.
    fn take(&mut self, into: &mut Option<Grid>, rows: &mut Vec<bool>) {
        rows.clear();
        if self.all {
            std::mem::swap(&mut self.grid, into);
            self.behind = true;
        } else if let Some(newest) = &self.grid
            && newest.copy_shown_rows(&self.rows, into)
        {
            rows.extend_from_slice(&self.rows);
        }
        self.all = false;
        self.rows.fill(false);
    }
}

/// The slot, and its bell for the writer thread.
#[derive(Default)]
struct Shared {
    slot: Mutex<Slot>,
    /// Rings when a frame or the end comes into the slot, or a key was sent.
    changed: Condvar,
    /// A key was sent to the kernel since the thread last looked ([`Nudge`]).
    /// It is set before the lock of the slot is taken to ring, so the thread
    /// that checks it under the lock misses no key.
    nudged: AtomicBool,
}

impl Shared {
    fn slot(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Wait until a frame or the end comes into the slot, a key is sent
    /// ([`Nudge`]), or the time `due` comes. The last frame is written
    /// before the end.
    fn wait(&self, due: Option<Instant>) -> (MutexGuard<'_, Slot>, Woke) {
        let mut slot = self.slot();
        while !slot.fresh && !slot.closed {
            if self.nudged.swap(false, Ordering::Relaxed) {
                return (slot, Woke::Look);
            }
            let Some(due) = due else {
                slot = self.changed.wait(slot).unwrap_or_else(PoisonError::into_inner);
                continue;
            };
            let Some(left) = due.checked_duration_since(Instant::now()).filter(|left| !left.is_zero()) else {
                return (slot, Woke::Look);
            };
            slot = self.changed.wait_timeout(slot, left).unwrap_or_else(PoisonError::into_inner).0;
        }
        let woke = if slot.fresh { Woke::Frame } else { Woke::Closed };
        (slot, woke)
    }
}

/// Wakes the writer thread after a key was sent to the kernel: while the
/// key waits, the thread looks at the counts of the keys.
pub(crate) struct Nudge(Arc<Shared>);

impl Nudge {
    pub(crate) fn ring(&self) {
        self.0.nudged.store(true, Ordering::Relaxed);
        let _slot = self.0.slot();
        self.0.changed.notify_one();
    }
}

/// Why the writer thread woke.
enum Woke {
    /// A frame came into the slot.
    Frame,
    /// A key was sent, or the time to look at the keys that wait came.
    Look,
    /// The thread ends.
    Closed,
}

/// Write the change of `notice` over `frame`, the frame that the screen
/// showed last. Only the bottom row changes.
fn paint_notice<T: Tty>(painter: &mut Painter<T>, frame: &Grid, notice: Notice, cursor: Option<(u16, u16)>) -> io::Result<()> {
    let rows = bottom_row(frame.height);
    match notice {
        Notice::Show(count) => painter.paint(&noticed(frame, count), &rows, cursor).map(drop),
        Notice::Hide => painter.paint(frame, &rows, cursor).map(drop),
        Notice::Keep => Ok(()),
    }
}

/// The writer thread, and the slot of the newest frame.
pub(crate) struct Writer {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Writer {
    /// Start the thread that writes the frames with `painter`. With `keys`,
    /// it also shows that keys wait while no frame comes (`waiting.rs`).
    pub(crate) fn start<T: Tty + Send + 'static>(mut painter: Painter<T>, keys: Option<Arc<KeyCount>>) -> io::Result<Self> {
        let shared = Arc::new(Shared::default());
        let theirs = shared.clone();
        let thread = std::thread::Builder::new().name("paw-terminal".into()).spawn(move || {
            let mut drawing = None;
            let mut rows = Vec::new();
            let mut cursor = None;
            let mut waiting = Waiting::default();
            let start = Instant::now();
            loop {
                let due = waiting.due().map(|due| start + due);
                let (slot, woke) = theirs.wait(due);
                let repaint = match woke {
                    Woke::Closed => break,
                    Woke::Look => {
                        drop(slot);
                        let notice = keys.as_ref().map_or(Notice::Keep, |keys| waiting.look(keys.now(), start.elapsed()));
                        if let Some(grid) = &drawing
                            && let Err(err) = paint_notice(&mut painter, grid, notice, cursor)
                        {
                            theirs.slot().failed = Some(err);
                        }
                        continue;
                    }
                    Woke::Frame => {
                        let mut slot = slot;
                        slot.fresh = false;
                        slot.newest.take(&mut drawing, &mut rows);
                        cursor = slot.cursor;
                        std::mem::take(&mut slot.repaint)
                    }
                };
                if waiting.framed()
                    && drawing.as_ref().is_some_and(|grid| rows.len() == usize::from(grid.height))
                    && let Some(last) = rows.last_mut()
                {
                    *last = true;
                }
                if repaint {
                    painter.forget();
                }
                if let Some(grid) = &drawing
                    && let Err(err) = painter.paint(grid, &rows, cursor).map(drop)
                {
                    theirs.slot().failed = Some(err);
                }
            }
            painter.finish();
        })?;
        Ok(Self { shared, thread: Some(thread) })
    }

    /// A handle that wakes the thread after a key was sent.
    pub(crate) fn nudge(&self) -> Nudge {
        Nudge(Arc::clone(&self.shared))
    }

    /// Give the thread `grid` to write, in place of a frame that it did not
    /// take yet. It does not wait for the terminal. The error is that of
    /// the last write that failed since the call before.
    pub(crate) fn send(&self, grid: &Grid, cursor: Option<(u16, u16)>) -> io::Result<()> {
        let mut slot = self.shared.slot();
        slot.newest.put(grid);
        slot.cursor = cursor;
        slot.fresh = true;
        let failed = slot.failed.take();
        drop(slot);
        self.shared.changed.notify_one();
        failed.map_or(Ok(()), Err)
    }

    /// The next frame clears the terminal and writes each cell.
    pub(crate) fn repaint(&self) {
        self.shared.slot().repaint = true;
    }

    /// Stop the thread after it writes the frame that it writes now and
    /// the last frame sent, and wait for it.
    pub(crate) fn close(&mut self) {
        self.shared.slot().closed = true;
        self.shared.changed.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::os::unix::fs::OpenOptionsExt;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Duration;

    use paw_test_support::pty;
    use paw_test_support::terminal::{read_in_background, wait_for};

    use super::*;

    /// A grid of `width` by `height` cells, each one `letter`.
    fn filled(width: u16, height: u16, letter: char) -> Grid {
        let mut grid = Grid::new(width, height);
        for cell in &mut grid.cells {
            cell.ch = letter;
        }
        grid
    }

    /// A terminal that keeps what is written, at a size that the test sets.
    #[derive(Clone)]
    struct Recorded {
        bytes: Arc<Mutex<Vec<u8>>>,
        size: Arc<Mutex<(u16, u16)>>,
    }

    impl Write for Recorded {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.bytes.lock().expect("the bytes").extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Tty for Recorded {
        fn size(&self) -> Option<(u16, u16)> {
            Some(*self.size.lock().expect("the size"))
        }
    }

    impl Recorded {
        fn take(&self) -> String {
            String::from_utf8(std::mem::take(&mut *self.bytes.lock().expect("the bytes"))).expect("UTF-8")
        }
    }

    /// A terminal that does not read: each flush says that it started, then
    /// waits until the test opens it once, then gives the frame's bytes.
    /// With the gate gone, it waits no more.
    struct Gated {
        pending: Vec<u8>,
        started: Sender<()>,
        gate: Receiver<()>,
        frames: Sender<String>,
        size: (u16, u16),
    }

    impl Write for Gated {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.pending.extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            let _ = self.started.send(());
            let _ = self.gate.recv();
            let frame = String::from_utf8(std::mem::take(&mut self.pending)).expect("UTF-8");
            let _ = self.frames.send(frame);
            Ok(())
        }
    }

    impl Tty for Gated {
        fn size(&self) -> Option<(u16, u16)> {
            Some(self.size)
        }
    }

    #[test]
    fn frames_sent_while_the_terminal_does_not_read_leave_only_the_newest() {
        let (started, starts) = channel();
        let (opener, gate) = channel();
        let (frames, written) = channel();
        let tty = Gated { pending: Vec::new(), started, gate, frames, size: (4, 1) };
        let writer = Writer::start(Painter::new(tty, (4, 1), false, false, None), None).expect("a thread");
        let open = opener;

        writer.send(&filled(4, 1, 'a'), None).expect("no failed write");
        starts.recv().expect("the first frame is written");
        for letter in ['b', 'c', 'd'] {
            writer.send(&filled(4, 1, letter), None).expect("no failed write");
        }
        open.send(()).expect("the writer waits");
        let first = written.recv().expect("the first frame");
        starts.recv().expect("the next frame is written");
        open.send(()).expect("the writer waits");
        let next = written.recv().expect("the next frame");
        drop(open);

        assert!(first.contains("aaaa"), "the first frame: {first:?}");
        assert!(next.contains("dddd"), "the next frame is the newest: {next:?}");
        assert!(!next.contains("bbbb") && !next.contains("cccc"), "no frame between them: {next:?}");
    }

    /// A terminal that sends the bytes of each flush to the test.
    struct Told(Sender<String>);

    impl Write for Told {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let _ = self.0.send(String::from_utf8_lossy(buf).into_owned());
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Tty for Told {
        fn size(&self) -> Option<(u16, u16)> {
            Some((20, 2))
        }
    }

    /// How long a test waits for the next write before it fails: the
    /// stall guard of a thread that writes nothing more.
    const STALL: Duration = Duration::from_secs(20);

    /// Read what `told` writes until `done` holds for it.
    fn until(told: &Receiver<String>, what: &str, done: impl Fn(&str) -> bool) -> String {
        let mut text = String::new();
        while !done(&text) {
            let Ok(more) = told.recv_timeout(STALL) else { panic!("no write of {what}: {text:?}") };
            text.push_str(&more);
        }
        text
    }

    /// A writer of a terminal of 20 by 2 that counts `keys`, and that shows
    /// a frame of `a` first.
    fn counting() -> (Writer, Receiver<String>, Arc<KeyCount>) {
        let (tell, told) = channel();
        let keys = Arc::new(KeyCount::default());
        let writer = Writer::start(Painter::new(Told(tell), (20, 2), false, false, None), Some(keys.clone())).expect("a thread");
        writer.send(&filled(20, 2, 'a'), None).expect("no failed write");
        until(&told, "the frame", |text| text.contains(&"a".repeat(20)));
        (writer, told, keys)
    }

    /// Send `count` keys that the kernel does not take, and wait for the notice.
    fn keys_wait(writer: &Writer, told: &Receiver<String>, keys: &KeyCount, count: u64) {
        for _ in 0..count {
            keys.sent();
            writer.nudge().ring();
        }
        let words = if count == 1 { "1 key waiting".to_owned() } else { format!("{count} keys waiting") };
        until(told, "the notice", |text| text.contains(&words));
    }

    #[test]
    fn keys_that_wait_while_no_frame_comes_show_until_the_kernel_takes_them() {
        let (writer, told, keys) = counting();
        keys_wait(&writer, &told, &keys, 2);
        keys.taken();
        keys.taken();
        let after = until(&told, "the bottom row again", |text| text.contains("aaaa"));
        assert!(!after.contains("waiting"), "the notice goes: {after:?}");
    }

    #[test]
    fn keys_typed_faster_than_a_look_still_show_the_notice() {
        let (writer, told, keys) = counting();
        let mut text = String::new();
        for _ in 0..400 {
            keys.sent();
            writer.nudge().ring();
            if let Ok(more) = told.recv_timeout(Duration::from_millis(10)) {
                text.push_str(&more);
            }
            if text.contains("keys waiting") {
                return;
            }
        }
        panic!("a key every 10 ms for 4 s, and no notice: {text:?}");
    }

    #[test]
    fn a_frame_with_the_same_bottom_row_writes_over_the_notice() {
        let (writer, told, keys) = counting();
        keys_wait(&writer, &told, &keys, 1);
        writer.send(&filled(20, 2, 'a'), None).expect("no failed write");
        let after = until(&told, "the bottom row of the frame", |text| text.contains("aaaa"));
        assert!(!after.contains("waiting"), "the frame writes over the notice: {after:?}");
    }

    /// The side of a pseudo-terminal that paw writes to, at the size that
    /// the grids of the test have.
    struct Slave(File);

    impl Write for Slave {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.0.flush()
        }
    }

    impl Tty for Slave {
        fn size(&self) -> Option<(u16, u16)> {
            Some((200, 100))
        }
    }

    #[test]
    fn a_pseudo_terminal_that_is_not_read_does_not_stop_the_frames_that_come() {
        let (master, path) = pty::pty();
        let slave = std::fs::OpenOptions::new().write(true).custom_flags(libc::O_NOCTTY).open(path).expect("the slave side");
        let writer = Writer::start(Painter::new(Slave(slave), (200, 100), false, false, None), None).expect("a thread");

        for letter in 'a'..='t' {
            writer.send(&filled(200, 100, letter), None).expect("no failed write");
        }
        let written = read_in_background(master);
        let mut text = String::new();
        wait_for(&written, &mut text, "the last frame", |text| text.contains(&"t".repeat(200)));
        drop(writer);
    }

    #[test]
    fn the_last_frame_sent_before_the_end_is_written() {
        let tty = Recorded { bytes: Arc::default(), size: Arc::new(Mutex::new((4, 1))) };
        let mut writer = Writer::start(Painter::new(tty.clone(), (4, 1), false, false, None), None).expect("a thread");

        writer.send(&filled(4, 1, 'a'), None).expect("no failed write");
        writer.close();

        let written = tty.take();
        assert!(written.contains("aaaa"), "the last frame: {written:?}");
    }

    /// `grid` after a frame that wrote only the row `y`, as the kernel
    /// hands it over: the other rows keep the marks of the frame before.
    fn wrote_row(grid: &Grid, y: u16, letter: char) -> Grid {
        let mut next = grid.clone();
        next.clear_written();
        let clip = next.rect();
        next.text(clip, 0, i32::from(y), &letter.to_string().repeat(usize::from(next.width)), paw_core::grid::Style::default());
        next
    }

    #[test]
    fn a_row_that_a_frame_wrote_compares_one_row_of_cells() {
        let tty = Recorded { bytes: Arc::default(), size: Arc::new(Mutex::new((8, 5))) };
        let mut painter = Painter::new(tty.clone(), (8, 5), false, false, None);
        let first = filled(8, 5, 'a');
        let compared = painter.paint(&first, &[], None).expect("a frame");
        assert_eq!(compared, 40, "the first frame compares each cell");
        tty.take();

        let next = wrote_row(&first, 3, 'b');
        let compared = painter.paint(&next, next.written_rows(), None).expect("a frame");

        assert_eq!(compared, 8, "one row of 8 cells");
        let written = tty.take();
        assert!(written.contains("bbbbbbbb") && !written.contains('a'), "only the row that changed: {written:?}");
    }

    #[test]
    fn text_on_its_own_color_is_written_in_the_twin_of_that_color() {
        let tty = Recorded { bytes: Arc::default(), size: Arc::new(Mutex::new((2, 1))) };
        let mut painter = Painter::new(tty.clone(), (2, 1), false, false, None);
        let mut grid = filled(2, 1, 'a');
        let hidden = paw_core::grid::Color::Indexed(100);
        grid.cells[0].fg = hidden;
        grid.cells[0].bg = hidden;
        let mut table = [None; 256];
        table[100] = Some(101);
        grid.twins = paw_core::grid::Twins::new(table);
        painter.paint(&grid, &[], None).expect("a frame");
        let written = tty.take();
        assert!(written.contains("38;5;101;48;5;100m"), "the text in 101 on its background of 100: {written:?}");
    }

    #[test]
    fn rows_written_in_frames_that_were_skipped_are_still_written() {
        let (started, starts) = channel();
        let (opener, gate) = channel();
        let (frames, written) = channel();
        let tty = Gated { pending: Vec::new(), started, gate, frames, size: (4, 3) };
        let writer = Writer::start(Painter::new(tty, (4, 3), false, false, None), None).expect("a thread");
        let open = opener;
        let mut first = filled(4, 3, 'a');
        first.clear_written();

        writer.send(&first, None).expect("no failed write");
        starts.recv().expect("the first frame is written");
        let second = wrote_row(&first, 0, 'b');
        let third = wrote_row(&second, 2, 'c');
        writer.send(&second, None).expect("no failed write");
        writer.send(&third, None).expect("no failed write");
        open.send(()).expect("the writer waits");
        written.recv().expect("the first frame");
        starts.recv().expect("the next frame is written");
        open.send(()).expect("the writer waits");
        let next = written.recv().expect("the next frame");
        drop(open);

        assert!(next.contains("bbbb") && next.contains("cccc"), "both rows are written: {next:?}");
        assert!(!next.contains("aaaa"), "the row that no frame wrote is not: {next:?}");
    }
}

#[cfg(test)]
mod props {
    use std::io::{self, Write};
    use std::sync::{Arc, Mutex};

    use paw_core::grid::{Color, Grid, Style};
    use proptest::prelude::*;

    use super::{Newest, Painter, Tty};
    use crate::terminal::emulator::Screen;

    /// What the test does to the kernel, the terminal and the writer.
    #[derive(Clone, Debug)]
    enum Op {
        /// The kernel writes text on a row, in a style, and puts the frame in
        /// the slot of the writer.
        Write { row: u16, text: String, style: Style },
        /// The writer takes the newest frame and paints it.
        Paint,
        /// The terminal takes a new size; the writer paints the frame of the
        /// old size, then the kernel makes a frame of the new size.
        Resize(u16, u16),
        /// The terminal refuses the next write.
        FailNext,
    }

    fn colour() -> impl Strategy<Value = Color> {
        prop_oneof![Just(Color::Default), (0u8..16).prop_map(Color::Indexed), any::<(u8, u8, u8)>().prop_map(|(r, g, b)| Color::Rgb(r, g, b))]
    }

    /// Text with what a terminal and paw can count in another way: wide
    /// characters, marks of no width, stacked marks, a mark over a wide
    /// character, control characters.
    fn text() -> impl Strategy<Value = String> {
        let pieces = prop_oneof![
            4 => "[a-z ]{1,6}",
            1 => Just("漢".to_string()),
            1 => Just("─▆".to_string()),
            1 => Just("\u{2764}\u{fe0f}".to_string()),
            1 => Just("e\u{301}".to_string()),
            1 => Just("ที่".to_string()),
            1 => Just("漢\u{301}".to_string()),
            1 => Just("\t\x1b[2J\x7f\u{85}".to_string()),
        ];
        prop::collection::vec(pieces, 1..4).prop_map(|parts| parts.concat())
    }

    fn op() -> impl Strategy<Value = Op> {
        let style = (prop::option::of(colour()), prop::option::of(colour()), 0u8..64, 0u8..64).prop_map(|(fg, bg, on, off)| Style { fg, bg, on, off });
        prop_oneof![
            6 => (0u16..6, text(), style).prop_map(|(row, text, style)| Op::Write { row, text, style }),
            4 => Just(Op::Paint),
            1 => (3u16..9, 2u16..6).prop_map(|(w, h)| Op::Resize(w, h)),
            1 => Just(Op::FailNext),
        ]
    }

    /// A terminal that keeps what is written, at a size that the test
    /// sets, and that can refuse the next write.
    #[derive(Clone, Default)]
    struct Terminal {
        bytes: Arc<Mutex<Vec<u8>>>,
        size: Arc<Mutex<(u16, u16)>>,
        refuse: Arc<Mutex<bool>>,
    }

    impl Write for Terminal {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if std::mem::take(&mut *self.refuse.lock().expect("the switch")) {
                return Err(io::Error::other("the terminal is gone"));
            }
            self.bytes.lock().expect("the bytes").extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Tty for Terminal {
        fn size(&self) -> Option<(u16, u16)> {
            Some(*self.size.lock().expect("the size"))
        }
    }

    impl Terminal {
        fn take(&self) -> Vec<u8> {
            std::mem::take(&mut *self.bytes.lock().expect("the bytes"))
        }
    }

    /// The writer of the test: the slot, the painter, and the screen that
    /// replays what the painter wrote.
    struct Rig {
        terminal: Terminal,
        newest: Newest,
        painter: Painter<Terminal>,
        screen: Screen,
        kernel: Grid,
        /// The kernel put a frame in the slot since the writer took one.
        fresh: bool,
    }

    impl Rig {
        fn new() -> Self {
            let terminal = Terminal::default();
            *terminal.size.lock().expect("the size") = (6, 4);
            let painter = Painter::new(terminal.clone(), (6, 4), false, false, None);
            Rig { terminal, newest: Newest::default(), painter, screen: Screen::new(6, 4), kernel: Grid::new(6, 4), fresh: false }
        }

        fn put(&mut self) {
            self.newest.put(&self.kernel);
            self.kernel.clear_written();
            self.fresh = true;
        }

        /// Paint the newest frame. The screen must show it when the write
        /// goes through at the size of the terminal.
        fn paint(&mut self) -> Result<(), TestCaseError> {
            if !std::mem::take(&mut self.fresh) {
                return Ok(());
            }
            let (mut taken, mut rows) = (None, Vec::new());
            self.newest.take(&mut taken, &mut rows);
            let frame = taken.expect("a frame in the slot");
            let painted = self.painter.paint(&frame, &rows, None);
            self.screen.feed(&self.terminal.take());
            let size = *self.terminal.size.lock().expect("the size");
            if painted.is_ok() && (frame.width, frame.height) == size {
                self.screen.shows(&frame).map_err(TestCaseError::fail)?;
            }
            Ok(())
        }
    }

    impl Rig {
        fn apply(&mut self, op: Op) -> Result<(), TestCaseError> {
            match op {
                Op::Write { row, text, style } => {
                    let clip = self.kernel.rect();
                    self.kernel.text(clip, 0, i32::from(row % self.kernel.height), &text, style);
                    self.put();
                }
                Op::Paint => self.paint()?,
                Op::Resize(width, height) => {
                    let old = (self.kernel.width, self.kernel.height);
                    *self.terminal.size.lock().expect("the size") = (width, height);
                    self.put();
                    self.paint()?;
                    if old != (width, height) {
                        prop_assert!(self.terminal.take().is_empty(), "a frame of the old size is not written");
                        self.screen = Screen::left_over(usize::from(width), usize::from(height));
                    }
                    let mut grid = Grid::new(width, height);
                    let clip = grid.rect();
                    grid.text(clip, 0, 0, "new", Style::default());
                    self.kernel = grid;
                    self.put();
                }
                Op::FailNext => *self.terminal.refuse.lock().expect("the switch") = true,
            }
            Ok(())
        }

        /// Run `ops` from the first frame, then paint the last frame.
        fn run(ops: Vec<Op>) -> Result<(), TestCaseError> {
            let mut rig = Rig::new();
            rig.put();
            rig.paint()?;
            for op in ops {
                rig.apply(op)?;
            }
            *rig.terminal.refuse.lock().expect("the switch") = false;
            rig.put();
            rig.paint()
        }
    }

    #[test]
    fn a_terminal_made_smaller_and_then_its_old_size_again_shows_each_cell_of_the_next_frame() {
        Rig::run(vec![Op::Resize(3, 2), Op::Resize(6, 4)]).unwrap();
    }

    proptest! {
        #![proptest_config(paw_test_support::proptest_config())]

        /// Whatever frames come, skipped, behind a resize or after a write
        /// that failed, the screen shows the last frame that the writer
        /// painted at the size of the terminal.
        #[test]
        fn the_screen_shows_the_last_frame_of_its_size(ops in prop::collection::vec(op(), 1..40)) {
            Rig::run(ops)?;
        }
    }
}
