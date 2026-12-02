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
        }
    }

    /// Write what changes the screen into `frame`, and put the cursor at
    /// `cursor_at`. A frame of the old size after a resize is not written.
    /// The painter keeps a written frame as what the screen shows, and
    /// gives back in `frame` the memory of the frame shown before, for
    /// the next frame. Thus no frame is copied. When no frame was shown
    /// before (for example the first frame, or a frame after a repaint or
    /// a new size), `frame` becomes an empty grid.
    pub(crate) fn paint(&mut self, frame: &mut Grid, cursor_at: Option<(u16, u16)>) -> io::Result<()> {
        if self.behind_a_resize(frame) {
            return Ok(());
        }
        let backed = self.write(frame, cursor_at)?;
        match (backed, &mut self.shown) {
            (Some(backed), _) => self.shown = Some(backed),
            (None, Some(shown)) => std::mem::swap(shown, frame),
            (None, None) => self.shown = Some(std::mem::take(frame)),
        }
        Ok(())
    }

    /// Write `grid` as [`Painter::paint`] does. The result is the grid that
    /// was written in place of `grid`, when strips under the text paint
    /// the backgrounds of its cells.
    fn write(&mut self, grid: &Grid, cursor_at: Option<(u16, u16)>) -> io::Result<Option<Grid>> {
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
        write_cells(&mut cells, self.shown.as_ref(), grid, &mut written, write_pen);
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
        Ok(backed)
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
    /// The newest frame. After the thread takes a frame, it holds the
    /// memory of an older frame, so a copy into it allocates no new cells.
    grid: Option<Grid>,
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
                    std::mem::swap(&mut slot.grid, &mut drawing);
                    (slot.cursor, std::mem::take(&mut slot.repaint))
                };
                if repaint {
                    painter.forget();
                }
                if let Some(grid) = &mut drawing
                    && let Err(err) = painter.paint(grid, cursor)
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
        grid.copy_shown(&mut slot.grid);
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
            Some((4, 1))
        }
    }

    #[test]
    fn frames_sent_while_the_terminal_does_not_read_leave_only_the_newest() {
        let (started, starts) = channel();
        let (opener, gate) = channel();
        let (frames, written) = channel();
        let tty = Gated { pending: Vec::new(), started, gate, frames };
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
        painter.paint(&mut filled(6, 1, 'a'), None).expect("a frame");
        tty.take();

        *tty.size.lock().expect("the size") = (4, 1);
        painter.paint(&mut filled(6, 1, 'b'), None).expect("a frame");
        let old_size = tty.take();
        painter.paint(&mut filled(4, 1, 'c'), None).expect("a frame");
        let new_size = tty.take();
        painter.paint(&mut filled(6, 1, 'd'), None).expect("a frame");
        let kept_size = tty.take();

        assert_eq!(old_size, "", "the frame of the old size");
        assert!(new_size.contains("cccc"), "the frame of the new size: {new_size:?}");
        assert!(kept_size.contains("dddddd"), "a second frame of another size: {kept_size:?}");
    }

    #[test]
    fn a_frame_writes_only_the_cells_that_differ_from_the_frame_written_before() {
        let tty = Recorded { bytes: Arc::default(), size: Arc::new(Mutex::new((4, 1))) };
        let mut painter = Painter::new(tty.clone(), (4, 1), false, false, None);
        painter.paint(&mut filled(4, 1, 'a'), None).expect("a frame");
        painter.paint(&mut filled(4, 1, 'b'), None).expect("a frame");
        tty.take();

        painter.paint(&mut filled(4, 1, 'b'), None).expect("a frame");
        let same = tty.take();
        let mut one_changed = filled(4, 1, 'b');
        one_changed.cells[2].ch = 'c';
        painter.paint(&mut one_changed, None).expect("a frame");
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
}
