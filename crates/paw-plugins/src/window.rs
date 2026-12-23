//! Windows for plugin editors, and the small event loop plugins expect a host
//! to run for them.
//!
//! Plugin editors on Linux draw into an X11 window the host provides. The host
//! window here is a plain top-level window with nothing in it; the plugin
//! creates its own child inside. On a Wayland desktop this goes through
//! XWayland, like every other X11 program.
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_possible_wrap, reason = "debt: pay down")]

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ffi::{CStr, c_char, c_void};
use std::os::fd::RawFd;
use std::ptr;
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use x11rb::connection::Connection;
use x11rb::properties::WmSizeHints;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt as _, CreateWindowAux, EventMask, NotifyDetail,
    NotifyMode, PropMode, WindowClass,
};
use x11rb::protocol::xinput::{self, ConnectionExt as _};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

#[derive(Debug, PartialEq)]
pub(crate) enum WindowEvent {
    /// The user closed the window.
    Closed,
    Resized(u32, u32),
    /// The pointer came into the window: a visit starts.
    Entered,
    /// The pointer or the keyboard focus left the window, and a button was
    /// pressed while the pointer was in it: the person used the editor. A
    /// plugin that tells the host nothing of a change in its window (MODO
    /// BASS 2) has a new state only so.
    Used,
}

/// The events of each window that waits for its owner to ask.
type Waiting = HashMap<u32, Vec<WindowEvent>>;

/// What a person did in an editor in one visit of the pointer.
#[derive(Default)]
pub(crate) struct Visit {
    used: bool,
    /// The plugin told an edit of a parameter.
    edited: bool,
}

impl Visit {
    /// The pointer came into the window. A use that nobody took yet stays,
    /// with its edit: both can come before the host looks once.
    pub(crate) fn enter(&mut self) {
        if !self.used {
            self.edited = false;
        }
    }

    pub(crate) fn mark_used(&mut self) {
        self.used = true;
    }

    pub(crate) fn mark_edited(&mut self) {
        self.edited = true;
    }

    /// Whether the visit can have changed what no edit tells: it was used,
    /// and the plugin told no edit. The use is taken once, and the next
    /// visit starts clean.
    pub(crate) fn take_use(&mut self) -> bool {
        std::mem::take(&mut self.used) && !std::mem::take(&mut self.edited)
    }
}

/// The window of ours that the pointer is in, with its editor, and whether
/// a button was pressed since it came in.
#[derive(Default)]
struct Pointer {
    inside: Option<u32>,
    pressed: bool,
}

impl Pointer {
    /// The pointer came into `window`. The end of a grab that began in the
    /// window (a menu of the editor closed) continues the visit.
    fn enter(&mut self, window: u32, mode: NotifyMode, detail: NotifyDetail, waiting: &mut Waiting) {
        if !crosses(mode, detail) || mode == NotifyMode::UNGRAB && self.inside == Some(window) {
            return;
        }
        self.end_use(waiting);
        self.inside = Some(window);
        waiting.entry(window).or_default().push(WindowEvent::Entered);
    }

    fn leave(&mut self, window: u32, mode: NotifyMode, detail: NotifyDetail, waiting: &mut Waiting) {
        if crosses(mode, detail) && self.inside == Some(window) {
            self.end_use(waiting);
            self.inside = None;
        }
    }

    /// The keyboard focus left `window` for another window: the person can
    /// type in the terminal now, with the pointer still over the editor.
    fn lose_focus(&mut self, window: u32, mode: NotifyMode, detail: NotifyDetail, waiting: &mut Waiting) {
        let left = matches!(mode, NotifyMode::NORMAL | NotifyMode::WHILE_GRABBED)
            && !matches!(detail, NotifyDetail::INFERIOR | NotifyDetail::POINTER);
        if left && self.inside == Some(window) {
            self.end_use(waiting);
        }
    }

    fn press(&mut self) {
        self.pressed = self.inside.is_some();
    }

    fn end_use(&mut self, waiting: &mut Waiting) {
        if std::mem::take(&mut self.pressed)
            && let Some(window) = self.inside
        {
            waiting.entry(window).or_default().push(WindowEvent::Used);
        }
    }

    fn uses(&self, window: u32) -> bool {
        self.pressed && self.inside == Some(window)
    }

    fn forget(&mut self, window: u32) {
        if self.inside == Some(window) {
            *self = Self::default();
        }
    }
}

/// The connection to the X server, shared by every editor window.
struct Display {
    conn: RustConnection,
    root: u32,
    black: u32,
    wm_protocols: u32,
    wm_delete: u32,
    net_wm_name: u32,
    net_active_window: u32,
    utf8_string: u32,
    /// Events read off the connection, waiting for their window to ask.
    events: RefCell<Waiting>,
    pointer: RefCell<Pointer>,
    /// The windows that did not show yet since they were made.
    opening: RefCell<HashSet<u32>>,
}

thread_local! {
    static DISPLAY: RefCell<Option<Rc<Display>>> = const { RefCell::new(None) };
}

/// Why the X display cannot be reached, in terms of what to do about it.
fn why_unreachable() -> String {
    let Some(display) = std::env::var_os("DISPLAY").filter(|d| !d.is_empty()) else {
        return "plugin windows need an X display, and DISPLAY is not set here: \
                start from a terminal on the desktop"
            .into();
    };
    let display = display.to_string_lossy();
    match std::env::var_os("XAUTHORITY").map(std::path::PathBuf::from) {
        Some(file) if !file.exists() => format!(
            "plugin windows cannot reach the X display {display}: this terminal is older than \
             the display it names (its XAUTHORITY, {}, is gone); open a new terminal",
            file.display()
        ),
        _ => format!("plugin windows cannot reach the X display {display}"),
    }
}

/// Make the display reachable from a terminal that has outlived it.
///
/// A display that is restarted gets a new authority file, and a terminal
/// (or a multiplexer session) started before that still names the old one in
/// `XAUTHORITY`: every X program started from it is then turned away. When
/// the file named is gone, look for the one the display uses now, in the
/// places desktops keep them, and put the first that lets us in into the
/// environment, where plugins look for it too when they open their windows.
///
/// `home` is the user's home folder, where `~/.Xauthority` is: the program
/// gives `$HOME`. Returns what it changed, for the log.
///
/// # Safety
///
/// It changes the environment: call it before any other thread starts
/// (in this process, or in a library it loaded), while nothing else can
/// read or write the environment at the same time.
pub unsafe fn repair_display_env(home: Option<&std::path::Path>) -> Option<String> {
    std::env::var_os("DISPLAY").filter(|d| !d.is_empty())?;
    let stale = std::env::var_os("XAUTHORITY").map(std::path::PathBuf::from);
    match &stale {
        Some(file) if file.exists() => return None,
        Some(_) => {}
        // With none named the default is used, if there is one.
        None => {
            if home?.join(".Xauthority").exists() || x11rb::connect(None).is_ok() {
                return None;
            }
        }
    }
    let mut candidates: Vec<(std::time::SystemTime, std::path::PathBuf)> = Vec::new();
    if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") {
        for entry in std::fs::read_dir(runtime).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("xauth_") || name.starts_with(".mutter-Xwaylandauth") {
                let modified = entry.metadata().and_then(|m| m.modified()).ok();
                candidates.push((modified.unwrap_or(std::time::UNIX_EPOCH), entry.path()));
            }
        }
    }
    // The newest first: it belongs to the display that is running now.
    candidates.sort_by_key(|candidate| std::cmp::Reverse(candidate.0));
    if let Some(home) = home {
        candidates.push((std::time::UNIX_EPOCH, home.join(".Xauthority")));
    }
    for (_, file) in candidates.into_iter().filter(|(_, file)| file.exists()) {
        // SAFETY: No other thread is running yet, as the caller of this `unsafe fn` promised, so
        // nothing reads or writes the environment at the same time.
        unsafe { std::env::set_var("XAUTHORITY", &file) };
        if x11rb::connect(None).is_ok() {
            return Some(format!(
                "this terminal named an X authority file that is gone ({}); using {} instead",
                stale
                    .as_ref()
                    .map_or("none".into(), |f| f.display().to_string()),
                file.display()
            ));
        }
    }
    match stale {
        // SAFETY: As above: no other thread is running yet, as the caller promised.
        Some(file) => unsafe { std::env::set_var("XAUTHORITY", file) },
        // SAFETY: As above: no other thread is running yet, as the caller promised.
        None => unsafe { std::env::remove_var("XAUTHORITY") },
    }
    None
}

fn display() -> Result<Rc<Display>> {
    DISPLAY.with(|slot| {
        if let Some(display) = slot.borrow().as_ref() {
            return Ok(display.clone());
        }
        let (conn, screen) = x11rb::connect(None).with_context(why_unreachable)?;
        let atom =
            |name: &[u8]| -> Result<u32> { Ok(conn.intern_atom(false, name)?.reply()?.atom) };
        let display = Rc::new(Display {
            root: conn.setup().roots[screen].root,
            black: conn.setup().roots[screen].black_pixel,
            wm_protocols: atom(b"WM_PROTOCOLS")?,
            wm_delete: atom(b"WM_DELETE_WINDOW")?,
            net_wm_name: atom(b"_NET_WM_NAME")?,
            net_active_window: atom(b"_NET_ACTIVE_WINDOW")?,
            utf8_string: atom(b"UTF8_STRING")?,
            events: RefCell::new(HashMap::new()),
            pointer: RefCell::default(),
            opening: RefCell::default(),
            conn,
        });
        display.select_presses();
        *slot.borrow_mut() = Some(display.clone());
        Ok(display)
    })
}

impl Display {
    /// Read whatever the server has sent and file it under its window.
    fn pump(&self) {
        let mut events = self.events.borrow_mut();
        let mut pointer = self.pointer.borrow_mut();
        while let Ok(Some(event)) = self.conn.poll_for_event() {
            match event {
                Event::ClientMessage(e) if e.data.as_data32()[0] == self.wm_delete => {
                    events
                        .entry(e.window)
                        .or_default()
                        .push(WindowEvent::Closed);
                }
                Event::ConfigureNotify(e) => {
                    let size = WindowEvent::Resized(e.width as u32, e.height as u32);
                    events.entry(e.window).or_default().push(size);
                }
                Event::MapNotify(e) if self.opening.borrow_mut().remove(&e.window) => self.activate(e.window),
                Event::EnterNotify(e) => pointer.enter(e.event, e.mode, e.detail, &mut events),
                Event::LeaveNotify(e) => pointer.leave(e.event, e.mode, e.detail, &mut events),
                Event::FocusOut(e) => pointer.lose_focus(e.event, e.mode, e.detail, &mut events),
                Event::XinputRawButtonPress(_) => pointer.press(),
                _ => {}
            }
        }
    }

    /// Ask the server for each press of a pointer button. The editor is a
    /// window of the plugin's own connection, so its presses do not come
    /// to this one: the raw events of XInput 2 come to each client. A
    /// server without XInput 2 gives none, and no editor is then used.
    fn select_presses(&self) {
        let supported = self.conn.xinput_xi_query_version(2, 2).ok().and_then(|cookie| cookie.reply().ok()).is_some();
        if supported {
            let mask = xinput::EventMask { deviceid: ALL_MASTER_DEVICES, mask: vec![xinput::XIEventMask::RAW_BUTTON_PRESS] };
            let _ = self.conn.xinput_xi_select_events(self.root, &[mask]);
        }
    }

    /// Ask the window manager to show `window` above the others and give
    /// it the keyboard. A person opens an editor with a key in a terminal,
    /// and the terminal keeps the focus. A window manager that prevents
    /// focus stealing can then put the editor below the terminal, where
    /// the person does not see it. The request says that it comes from
    /// the user (source 2), as a pager says, because a key opened the
    /// window. A window that shows again (another workspace, a window that
    /// was minimized) asks for nothing.
    fn activate(&self, window: u32) {
        let event = ClientMessageEvent::new(32, window, self.net_active_window, [2, x11rb::CURRENT_TIME, 0, 0, 0]);
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        let _ = self.conn.send_event(false, self.root, mask, event);
        let _ = self.conn.flush();
    }
}

/// The device id of XInput 2 for all master devices: each pointer.
const ALL_MASTER_DEVICES: u16 = 1;

/// Whether a crossing event tells that the pointer came into or left the
/// whole window, its editor too. A move between the window and the editor
/// inside it (detail `Inferior`) is not, and nor is the start of a grab. The
/// end of a grab is: a drag that ends outside the window leaves it so.
fn crosses(mode: NotifyMode, detail: NotifyDetail) -> bool {
    mode != NotifyMode::GRAB && detail != NotifyDetail::INFERIOR
}

/// Keep a plugin's X11 mistakes from ending the program. Call it before the
/// plugin is made: a toolkit talks to the display as it starts, also for a
/// plugin whose editor never opens.
///
/// Plugins talk to the X server through Xlib, whose default reaction to any
/// protocol error is to exit the process. Applications replace that handler;
/// plugins leave it to the host. This host does not use Xlib itself, so it
/// looks the function up in the copy the plugin brought with it.
pub(crate) fn tolerate_x_errors() {
    unsafe extern "C" fn ignore(
        _display: *mut std::ffi::c_void,
        _error: *mut std::ffi::c_void,
    ) -> i32 {
        0
    }
    type Handler = unsafe extern "C" fn(*mut std::ffi::c_void, *mut std::ffi::c_void) -> i32;
    // SAFETY: The library is opened by name, so this is the Xlib the plugin already loaded (or the
    // system's); `XSetErrorHandler` has the signature `Handler` by the Xlib ABI, and `ignore`
    // matches `Handler`. The library is forgotten, not closed, so `ignore` and the symbol stay valid.
    unsafe {
        // Opening by name finds the library a plugin has already loaded.
        let Ok(xlib) = libloading::Library::new("libX11.so.6") else {
            return;
        };
        if let Ok(set_handler) =
            xlib.get::<unsafe extern "C" fn(Handler) -> Option<Handler>>(b"XSetErrorHandler\0")
        {
            set_handler(ignore);
        }
        std::mem::forget(xlib);
    }
}

/// How much plugin editors should magnify themselves: 1 on an ordinary
/// screen, 2 on one with twice the pixel density.
///
/// X11 has no per-window scale, and plugins that are not told draw at 1 and
/// come out tiny or blurred on a dense screen. Desktops publish the scale as
/// the `Xft.dpi` resource (96 is 1), which a Wayland compositor also sets for
/// its X11 programs when it lets them scale themselves. `PAW_UI_SCALE`
/// overrides it.
pub(crate) fn ui_scale() -> f64 {
    static SCALE: OnceLock<f64> = OnceLock::new();
    *SCALE.get_or_init(|| {
        let from_env = std::env::var("PAW_UI_SCALE")
            .ok()
            .and_then(|text| text.parse::<f64>().ok());
        let from_x = || {
            let display = display().ok()?;
            let reply = display
                .conn
                .get_property(
                    false,
                    display.root,
                    AtomEnum::RESOURCE_MANAGER,
                    AtomEnum::STRING,
                    0,
                    1 << 20,
                )
                .ok()?
                .reply()
                .ok()?;
            let resources = String::from_utf8_lossy(&reply.value).into_owned();
            let dpi = resources
                .lines()
                .find_map(|line| line.strip_prefix("Xft.dpi:"))?;
            Some(dpi.trim().parse::<f64>().ok()? / 96.0)
        };
        from_env
            .or_else(from_x)
            .filter(|scale| scale.is_finite())
            .unwrap_or(1.0)
            .clamp(0.5, 4.0)
    })
}

/// A Gtk window around a plugin editor that is a bare Gtk widget.
///
/// The host links no toolkit. The editor's library brings Gtk in with it, and
/// the dozen functions needed are looked up in that copy, which is also the
/// only one the widget can live in: Gtk 2 for a Gtk 2 editor, Gtk 3 for a
/// Gtk 3 one. Gtk 3 windows are native Wayland windows.
pub(crate) struct GtkWindow {
    gtk: Gtk,
    window: *mut c_void,
    widget: *mut c_void,
    closed: Box<Cell<bool>>,
}

type GtkObject = *mut c_void;

#[derive(Clone, Copy)]
struct Gtk {
    container_remove: unsafe extern "C" fn(GtkObject, GtkObject),
    widget_destroy: unsafe extern "C" fn(GtkObject),
    events_pending: unsafe extern "C" fn() -> i32,
    main_iteration_do: unsafe extern "C" fn(i32) -> i32,
    object_unref: unsafe extern "C" fn(GtkObject),
}

impl GtkWindow {
    /// Put `widget` in a new window and show it.
    ///
    /// # Safety
    /// `widget` must be a `GtkWidget` made by a library already loaded into
    /// this process.
    pub(crate) unsafe fn wrap(widget: *mut c_void, title: &CStr) -> Result<Self> {
        use libloading::os::unix::{Library, RTLD_LAZY};
        if widget.is_null() {
            anyhow::bail!("the editor gave back no widget");
        }
        // SAFETY: `widget` is a `GtkWidget` of a library already loaded (the caller's promise on `wrap`), and
        // the library is opened with RTLD_NOLOAD so it is that same copy. Each symbol is looked up by
        // the name of a Gtk function whose C signature is the type given, and the library is held in
        // ManuallyDrop so the copied function pointers stay valid. Gtk is called from the thread that
        // made the window, with the window and widget made here; `closed` is a Box that the window owns
        // and that lives past the signal handler, which `widget_destroy` ends in Drop.
        unsafe {
            // Only a copy that is already loaded: the one the editor uses.
            let lib = ["libgtk-3.so.0", "libgtk-x11-2.0.so.0"]
                .iter()
                .find_map(|name| Library::open(Some(name), RTLD_LAZY | libc::RTLD_NOLOAD).ok())
                .context("the editor's Gtk library is not loaded")?;
            let lib = std::mem::ManuallyDrop::new(lib);
            macro_rules! symbol {
                ($name:literal: $ty:ty) => {
                    *lib.get::<$ty>($name)
                        .context(concat!("Gtk lacks ", stringify!($name)))?
                };
            }
            let init = symbol!(b"gtk_init_check\0": unsafe extern "C" fn(*mut i32, *mut *mut *mut c_char) -> i32);
            let window_new = symbol!(b"gtk_window_new\0": unsafe extern "C" fn(i32) -> GtkObject);
            let set_title =
                symbol!(b"gtk_window_set_title\0": unsafe extern "C" fn(GtkObject, *const c_char));
            let container_add =
                symbol!(b"gtk_container_add\0": unsafe extern "C" fn(GtkObject, GtkObject));
            let show_all = symbol!(b"gtk_widget_show_all\0": unsafe extern "C" fn(GtkObject));
            let object_ref =
                symbol!(b"g_object_ref\0": unsafe extern "C" fn(GtkObject) -> GtkObject);
            let connect = symbol!(b"g_signal_connect_data\0": unsafe extern "C" fn(GtkObject, *const c_char, *const c_void, *mut c_void, *const c_void, i32) -> u64);
            let gtk = Gtk {
                container_remove: symbol!(b"gtk_container_remove\0": unsafe extern "C" fn(GtkObject, GtkObject)),
                widget_destroy: symbol!(b"gtk_widget_destroy\0": unsafe extern "C" fn(GtkObject)),
                events_pending: symbol!(b"gtk_events_pending\0": unsafe extern "C" fn() -> i32),
                main_iteration_do: symbol!(b"gtk_main_iteration_do\0": unsafe extern "C" fn(i32) -> i32),
                object_unref: symbol!(b"g_object_unref\0": unsafe extern "C" fn(GtkObject)),
            };
            if init(ptr::null_mut(), ptr::null_mut()) == 0 {
                anyhow::bail!("Gtk could not open a display");
            }
            unsafe extern "C" fn on_delete(
                _window: GtkObject,
                _event: *mut c_void,
                closed: *mut c_void,
            ) -> i32 {
                // SAFETY: `closed` is the `*const Cell<bool>` that `wrap` passed to `g_signal_connect_data`; the Box
                // it points into is owned by the GtkWindow, which destroys the window (and so the handler)
                // before the Box drops, and Gtk calls the handler on the same thread.
                unsafe { &*(closed as *const Cell<bool>) }.set(true);
                // Handled: the host takes the window down itself.
                1
            }
            let closed = Box::new(Cell::new(false));
            let window = window_new(0);
            set_title(window, title.as_ptr());
            // Hold the widget, so taking it out of the window later does not free it.
            object_ref(widget);
            container_add(window, widget);
            connect(
                window,
                c"delete-event".as_ptr(),
                on_delete as *const c_void,
                &raw const *closed as *mut c_void,
                ptr::null(),
                0,
            );
            show_all(window);
            Ok(Self {
                gtk,
                window,
                widget,
                closed,
            })
        }
    }

    /// Let Gtk handle what is waiting. Returns whether the user closed the window.
    pub(crate) fn run(&mut self) -> bool {
        // SAFETY: `gtk` holds Gtk functions found in `wrap`, and nothing here frees the window or the
        // widget, so the calls work on live objects; they run on the thread that made the window.
        unsafe {
            // Bounded, so a flood of events cannot hold the host up.
            for _ in 0..200 {
                if (self.gtk.events_pending)() == 0 {
                    break;
                }
                (self.gtk.main_iteration_do)(0);
            }
        }
        self.closed.get()
    }

    /// Take the widget out of the window, before its editor destroys it.
    pub(crate) fn release(&self) {
        // SAFETY: `window` and `widget` are live (created in `wrap`, destroyed only in Drop), and the widget
        // was added to this window, which `gtk_container_remove` requires.
        unsafe { (self.gtk.container_remove)(self.window, self.widget) };
    }
}

impl Drop for GtkWindow {
    fn drop(&mut self) {
        // SAFETY: The widget was referenced in `wrap` and the window is made there; each is released once,
        // here, and the window is destroyed after the widget reference is dropped, on the creating thread.
        unsafe {
            (self.gtk.object_unref)(self.widget);
            (self.gtk.widget_destroy)(self.window);
        }
        self.run();
    }
}

/// The size of an editor window, as the host asks for it and as the
/// window manager gives it.
///
/// A window manager can refuse a size: it keeps a window that is larger than
/// the screen at the size of the screen. The plugin then asks for its own
/// size again, and a host that asks the window manager again each time
/// resizes the window in a loop. Each turn of the loop calls the editor, and
/// a bridged editor (yabridge) then has no time to draw or to take clicks.
/// So the host asks for one size once, and a size that the window manager
/// gives is the size of the window.
#[derive(Debug, PartialEq, Eq)]
struct WindowSize {
    /// The size that the window has: the last size that the X server told.
    given: (u32, u32),
    /// The size that the host asked for last, until the window manager
    /// gives it.
    asked: Option<(u32, u32)>,
}

impl WindowSize {
    fn new(size: (u32, u32)) -> Self {
        Self { given: size, asked: None }
    }

    /// Whether to ask the window manager for `size`: not when the window
    /// has it, and not when the host asked for it already.
    fn ask(&mut self, size: (u32, u32)) -> bool {
        let known = self.asked.unwrap_or(self.given);
        if size == known {
            return false;
        }
        self.asked = Some(size);
        true
    }

    /// Take the size that the X server told. Returns whether it is news for
    /// the editor: a size that the host did not ask for and that the window
    /// did not have.
    fn told(&mut self, size: (u32, u32)) -> bool {
        let granted = self.asked == Some(size);
        if granted {
            self.asked = None;
        }
        let news = !granted && size != self.given;
        self.given = size;
        news
    }
}

/// A top-level window for a plugin to put its editor in.
pub(crate) struct HostWindow {
    display: Rc<Display>,
    id: u32,
    size: WindowSize,
    /// The editor cannot be resized by the user.
    fixed: bool,
}

impl HostWindow {
    /// Make the window and show it. The X server has it at the return: the
    /// plugin puts its editor in it through a connection of its own, and the
    /// server can read that one first.
    pub(crate) fn new(title: &str, width: u32, height: u32) -> Result<Self> {
        tolerate_x_errors();
        let display = display()?;
        let conn = &display.conn;
        let id = conn.generate_id()?;
        let (width, height) = (width.clamp(1, 16384), height.clamp(1, 16384));
        conn.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            id,
            display.root,
            0,
            0,
            width as u16,
            height as u16,
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            // Black where the editor does not reach, rather than whatever was
            // on screen before.
            &CreateWindowAux::new()
                .background_pixel(display.black)
                .event_mask(EventMask::STRUCTURE_NOTIFY | EventMask::ENTER_WINDOW | EventMask::LEAVE_WINDOW | EventMask::FOCUS_CHANGE),
        )?;
        conn.change_property8(
            PropMode::REPLACE,
            id,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            title.as_bytes(),
        )?;
        conn.change_property8(
            PropMode::REPLACE,
            id,
            display.net_wm_name,
            display.utf8_string,
            title.as_bytes(),
        )?;
        conn.change_property8(
            PropMode::REPLACE,
            id,
            AtomEnum::WM_CLASS,
            AtomEnum::STRING,
            b"paw\0paw-plugin\0",
        )?;
        // Ask to be told when the user closes the window, instead of being killed.
        conn.change_property32(
            PropMode::REPLACE,
            id,
            display.wm_protocols,
            AtomEnum::ATOM,
            &[display.wm_delete],
        )?;
        display.opening.borrow_mut().insert(id);
        conn.map_window(id)?;
        conn.sync()?;
        Ok(Self {
            display,
            id,
            size: WindowSize::new((width, height)),
            fixed: false,
        })
    }

    /// Whether the pointer is in the window now, and a button was pressed
    /// since it came in: the editor is in use as it closes.
    pub(crate) fn in_use(&self) -> bool {
        self.display.pointer.borrow().uses(self.id)
    }

    /// The X11 window id, which is what plugins take as their parent.
    pub(crate) fn id(&self) -> u32 {
        self.id
    }

    /// Say whether the editor has one size only. The window manager then
    /// offers no resizing, and a tiling one floats the window at that size
    /// instead of stretching or cropping an editor that cannot follow.
    pub(crate) fn set_fixed(&mut self, fixed: bool) {
        self.fixed = fixed;
        self.hint_size(self.size.given);
    }

    fn hint_size(&self, (width, height): (u32, u32)) {
        let size = self.fixed.then_some((width as i32, height as i32));
        let hints = WmSizeHints {
            min_size: size,
            max_size: size,
            ..WmSizeHints::new()
        };
        let _ = hints.set_normal_hints(&self.display.conn, self.id);
        let _ = self.display.conn.flush();
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        let (width, height) = (width.clamp(1, 16384), height.clamp(1, 16384));
        if !self.size.ask((width, height)) {
            return;
        }
        self.hint_size((width, height));
        let conn = &self.display.conn;
        let _ = conn.configure_window(
            self.id,
            &ConfigureWindowAux::new().width(width).height(height),
        );
        let _ = conn.flush();
    }

    /// The size of a window inside this one: the plugin's own, once it exists.
    pub(crate) fn child_size(&self, child: u32) -> Option<(u32, u32)> {
        let geometry = self.display.conn.get_geometry(child).ok()?.reply().ok()?;
        Some((geometry.width as u32, geometry.height as u32))
    }

    /// What has happened to the window since the last call. A size that the
    /// host asked for, or that the window has already, is not reported.
    pub(crate) fn events(&mut self) -> Vec<WindowEvent> {
        self.display.pump();
        let mut events = self
            .display
            .events
            .borrow_mut()
            .remove(&self.id)
            .unwrap_or_default();
        events.retain(|event| match *event {
            WindowEvent::Resized(width, height) => self.size.told((width, height)),
            WindowEvent::Closed | WindowEvent::Entered | WindowEvent::Used => true,
        });
        events
    }
}

impl Drop for HostWindow {
    fn drop(&mut self) {
        let _ = self.display.conn.destroy_window(self.id);
        let _ = self.display.conn.flush();
        self.display.events.borrow_mut().remove(&self.id);
        self.display.opening.borrow_mut().remove(&self.id);
        self.display.pointer.borrow_mut().forget(self.id);
    }
}

/// File descriptors and timers a plugin has asked the host to watch, each
/// tagged with whatever the format needs to call the plugin back.
pub(crate) struct Watches<F, T> {
    pub fds: Vec<(RawFd, F)>,
    timers: Vec<(Duration, Instant, T)>,
}

impl<F, T> Default for Watches<F, T> {
    fn default() -> Self {
        Self {
            fds: Vec::new(),
            timers: Vec::new(),
        }
    }
}

impl<F: Clone, T: Clone + PartialEq> Watches<F, T> {
    pub(crate) fn add_timer(&mut self, period_ms: u64, tag: T) {
        // Plugins ask for timers as fast as 1 ms; the host loop is coarser.
        let period = Duration::from_millis(period_ms.max(1));
        self.timers.push((period, Instant::now() + period, tag));
    }

    pub(crate) fn remove_timer(&mut self, tag: &T) {
        self.timers.retain(|(_, _, t)| t != tag);
    }

    /// Keep only the timers whose tag passes `keep`.
    pub(crate) fn timers_retain(&mut self, mut keep: impl FnMut(&T) -> bool) {
        self.timers.retain(|(_, _, t)| keep(t));
    }

    /// The file descriptors to call the plugin back for: all of them.
    ///
    /// Waiting for a descriptor to become readable is not enough. These are
    /// mostly X connections, and Xlib and xcb read ahead: events that arrived
    /// while the plugin waited for a reply sit in the library's own queue with
    /// nothing left on the socket, so an editor would stay blank until the
    /// next mouse movement. Plugin toolkits check their queue without
    /// blocking, so asking every time costs a function call.
    pub(crate) fn ready_fds(&self) -> Vec<(RawFd, F)> {
        self.fds.clone()
    }

    /// The timers that have come due, rescheduled for their next turn.
    pub(crate) fn due_timers(&mut self) -> Vec<T> {
        let now = Instant::now();
        let mut due = Vec::new();
        for (period, next, tag) in &mut self.timers {
            if *next <= now {
                due.push(tag.clone());
                *next = (*next + *period).max(now);
            }
        }
        due
    }
}

/// A size that a plugin asks its editor window to be, until the main thread
/// takes it. A plugin can ask from any thread, so the size is one atomic:
/// no lock and no wait. Zero is no size: a size has at least one pixel in
/// each direction.
#[derive(Default)]
pub(crate) struct PendingSize(AtomicU64);

impl PendingSize {
    /// Ask for `width` by `height`. Any thread.
    pub(crate) fn ask(&self, width: u32, height: u32) {
        let size = (u64::from(width.max(1)) << 32) | u64::from(height.max(1));
        self.0.store(size, Ordering::Relaxed);
    }

    /// The last size asked for since the last take. Main thread.
    pub(crate) fn take(&self) -> Option<(u32, u32)> {
        let size = self.0.swap(0, Ordering::Relaxed);
        let width = u32::try_from(size >> 32).ok()?;
        let height = u32::try_from(size & u64::from(u32::MAX)).ok()?;
        (size != 0).then_some((width, height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the X server tells of the pointer and the focus at window 1.
    #[derive(Debug)]
    enum Told {
        Enter(NotifyMode, NotifyDetail),
        Leave(NotifyMode, NotifyDetail),
        FocusOut(NotifyMode, NotifyDetail),
        Press,
    }

    #[test]
    fn a_press_is_a_use_once_the_pointer_or_the_focus_leaves_the_whole_window() {
        use Told::*;
        const OUT: NotifyDetail = NotifyDetail::NONLINEAR_VIRTUAL;
        const CHILD: NotifyDetail = NotifyDetail::INFERIOR;
        const MOVE: NotifyMode = NotifyMode::NORMAL;
        let rows: [(&str, &[Told], usize); 10] = [
            ("the pointer leaves after a press", &[Press, Leave(MOVE, OUT)], 1),
            ("the pointer leaves with no press", &[Leave(MOVE, OUT)], 0),
            ("the pointer goes to the editor in the window", &[Press, Leave(MOVE, CHILD)], 0),
            ("a menu takes the pointer", &[Press, Leave(NotifyMode::GRAB, OUT)], 0),
            ("a drag ends outside the window", &[Press, Leave(NotifyMode::UNGRAB, OUT)], 1),
            ("a menu closes over the window, then the pointer leaves", &[Press, Enter(NotifyMode::UNGRAB, OUT), Leave(MOVE, OUT)], 1),
            ("the focus leaves with the pointer inside", &[Press, FocusOut(MOVE, OUT)], 1),
            ("the focus leaves, then the pointer", &[Press, FocusOut(NotifyMode::WHILE_GRABBED, OUT), Leave(MOVE, OUT)], 1),
            ("the focus goes to the editor in the window", &[Press, FocusOut(MOVE, CHILD)], 0),
            ("the pointer comes in again with its exit not told", &[Press, Enter(MOVE, OUT)], 1),
        ];
        for (row, told, uses) in rows {
            let (mut pointer, mut waiting) = (Pointer::default(), Waiting::new());
            pointer.enter(1, MOVE, OUT, &mut waiting);
            for event in told {
                match *event {
                    Enter(mode, detail) => pointer.enter(1, mode, detail, &mut waiting),
                    Leave(mode, detail) => pointer.leave(1, mode, detail, &mut waiting),
                    FocusOut(mode, detail) => pointer.lose_focus(1, mode, detail, &mut waiting),
                    Press => pointer.press(),
                }
            }
            let found = waiting.remove(&1).unwrap_or_default().into_iter().filter(|e| *e == WindowEvent::Used).count();
            assert_eq!(found, uses, "{row}");
        }
    }

    #[test]
    fn a_visit_marks_the_state_once_when_it_was_used_and_told_no_edit() {
        type Act = fn(&mut Visit);
        const ENTER: Act = Visit::enter;
        const USE: Act = Visit::mark_used;
        const EDIT: Act = Visit::mark_edited;
        let rows: [(&str, &[Act], bool); 6] = [
            ("no use", &[ENTER], false),
            ("an edit with no use", &[ENTER, EDIT], false),
            ("a use that the plugin told", &[ENTER, EDIT, USE], false),
            ("a use that the plugin did not tell", &[ENTER, USE], true),
            ("an edit of the visit before", &[ENTER, EDIT, ENTER, USE], true),
            ("a use, and the next visit before the host looks", &[ENTER, USE, ENTER], true),
        ];
        for (row, acts, marks) in rows {
            let mut visit = Visit::default();
            for act in acts {
                act(&mut visit);
            }
            assert_eq!([visit.take_use(), visit.take_use()], [marks, false], "{row}");
        }
    }

    /// The host and a window manager that keeps the window within a
    /// screen of `screen`, for a plugin that always wants `wanted`: the
    /// sizes that the host asks for, over `turns` looks at the window.
    fn asks_against_a_screen(wanted: (u32, u32), screen: (u32, u32), turns: usize) -> Vec<(u32, u32)> {
        let mut size = WindowSize::new(wanted);
        let mut told = Some((wanted.0.min(screen.0), wanted.1.min(screen.1)));
        let mut asked = Vec::new();
        for _ in 0..turns {
            let Some(given) = told.take() else { break };
            if size.told(given) && size.ask(wanted) {
                asked.push(wanted);
                told = Some((wanted.0.min(screen.0), wanted.1.min(screen.1)));
            }
        }
        asked
    }

    #[test]
    fn the_host_asks_once_for_a_size_that_the_window_manager_refuses() {
        assert_eq!(asks_against_a_screen((2394, 1470), (1920, 1043), 100), [(2394, 1470)], "one ask, then the size of the screen stays");
        assert_eq!(asks_against_a_screen((800, 600), (1920, 1043), 100), [], "a size that fits needs no ask");
    }

    #[test]
    fn a_size_that_the_host_asked_for_is_no_news_and_a_size_of_the_person_is() {
        let mut size = WindowSize::new((640, 480));
        assert!(size.ask((800, 600)), "a new size is asked for");
        assert!(!size.ask((800, 600)), "the same size is not asked for again");
        assert!(!size.told((800, 600)), "the size that the host asked for");
        assert!(size.told((1000, 700)), "a size that the person gave");
        assert!(!size.told((1000, 700)), "the size that the window has");
    }

    #[test]
    fn a_size_asked_from_another_thread_is_taken_once_with_its_last_value() {
        let pending = PendingSize::default();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                pending.ask(640, 480);
                pending.ask(800, 0);
            });
        });
        assert_eq!(pending.take(), Some((800, 1)), "the last size, at least one pixel high");
        assert_eq!(pending.take(), None, "taken once");
    }
}
