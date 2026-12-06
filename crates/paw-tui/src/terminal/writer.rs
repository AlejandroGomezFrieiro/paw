//! The thread that writes frames to the terminal. A terminal that reads
//! slowly (a `tmux` client with a full buffer, a stopped `ssh`) blocks a
//! write. The kernel thread only puts its newest grid in a slot and
//! continues: keys and the engine never wait for the terminal. When frames
//! come faster than the terminal reads, the thread writes only the newest
//! one, as the difference from the frame that it wrote last.

use std::io::{self, BufWriter, Write};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use crossterm::style::{Attribute, SetAttribute};
use crossterm::{cursor, event, queue, terminal};
use paw_core::grid::Grid;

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
    /// Returns how many cells it compared with the screen.
    pub(crate) fn paint(&mut self, frame: &Grid, rows: &[bool], cursor_at: Option<(u16, u16)>) -> io::Result<usize> {
        self.owed.add(rows, frame.height as usize);
        if self.behind_a_resize(frame) {
            return Ok(0);
        }
        let (backed, compared) = self.write(frame, cursor_at)?;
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
                x >= 0 && y >= 0 && (x as usize) < width && written.get(y as usize * width + x as usize) == Some(&true)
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
    /// another size still shows its frames.
    fn behind_a_resize(&mut self, grid: &Grid) -> bool {
        let now = self.out.get_ref().size();
        let behind = now.is_some_and(|now| now != (grid.width, grid.height) && Some(now) != self.size);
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
    /// Rings when a frame or the end comes into the slot.
    changed: Condvar,
}

impl Shared {
    fn slot(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The writer thread, and the slot of the newest frame.
pub(crate) struct Writer {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Writer {
    /// Start the thread that writes the frames with `painter`.
    pub(crate) fn start<T: Tty + Send + 'static>(mut painter: Painter<T>) -> io::Result<Self> {
        let shared = Arc::new(Shared::default());
        let theirs = shared.clone();
        let thread = std::thread::Builder::new().name("paw-terminal".into()).spawn(move || {
            let mut drawing = None;
            let mut rows = Vec::new();
            loop {
                let (cursor, repaint) = {
                    let mut slot = theirs.slot();
                    while !slot.fresh && !slot.closed {
                        slot = theirs.changed.wait(slot).unwrap_or_else(PoisonError::into_inner);
                    }
                    if !slot.fresh {
                        break;
                    }
                    slot.fresh = false;
                    slot.newest.take(&mut drawing, &mut rows);
                    (slot.cursor, std::mem::take(&mut slot.repaint))
                };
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
        let writer = Writer::start(Painter::new(tty, (4, 1), false, false, None)).expect("a thread");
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
        let writer = Writer::start(Painter::new(Slave(slave), (200, 100), false, false, None)).expect("a thread");

        for letter in 'a'..='t' {
            writer.send(&filled(200, 100, letter), None).expect("no failed write");
        }
        let written = read_in_background(master);
        let mut text = String::new();
        wait_for(&written, &mut text, "the last frame", |text| text.contains(&"t".repeat(200)));
        drop(writer);
    }

    #[test]
    fn a_frame_of_the_old_size_after_a_resize_is_not_written() {
        let tty = Recorded { bytes: Arc::default(), size: Arc::new(Mutex::new((6, 1))) };
        let mut painter = Painter::new(tty.clone(), (6, 1), false, false, None);
        painter.paint(&filled(6, 1, 'a'), &[], None).expect("a frame");
        tty.take();

        *tty.size.lock().expect("the size") = (4, 1);
        painter.paint(&filled(6, 1, 'b'), &[], None).expect("a frame");
        let old_size = tty.take();
        painter.paint(&filled(4, 1, 'c'), &[], None).expect("a frame");
        let new_size = tty.take();
        painter.paint(&filled(6, 1, 'd'), &[], None).expect("a frame");
        let kept_size = tty.take();

        assert_eq!(old_size, "", "the frame of the old size");
        assert!(new_size.contains("cccc"), "the frame of the new size: {new_size:?}");
        assert!(kept_size.contains("dddddd"), "a second frame of another size: {kept_size:?}");
    }

    #[test]
    fn a_frame_writes_only_the_cells_that_differ_from_the_frame_written_before() {
        let tty = Recorded { bytes: Arc::default(), size: Arc::new(Mutex::new((4, 1))) };
        let mut painter = Painter::new(tty.clone(), (4, 1), false, false, None);
        painter.paint(&filled(4, 1, 'a'), &[], None).expect("a frame");
        painter.paint(&filled(4, 1, 'b'), &[], None).expect("a frame");
        tty.take();

        painter.paint(&filled(4, 1, 'b'), &[], None).expect("a frame");
        let same = tty.take();
        let mut one_changed = filled(4, 1, 'b');
        one_changed.cells[2].ch = 'c';
        painter.paint(&one_changed, &[], None).expect("a frame");
        let changed = tty.take();

        assert!(!same.contains('b'), "no cell of the same frame: {same:?}");
        assert!(changed.contains('c') && !changed.contains('b'), "only the changed cell: {changed:?}");
    }

    #[test]
    fn the_last_frame_sent_before_the_end_is_written() {
        let tty = Recorded { bytes: Arc::default(), size: Arc::new(Mutex::new((4, 1))) };
        let mut writer = Writer::start(Painter::new(tty.clone(), (4, 1), false, false, None)).expect("a thread");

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
    fn a_frame_that_wrote_no_row_compares_no_cell() {
        let tty = Recorded { bytes: Arc::default(), size: Arc::new(Mutex::new((8, 5))) };
        let mut painter = Painter::new(tty, (8, 5), false, false, None);
        let mut frame = filled(8, 5, 'a');
        painter.paint(&frame, &[], None).expect("a frame");
        frame.clear_written();

        let compared = painter.paint(&frame, frame.written_rows(), None).expect("a frame");

        assert_eq!(compared, 0);
    }

    #[test]
    fn rows_of_a_frame_behind_a_resize_are_compared_with_the_next_frame_of_that_size() {
        let tty = Recorded { bytes: Arc::default(), size: Arc::new(Mutex::new((4, 3))) };
        let mut painter = Painter::new(tty.clone(), (4, 3), false, false, None);
        let first = filled(4, 3, 'a');
        painter.paint(&first, &[], None).expect("a frame");
        tty.take();

        *tty.size.lock().expect("the size") = (6, 3);
        let skipped = wrote_row(&first, 0, 'b');
        assert_eq!(painter.paint(&skipped, skipped.written_rows(), None).expect("a frame"), 0, "not written");
        let next = wrote_row(&skipped, 2, 'c');
        let compared = painter.paint(&next, next.written_rows(), None).expect("a frame");

        assert_eq!(compared, 8, "the row of the skipped frame and the row of this one");
        let written = tty.take();
        assert!(written.contains("bbbb") && written.contains("cccc"), "both rows: {written:?}");
    }

    /// A terminal that refuses the next write, once.
    struct Flaky {
        inner: Recorded,
        refuse: Arc<Mutex<bool>>,
    }

    impl Write for Flaky {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if std::mem::take(&mut *self.refuse.lock().expect("the switch")) {
                return Err(io::Error::other("the terminal is gone"));
            }
            self.inner.write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.inner.flush()
        }
    }

    impl Tty for Flaky {
        fn size(&self) -> Option<(u16, u16)> {
            self.inner.size()
        }
    }

    #[test]
    fn rows_of_a_frame_that_failed_to_write_are_compared_with_the_next_frame() {
        let refuse = Arc::new(Mutex::new(false));
        let inner = Recorded { bytes: Arc::default(), size: Arc::new(Mutex::new((4, 3))) };
        let mut painter = Painter::new(Flaky { inner, refuse: refuse.clone() }, (4, 3), false, false, None);
        let first = filled(4, 3, 'a');
        painter.paint(&first, &[], None).expect("a frame");

        *refuse.lock().expect("the switch") = true;
        let failed = wrote_row(&first, 0, 'b');
        assert!(painter.paint(&failed, failed.written_rows(), None).is_err(), "the write fails");
        let next = wrote_row(&failed, 2, 'c');
        let compared = painter.paint(&next, next.written_rows(), None).expect("a frame");

        assert_eq!(compared, 8, "the row of the frame that failed and the row of this one");
    }

    #[test]
    fn the_frame_after_a_whole_one_sends_only_its_rows_and_the_frame_is_whole() {
        let mut newest = Newest::default();
        let (mut taken, mut rows) = (None, Vec::new());
        let mut whole = filled(4, 3, 'a');
        newest.put(&whole);
        newest.take(&mut taken, &mut rows);
        assert!(rows.is_empty(), "the first frame: each row");
        whole.clear_written();

        let one = wrote_row(&whole, 1, 'b');
        newest.put(&one);
        let two = wrote_row(&one, 2, 'c');
        newest.put(&two);
        newest.take(&mut taken, &mut rows);

        assert_eq!(rows, [false, true, true]);
        assert_eq!(taken.expect("a frame").cells, two.cells);
    }

    #[test]
    fn rows_written_in_frames_that_were_skipped_are_still_written() {
        let (started, starts) = channel();
        let (opener, gate) = channel();
        let (frames, written) = channel();
        let tty = Gated { pending: Vec::new(), started, gate, frames, size: (4, 3) };
        let writer = Writer::start(Painter::new(tty, (4, 3), false, false, None)).expect("a thread");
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
