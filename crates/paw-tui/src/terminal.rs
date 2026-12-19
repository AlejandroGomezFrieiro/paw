//! The terminal frontend: shows the kernel's grid and turns terminal events
//! into kernel input.

use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use anyhow::Result;
use crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent,
    MouseEventKind,
};
use crossterm::{cursor, execute, queue, terminal};
use paw_core::grid::{self, Caps, Color, Grid};
use paw_core::{Frontend, InputEvent, KeyCount, MouseKind};
use paw_raster::kitty;
use paw_raster::probe::{self, Probe};
use rustix::event::{PollFd, PollFlags, Timespec, poll};

use crate::graphics::Graphics;
use crate::keys;
use crate::stdio::{self, Screen};

#[cfg(test)]
mod emulator;
mod signals;
mod waiting;
mod writer;

use signals::IMAGES;
use writer::{Painter, Tty, Writer};

pub(crate) struct Terminal {
    /// The thread that writes the frames.
    writer: Writer,
    /// What the terminal said about itself at startup.
    probe: Probe,
    /// Whether the overlay of images is a sprite, when the terminal shows
    /// images.
    layered: Option<bool>,
    /// A cell's size in pixels, as width << 16 | height, for the thread
    /// that reads the pointer in pixels.
    cell: Arc<AtomicU32>,
}

impl Terminal {
    /// Take over the terminal and start handing its events to `send`, which
    /// says whether anyone is still listening: the kernel in this program,
    /// or a connection to one somewhere else. Call [`crate::stdio::capture`]
    /// first, so that other output does not cover the frame. With `keys`,
    /// the counts of the kernel in this program, the terminal shows that
    /// keys wait while the kernel draws no frame.
    pub(crate) fn start(send: impl Fn(InputEvent) -> bool + Send + Sync + 'static, keys: Option<Arc<KeyCount>>) -> Result<(Self, u16, u16)> {
        signals::guard();
        terminal::enable_raw_mode()?;
        // Asked before anything else reads what the terminal sends.
        let mut probe = ask();
        if let Some(cell) = cell_size() {
            probe.cell = Some(cell);
        }
        let graphics = probe.transfer.filter(|_| probe.cell.is_some()).map(|transfer| {
            IMAGES.store(true, Ordering::Relaxed);
            Graphics::new(transfer, probe.layered())
        });
        // The pointer in pixels, where views show pixels and it is known
        // how big a cell is.
        probe.pixel_mouse &= graphics.is_some();
        // The pointer, pasting and focus are asked for; no keyboard
        // protocol is (neither kitty's flags nor xterm's modifyOtherKeys):
        // keys come as a terminal sends them by default. So Ctrl with = and
        // 0 comes as the bare character and Ctrl with - as Ctrl-_, or not
        // at all, and the vertical zoom has `z+` `z-` `z=` too
        // (runtime/lua/paw/vzoom.tl). A terminal set to send them anyway
        // as CSI u gets `<C-=>`, `<C-->` and `<C-0>`.
        enter(&mut Screen, true, probe.pixel_mouse)?;
        Screen.flush()?;
        let (width, height) = terminal::size()?;
        let (cw, ch) = probe.cell.unwrap_or((0, 0));
        let cell = Arc::new(AtomicU32::new(pack_cell(cw, ch)));
        let pixels = probe.pixel_mouse;
        let seen = cell.clone();
        let send = Arc::new(send);
        let wake = send.clone();
        signals::watch_stops(move || terminal::size().is_ok_and(|(width, height)| wake(InputEvent::Resize(width, height))));
        let layered = graphics.as_ref().map(|graphics| graphics.layered);
        let painter = Painter::new(Screen, (width, height), probe.pixel_mouse, probe.under(), graphics);
        let writer = Writer::start(painter, keys)?;
        let nudge = writer.nudge();
        std::thread::spawn(move || {
            let mut keys = keys::Joiner::new(keys::Terminal, keys::ttimeout());
            while let Some(event) = keys.next_event() {
                let input = match event {
                    Event::Key(key) if key.kind != KeyEventKind::Release => {
                        key_notation(key).map(InputEvent::Key)
                    }
                    Event::Mouse(mouse) => {
                        let packed = seen.load(Ordering::Relaxed);
                        let cell = (pixels && packed != 0).then_some(unpack_cell(packed));
                        Some(mouse_event(mouse, cell))
                    }
                    Event::Resize(width, height) => {
                        // A font zoom or another monitor: cells of another size.
                        if let Some((w, h)) = cell_size() {
                            let packed = pack_cell(w, h);
                            if seen.swap(packed, Ordering::Relaxed) != packed && !send(InputEvent::CellSize(w, h)) {
                                break;
                            }
                        }
                        Some(InputEvent::Resize(width, height))
                    }
                    Event::Paste(text) => Some(InputEvent::Paste(text)),
                    Event::FocusGained => Some(InputEvent::Focus(true)),
                    Event::FocusLost => Some(InputEvent::Focus(false)),
                    _ => None,
                };
                let Some(input) = input else { continue };
                let key = matches!(input, InputEvent::Key(_));
                if !send(input) {
                    break;
                }
                if key {
                    nudge.ring();
                }
            }
        });
        Ok((Self { writer, probe, layered, cell }, width, height))
    }

    /// What this terminal can show besides cells, for the kernel to know.
    pub(crate) fn caps(&self) -> Caps {
        let packed = self.cell.load(Ordering::Relaxed);
        Caps {
            graphics: self.layered.is_some(),
            cell: unpack_cell(packed),
            pixel_mouse: self.probe.pixel_mouse,
            fg: self.probe.fg,
            bg: self.probe.bg,
            palette: self.probe.sixteen(),
            under: self.layered.is_some(),
        }
    }

    /// What the terminal said about itself, in a line, for the log.
    pub(crate) fn describe(&self) -> String {
        let p = &self.probe;
        let packed = self.cell.load(Ordering::Relaxed);
        format!(
            "terminal: {}; images {}; cell {}x{} px; pointer in pixels {}",
            p.version.as_deref().unwrap_or("unnamed"),
            match (self.layered, p.transfer) {
                (Some(layered), Some(t)) => format!("by {t:?}, overlay {}", if layered { "as a sprite" } else { "baked" }),
                _ => "no".into(),
            },
            packed >> 16,
            packed & 0xffff,
            if p.pixel_mouse { "yes" } else { "no" },
        )
    }
}

/// Mode 1016: the pointer reported in pixels, in the form of 1006.
const PIXEL_MOUSE: &[u8] = b"\x1b[?1016h";

/// Take the terminal: the alternate screen, the pointer reported when
/// `mouse` (in pixels when `pixel_mouse`), pasting and focus reported, the
/// cursor hidden.
fn enter(out: &mut impl Write, mouse: bool, pixel_mouse: bool) -> std::io::Result<()> {
    queue!(out, terminal::EnterAlternateScreen)?;
    if mouse {
        queue!(out, event::EnableMouseCapture)?;
        if pixel_mouse {
            out.write_all(PIXEL_MOUSE)?;
        }
    }
    queue!(
        out,
        event::EnableBracketedPaste,
        // Coming back to the terminal is known (mode 1004): changes to
        // the project's files made meanwhile are acted on then.
        event::EnableFocusChange,
        cursor::Hide
    )
}

/// The size of a cell in pixels from the terminal's size, when it says.
/// The size of a cell in pixels, width and height, in one `u32`.
fn pack_cell(w: u16, h: u16) -> u32 {
    u32::from(w) << 16 | u32::from(h)
}

/// The size of a cell that [`pack_cell`] packed.
fn unpack_cell(packed: u32) -> (u16, u16) {
    let [low, high] = [packed & 0xffff, packed >> 16].map(|half| u16::try_from(half).unwrap_or(u16::MAX));
    (high, low)
}

fn cell_size() -> Option<(u16, u16)> {
    let size = terminal::window_size().ok()?;
    (size.columns > 0 && size.rows > 0 && size.width > 0 && size.height > 0)
        .then(|| (size.width / size.columns, size.height / size.rows))
}

/// Ask the terminal what it is and can do, and read the answers until the
/// one to DA1, which comes last, or a second and a half has gone by.
fn ask() -> Probe {
    let mut found = Probe::default();
    let Ok(mut tty) = std::fs::OpenOptions::new().read(true).open("/dev/tty") else {
        return found;
    };
    let mut queries = Vec::new();
    probe::queries(&mut queries);
    if Screen.write_all(&queries).is_err() {
        kitty::probe_done();
        return found;
    }
    let (mut buf, mut graphics) = (Vec::new(), Vec::new());
    let deadline = Instant::now() + Duration::from_millis(1500);
    while !found.done && Instant::now() < deadline {
        let left = deadline.saturating_duration_since(Instant::now());
        let timeout = Timespec::try_from(left).unwrap_or_default();
        if !matches!(poll(&mut [PollFd::new(&tty, PollFlags::IN)], Some(&timeout)), Ok(n) if n > 0) {
            continue;
        }
        let mut chunk = [0u8; 4096];
        match tty.read(&mut chunk) {
            Ok(n) if n > 0 => buf.extend_from_slice(&chunk[..n]),
            _ => break,
        }
        found.hear(probe::parse(&mut buf), &mut graphics);
    }
    kitty::probe_done();
    found
}

/// Give the terminal back. Safe to call more than once.
pub(crate) fn restore() {
    signals::let_go();
    if IMAGES.swap(false, Ordering::Relaxed) {
        let _ = Screen.write_all(kitty::DELETE_ALL);
        let _ = Screen.write_all(b"\x1b[?1016l");
    }
    let _ = execute!(
        Screen,
        event::DisableBracketedPaste,
        event::DisableFocusChange,
        event::DisableMouseCapture,
        terminal::LeaveAlternateScreen,
        cursor::Show
    );
    let _ = terminal::disable_raw_mode();
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.writer.close();
        restore();
    }
}

impl Tty for Screen {
    fn size(&self) -> Option<(u16, u16)> {
        stdio::size()
    }
}

impl Frontend for Terminal {
    /// Give the frame to the writer thread. A slow terminal does not stop
    /// the kernel.
    fn present(&mut self, grid: &Grid, cursor_at: Option<(u16, u16)>) -> Result<()> {
        Ok(self.writer.send(grid, cursor_at)?)
    }

    /// The next frame clears the terminal and writes each cell, as after a
    /// change of size.
    fn repaint(&mut self) {
        self.writer.repaint();
    }
}

/// The style the terminal writes in: foreground, background, attributes.
type Pen = (Color, Color, u8);

/// Write the cells of `grid` that differ from `shown` (all of them without
/// it): the cursor moved only to a cell that does not follow the last one
/// written, and after each cell that is not ASCII, because a terminal can
/// advance by another width than paw counts, the style changed by `pen` from the last one. `written` marks
/// each cell written, when it is not empty. `rows` gives the rows to
/// compare, one flag for each row: a cell of another row is as `shown` has
/// it. Without `rows`, each row is compared. Each cell is written in the
/// form that `grid.twins` gives it. Returns how many cells were compared.
fn write_cells(
    out: &mut Vec<u8>,
    shown: Option<&Grid>,
    grid: &Grid,
    rows: Option<&[bool]>,
    written: &mut [bool],
    pen: impl Fn(&mut Vec<u8>, Option<Pen>, Pen),
) -> usize {
    // The style and position the terminal is in: not known at first.
    let mut style: Option<Pen> = None;
    let mut at: Option<(u16, u16)> = None;
    let width = grid.width as usize;
    let mut compared = 0;
    for (y, row) in grid.cells.chunks(width.max(1)).enumerate() {
        if rows.is_some_and(|rows| !rows.get(y).copied().unwrap_or(true)) {
            continue;
        }
        compared += row.len();
        for (x, cell) in row.iter().enumerate() {
            let index = y * width + x;
            let unchanged = shown.is_some_and(|s| s.cells[index] == *cell);
            if unchanged || cell.ch == '\0' {
                continue;
            }
            if let Some(mark) = written.get_mut(index) {
                *mark = true;
            }
            let (x, y) = (u16::try_from(x).unwrap_or(u16::MAX), u16::try_from(y).unwrap_or(u16::MAX));
            if at != Some((x, y)) {
                queue!(out, cursor::MoveTo(x, y)).expect("writing to memory");
            }
            let cell = grid.twins.shown(*cell);
            let now = (cell.fg, cell.bg, cell.attrs);
            if style != Some(now) {
                pen(out, style, now);
                style = Some(now);
            }
            let shown = grid::visible(cell.ch);
            let mut utf8 = [0; 4];
            out.extend_from_slice(shown.encode_utf8(&mut utf8).as_bytes());
            if !cell.combining.is_none() {
                let mut marks = String::new();
                cell.combining.push_to(&mut marks);
                out.extend_from_slice(marks.as_bytes());
            }
            let wide = grid.cells.get(index + 1).is_some_and(|next| next.ch == '\0');
            at = if shown.is_ascii() { Some((x + if wide { 2 } else { 1 }, y)) } else { None };
        }
    }
    compared
}

/// The attributes, each with the SGR parameter that sets it and the one
/// that ends it (bold and dim end together, with 22).
const ATTRIBUTES: [(u8, &str, &str); 6] = [
    (grid::BOLD, "1", "22"),
    (grid::DIM, "2", "22"),
    (grid::ITALIC, "3", "23"),
    (grid::UNDERLINE, "4", "24"),
    (grid::REVERSE, "7", "27"),
    (grid::STRIKE, "9", "29"),
];

/// A colour as SGR parameters: `base` is 30 for the foreground, 40 for the
/// background. One of the 16 colours has the parameter of the 16 (30 to 37,
/// 90 to 97), which a terminal of 16 colours knows too.
fn colour_params(out: &mut Vec<u8>, colour: Color, base: u8) {
    match colour {
        Color::Default => write!(out, "{}", base + 9),
        Color::Indexed(index @ 0..8) => write!(out, "{}", base + index),
        Color::Indexed(index @ 8..16) => write!(out, "{}", base + 60 + index - 8),
        Color::Indexed(index) => write!(out, "{};5;{index}", base + 8),
        Color::Rgb(r, g, b) => write!(out, "{};2;{r};{g};{b}", base + 8),
    }
    .expect("writing to memory");
}

/// One SGR sequence that changes the terminal's pen from `from` to `to`
/// with only what differs; from a pen not known (`None`), all of `to`
/// after a reset. A terminal draws the same as with a reset and every
/// part at each change, in fewer bytes.
fn write_pen(out: &mut Vec<u8>, from: Option<Pen>, to: Pen) {
    let start = out.len();
    out.extend_from_slice(b"\x1b[");
    let mut params = 0;
    let mut param = |out: &mut Vec<u8>, text: &str| {
        if params > 0 {
            out.push(b';');
        }
        out.extend_from_slice(text.as_bytes());
        params += 1;
    };
    let (fg, bg, mut attrs) = match from {
        Some(pen) => pen,
        None => {
            param(out, "0");
            (Color::Default, Color::Default, 0)
        }
    };
    // What ends: bold and dim end together, and the other goes on again.
    let mut ended = 0u8;
    for (bit, _, off) in ATTRIBUTES {
        if attrs & bit != 0 && to.2 & bit == 0 && ended & bit == 0 {
            param(out, off);
            ended |= if off == "22" { grid::BOLD | grid::DIM } else { bit };
        }
    }
    attrs &= !ended;
    for (bit, on, _) in ATTRIBUTES {
        if to.2 & bit != 0 && attrs & bit == 0 {
            param(out, on);
        }
    }
    if to.0 != fg {
        param(out, "");
        colour_params(out, to.0, 30);
    }
    if to.1 != bg {
        param(out, "");
        colour_params(out, to.1, 40);
    }
    if params == 0 {
        out.truncate(start);
    } else {
        out.push(b'm');
    }
}

/// A key press in Neovim notation, or `None` for keys that are not bindable.
fn key_notation(key: KeyEvent) -> Option<String> {
    let mods = key.modifiers;
    let (name, is_char) = match key.code {
        // A terminal sends Ctrl-\ Ctrl-] Ctrl-^ Ctrl-_ as the bytes 0x1c to
        // 0x1f, which crossterm reads as Ctrl-4 to Ctrl-7: they are the keys
        // that were pressed (`Ctrl-]` follows a link in help).
        KeyCode::Char(c @ '4'..='7') if mods.contains(KeyModifiers::CONTROL) => {
            (['\\', ']', '^', '_'][c as usize - '4' as usize].to_string(), true)
        }
        KeyCode::Char(' ') => ("Space".to_string(), false),
        KeyCode::Char('<') => ("lt".to_string(), false),
        KeyCode::Char(c) => (c.to_string(), true),
        KeyCode::Enter => ("CR".to_string(), false),
        KeyCode::Esc => ("Esc".to_string(), false),
        KeyCode::Backspace => ("BS".to_string(), false),
        KeyCode::Tab => ("Tab".to_string(), false),
        KeyCode::BackTab => ("S-Tab".to_string(), false),
        KeyCode::Left => ("Left".to_string(), false),
        KeyCode::Right => ("Right".to_string(), false),
        KeyCode::Up => ("Up".to_string(), false),
        KeyCode::Down => ("Down".to_string(), false),
        KeyCode::Home => ("Home".to_string(), false),
        KeyCode::End => ("End".to_string(), false),
        KeyCode::PageUp => ("PageUp".to_string(), false),
        KeyCode::PageDown => ("PageDown".to_string(), false),
        KeyCode::Delete => ("Del".to_string(), false),
        KeyCode::Insert => ("Insert".to_string(), false),
        KeyCode::F(n) => (format!("F{n}"), false),
        _ => return None,
    };
    let mut prefix = String::new();
    if mods.contains(KeyModifiers::CONTROL) {
        prefix.push_str("C-");
    }
    if mods.contains(KeyModifiers::ALT) {
        prefix.push_str("A-");
    }
    // Shift is already part of a typed character, and of `S-Tab`.
    if mods.contains(KeyModifiers::SHIFT) && !is_char && key.code != KeyCode::BackTab {
        prefix.push_str("S-");
    }
    Some(if prefix.is_empty() && is_char {
        name
    } else {
        format!("<{prefix}{name}>")
    })
}

/// A pointer event, in cells; with the terminal reporting pixels, `cell`
/// is a cell's size, which makes cells of them.
fn mouse_event(mouse: MouseEvent, cell: Option<(u16, u16)>) -> InputEvent {
    let button = |b: MouseButton| match b {
        MouseButton::Left => "left",
        MouseButton::Right => "right",
        MouseButton::Middle => "middle",
    };
    let (kind, button) = match mouse.kind {
        MouseEventKind::Down(b) => (MouseKind::Down, button(b)),
        MouseEventKind::Up(b) => (MouseKind::Up, button(b)),
        MouseEventKind::Drag(b) => (MouseKind::Drag, button(b)),
        MouseEventKind::Moved => (MouseKind::Move, ""),
        MouseEventKind::ScrollUp => (MouseKind::ScrollUp, ""),
        MouseEventKind::ScrollDown => (MouseKind::ScrollDown, ""),
        MouseEventKind::ScrollLeft => (MouseKind::ScrollLeft, ""),
        MouseEventKind::ScrollRight => (MouseKind::ScrollRight, ""),
    };
    let mut mods = String::new();
    for (flag, letter) in [
        (KeyModifiers::CONTROL, 'C'),
        (KeyModifiers::ALT, 'A'),
        (KeyModifiers::SHIFT, 'S'),
    ] {
        if mouse.modifiers.contains(flag) {
            mods.push(letter);
        }
    }
    let (x, y, pixel) = match cell {
        Some((w, h)) => (mouse.column / w.max(1), mouse.row / h.max(1), Some((mouse.column, mouse.row))),
        None => (mouse.column, mouse.row, None),
    };
    InputEvent::Mouse {
        kind,
        button: button.into(),
        x,
        y,
        mods,
        pixel,
    }
}

#[cfg(test)]
mod tests {
    use super::emulator::PLAIN;
    use super::*;

    #[test]
    fn control_and_a_bracket_is_that_key_not_a_digit() {
        let ctrl = |c| key_notation(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
        assert_eq!(ctrl('5').as_deref(), Some("<C-]>"));
        assert_eq!(ctrl('4').as_deref(), Some("<C-\\>"));
        assert_eq!(ctrl('w').as_deref(), Some("<C-w>"));
        let five = key_notation(KeyEvent::new(KeyCode::Char('5'), KeyModifiers::NONE));
        assert_eq!(five.as_deref(), Some("5"));
    }

    #[test]
    fn a_change_of_pen_says_only_what_changed() {
        let pen = |from: Option<Pen>, to: Pen| {
            let mut out = Vec::new();
            write_pen(&mut out, from, to);
            String::from_utf8(out).unwrap()
        };
        let red = Color::Rgb(255, 0, 0);
        assert_eq!(pen(None, (red, Color::Default, grid::BOLD)), "\x1b[0;1;38;2;255;0;0m", "from a pen not known, all after a reset");
        assert_eq!(pen(Some((red, Color::Default, 0)), (red, Color::Indexed(4), 0)), "\x1b[44m", "the background alone");
        assert_eq!(pen(Some((red, Color::Default, 0)), (Color::Indexed(9), Color::Indexed(100), 0)), "\x1b[91;48;5;100m", "a bright one of the 16, and one of the 256");
        assert_eq!(pen(Some((red, Color::Default, 0)), PLAIN), "\x1b[39m");
        assert_eq!(pen(Some((red, red, grid::BOLD | grid::DIM)), (red, red, grid::DIM)), "\x1b[22;2m", "dim stays when bold ends: 22 ends both");
        assert_eq!(pen(Some((red, red, grid::BOLD | grid::UNDERLINE)), (red, red, grid::ITALIC)), "\x1b[22;24;3m");
        assert_eq!(pen(Some(PLAIN), PLAIN), "", "nothing for no change");
    }
}
