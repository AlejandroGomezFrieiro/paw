//! The state that the kernel and the functions of `paw.api` share.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::time::Instant;

use paw_types::EventKind;
use serde_json::Value;

use crate::clock::Clock;
use crate::io::Io;
use crate::session::Session;
use crate::watchdog::Watchdog;

use super::calls;
use super::screen::Screen;
use super::timers::Timers;

pub(crate) struct Env {
    pub config_dir: PathBuf,
    /// Load the Lua runtime from this directory instead of the built-in copy.
    pub runtime_dir: Option<PathBuf>,
    /// Skip the user's configuration and extensions.
    pub clean: bool,
    pub scripted: bool,
    pub terminal: bool,
    pub argv: Vec<String>,
    /// The `paw` program, which runs the tool processes (`paw lang`).
    pub program: Option<PathBuf>,
    /// The folder of what comes with paw (`KernelOpts::bundle_dir`).
    pub bundle_dir: Option<PathBuf>,
}

/// Everything the kernel and the Lua API functions both reach into.
pub(crate) struct Shared {
    pub session: RefCell<Session>,
    /// The screen and the terminals that show it.
    pub screen: Screen,
    pub timers: Timers,
    /// Values that outlive a reload of the Lua state.
    pub state: RefCell<HashMap<String, Value>>,
    pub quit: Cell<Option<i32>>,
    pub reload: Cell<bool>,
    pub log: RefCell<VecDeque<String>>,
    /// Helper processes and sockets that extensions opened.
    pub io: RefCell<Io>,
    /// When the kernel started, on the wall: `paw.api.real_ms` measures
    /// from it.
    pub started: Instant,
    /// The schedule clock of the process (`paw --clock`): each turn reads
    /// it and gives its time to the session; the timers and `paw.api.now`
    /// read it.
    pub clock: Clock,
    /// Gives the free pages of the global allocator back to the system
    /// (`KernelOpts::free_pages`).
    pub free_pages: fn(),
    /// What came in for the kernel and is not handled yet.
    pub inbox: Inbox,
    /// A turn runs: a turn that starts now is nested in it (a handler that
    /// waits).
    pub turning: Cell<bool>,
    /// The turn that runs now is nested in another: its end leaves the
    /// undo step, the action of the user and the messages of the action to
    /// the outer turn.
    pub(crate) nested_turn: Cell<bool>,
    /// The terminals that show the screen, and what the connections
    /// upload and listen to.
    pub(crate) desk: RefCell<crate::kernel::Desk>,
    /// The connections, and which of them the turn is for.
    pub seats: Seats,
    /// Interrupts Lua that has run past its time limit.
    pub watchdog: Watchdog,
    /// The measurements that run on threads of their own.
    pub measures: crate::measure::Running,
    /// The one wait of the loop, the doorbell that the workers ring, and
    /// the wakes that they missed.
    pub(crate) waiter: crate::doorbell::Waiter,
    /// What the log was last told of the counters of the audio thread.
    pub(crate) audio_watch: RefCell<crate::kernel::AudioWatch>,
    /// The scenes graphical frontends are sent (`crate::scene`).
    pub scenes: RefCell<crate::scene::Scenes>,
    /// The descriptions of views and the marks of their layers that the
    /// Lua state gave (`paw.view`).
    pub(crate) views: RefCell<crate::views::Views>,
    /// The surfaces of views and of their windows that the Lua state gave
    /// (`paw.surface`).
    pub(crate) surfaces: RefCell<crate::surfaces::Surfaces>,
    /// The cursor and the scroll of the views of each seat (`paw.cursor`).
    pub(crate) view_state: RefCell<crate::view_state::ViewStates>,
    /// The bindings of the keys, and the keys that wait in the kernel (`paw.keymap`).
    pub(crate) keymap: RefCell<crate::keymap::Keymap>,
    /// What Lua last read of the moves of each clip, for
    /// `paw.api.clip_control_changes`.
    pub(crate) control_reads: RefCell<crate::session::controls::reads::Reads>,
    /// The picker of each seat, and the view that has its keys
    /// (`paw.pick`).
    pub(crate) pickers: RefCell<crate::pick::Pickers>,
    /// The names of the commands, for the reading of a command line
    /// (`paw.api.ex_name_put`, `paw.api.ex_name_remove`).
    pub(crate) ex_names: RefCell<crate::ex::Names>,
    /// The last folder that path completion read (`paw.api.path_candidates`).
    pub(crate) path_listing: RefCell<crate::path_complete::PathListing>,
    /// The prompt of the command line of each seat (`paw.ui.input`).
    pub(crate) prompts: RefCell<crate::cmdline::Prompts>,
    /// The text of each text buffer and the cursor of each window on one
    /// (`paw.api.textbuf_*`).
    pub(crate) texts: RefCell<crate::textbuf::Texts>,
    /// How many times the kernel called each entry point of `paw._kernel`.
    pub(crate) calls: calls::CallCounts,
    /// The row map of each window of the arrange view of each seat.
    pub(crate) rows: RefCell<crate::rows::RowMaps>,
    /// The seats whose keys go to a prompt of the command line, for the
    /// admission of a call while the Lua heap is over its cap.
    pub(crate) cmdline_seats: crate::admission::CmdlineSeats,
    /// The state of the session that the Lua suite marked at its start
    /// (`paw.api.test_state_mark`), to put back after each part.
    pub(crate) test_mark: RefCell<Option<crate::session::TestMark>>,
    /// The messages of the program, and the one on the command row.
    pub(crate) messages: RefCell<crate::messages::Messages>,
    /// When the end of a turn calls its part in Lua.
    pub(crate) turn_end: crate::kernel::TurnEnd,
    /// The state of the frontend that each connection that watches it has.
    pub(crate) frontend: RefCell<crate::frontend_state::FrontendState>,
    pub env: Env,
}

/// The connections on the control socket, and which of them the turn is
/// for.
pub(crate) struct Seats {
    /// The connections on the control socket, for pushing events to them.
    pub clients: crate::rpc::Clients,
    /// The connection whose terminal the input being handled came from, or
    /// whose call is being answered, or 0 for the program's own.
    pub input_from: Cell<u64>,
    /// The connections whose terminals asked to leave, for the kernel to
    /// let go after this turn.
    pub detach: RefCell<Vec<u64>>,
    /// The connection whose seat Lua entered last (`paw._kernel.seat`),
    /// while Lua is still in that seat: an entry of the same seat again
    /// changes nothing in Lua, and the kernel does not call it. None after
    /// Lua changes its seat itself (`paw.api.ui_seat`), after a seat opens
    /// or closes, and when a new Lua state starts.
    pub entered: Cell<Option<u64>>,
}

impl Seats {
    pub(crate) fn new(clients: crate::rpc::Clients) -> Self {
        Self { clients, input_from: Cell::new(0), detach: RefCell::default(), entered: Cell::new(None) }
    }
}

/// What the kernel handles now, as [`Inbox::typed_ahead`] reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Handled {
    /// No input and no request: the timers and the end of a turn.
    #[default]
    Other,
    /// An input or a request. `typed_before` typed inputs waited when it
    /// began: they came before it, and the typed inputs after them came
    /// while it ran. Only typed inputs count, as a nested turn removes
    /// other messages from the front of the queue while it runs.
    Input { typed_before: usize },
}

/// What came in for the kernel and is not handled yet.
pub(crate) struct Inbox {
    /// The kernel's messages: input, requests, MIDI and helper output.
    pub rx: std::sync::mpsc::Receiver<crate::kernel::KernelMsg>,
    /// Messages taken from `rx` and not handled yet, in the order they
    /// came: the one wait of the loop puts the message that woke it here,
    /// and a nested turn leaves the input and the requests here for the
    /// turn around it.
    pub waiting: RefCell<VecDeque<crate::kernel::KernelMsg>>,
    /// What the kernel handles now: an input or a request of a
    /// connection, or the other work of a turn (the timers and the end of
    /// the turn).
    pub handled: Cell<Handled>,
    /// A sender on the channel of `rx`, for `paw.api.input_send`.
    pub tx: crate::kernel::KernelSender,
}

impl Inbox {
    pub(crate) fn new(rx: std::sync::mpsc::Receiver<crate::kernel::KernelMsg>, tx: crate::kernel::KernelSender) -> Self {
        Self { rx, waiting: RefCell::default(), handled: Cell::new(Handled::Other), tx }
    }

    /// Take what came on the channel into `waiting`, in its order.
    pub(crate) fn take(&self) {
        self.waiting.borrow_mut().extend(self.rx.try_iter());
    }

    /// Whether a user typed input that no turn took yet, in any seat.
    pub(crate) fn input_waits(&self) -> bool {
        self.waiting.borrow().iter().any(|msg| msg.typed_in().is_some())
    }

    /// Start to handle a message: an input or a request when `input`.
    /// Gives what the kernel handled before, for [`Inbox::end`].
    pub(crate) fn begin(&self, input: bool) -> Handled {
        let now = if input {
            self.take();
            Handled::Input { typed_before: self.waiting.borrow().iter().filter(|msg| msg.typed_in().is_some()).count() }
        } else {
            Handled::Other
        };
        self.handled.replace(now)
    }

    /// The message that [`Inbox::begin`] started is handled.
    pub(crate) fn end(&self, outer: Handled) {
        self.handled.set(outer);
    }

    /// Whether the user of `seat` typed input that no turn took yet, and
    /// that came before Lua asks a question now, so that it is no answer to
    /// it. While the kernel handles an input, only the input that came
    /// while it ran counts: the user did not see the question then. The
    /// input that waited before it (typed in one burst, as a paste or a
    /// remote `ui.input`) is the answer of the question that it asks.
    pub(crate) fn typed_ahead(&self, seat: crate::view_state::SeatId) -> bool {
        let before = match self.handled.get() {
            Handled::Other => 0,
            Handled::Input { typed_before } => typed_before,
        };
        self.take();
        self.waiting.borrow().iter().filter_map(crate::kernel::KernelMsg::typed_in).skip(before).any(|typed| typed == seat)
    }

    /// How many MIDI messages wait to be made into `midi.in` events.
    pub(crate) fn midi_waiting(&self) -> usize {
        self.take();
        self.waiting.borrow().iter().filter(|msg| matches!(msg, crate::kernel::KernelMsg::Midi(..))).count()
    }
}

impl Shared {
    /// Make `midi.in` events of the MIDI that waits, in its order, and
    /// leave the other messages waiting: a nested turn hears MIDI, and
    /// leaves the input and the requests for the turn around it.
    pub(crate) fn hear_midi(&self) {
        let midi: Vec<(u32, EventKind)> = {
            let mut waiting = self.inbox.waiting.borrow_mut();
            let mut midi = Vec::new();
            waiting.retain(|msg| match msg {
                crate::kernel::KernelMsg::Midi(port, kind) => {
                    midi.push((*port, *kind));
                    false
                }
                _ => true,
            });
            midi
        };
        for (port, kind) in midi {
            self.session.borrow_mut().midi_event(port, kind);
        }
    }

    /// Make `proc.output` events of what helper processes have written.
    pub(crate) fn hear_output(&self) {
        let arrived = self.io.borrow_mut().arrived();
        let mut session = self.session.borrow_mut();
        for id in arrived {
            session.doc.emit(crate::events::KernelEvent::ProcOutput(crate::events::ProcOutput { id }));
        }
    }

    /// Keep `line` in the ring of `paw.api.log_get`, and give it to the log
    /// at `level` with the target `kernel`.
    pub(crate) fn log(&self, level: tracing::Level, line: String) {
        match level {
            tracing::Level::ERROR => tracing::error!(target: "kernel", "{line}"),
            tracing::Level::WARN => tracing::warn!(target: "kernel", "{line}"),
            tracing::Level::INFO => tracing::info!(target: "kernel", "{line}"),
            _ => {
                tracing::debug!(target: "kernel", "{line}");
                return;
            }
        }
        self.keep(line);
    }

    /// Keep `line` in the ring of `paw.api.log_get`, the last 1000 lines.
    pub(crate) fn keep(&self, line: String) {
        let mut log = self.log.borrow_mut();
        if log.len() >= 1000 {
            log.pop_front();
        }
        log.push_back(line);
    }
}

#[cfg(all(test, feature = "native"))]
mod tests {
    use super::Inbox;
    use crate::kernel::{InputEvent, KernelMsg, KernelSender};

    fn request(client: u64, method: &str) -> KernelMsg {
        KernelMsg::Rpc { client, method: method.into(), params: serde_json::Value::Null, reply: tokio::sync::oneshot::channel().0 }
    }

    /// A message that comes, the seat asked about, and whether it is
    /// typed ahead for that seat.
    struct Row {
        what: &'static str,
        msg: fn() -> KernelMsg,
        seat: u64,
        typed: bool,
    }

    #[test]
    fn only_the_input_that_a_user_of_the_seat_typed_is_typed_ahead_and_in_an_input_only_what_came_while_it_ran() {
        let key = || KernelMsg::Input(InputEvent::Key(":".into()));
        let rows = [
            Row { what: "a key of the terminal, for seat 0", msg: key, seat: 0, typed: true },
            Row { what: "a paste of the terminal, for seat 0", msg: || KernelMsg::Input(InputEvent::Paste("x".into())), seat: 0, typed: true },
            Row { what: "a key of the terminal, for another seat", msg: key, seat: 7, typed: false },
            Row { what: "the input of an attached terminal, for its seat", msg: || request(7, "ui.input"), seat: 7, typed: true },
            Row { what: "the input of an attached terminal, for seat 0", msg: || request(7, "ui.input"), seat: 0, typed: false },
            Row { what: "a request that is not input", msg: || request(7, "eval"), seat: 7, typed: false },
            Row { what: "a new size of the terminal", msg: || KernelMsg::Input(InputEvent::Resize(80, 24)), seat: 0, typed: false },
            Row { what: "the output of a helper", msg: || KernelMsg::Output, seat: 0, typed: false },
        ];
        for Row { what, msg, seat, typed } in rows {
            let (tx, rx) = std::sync::mpsc::channel();
            let inbox = Inbox::new(rx, KernelSender::to_nowhere());
            tx.send(msg()).unwrap();
            assert_eq!(inbox.typed_ahead(seat), typed, "{what}");
            let outer = inbox.begin(true);
            assert!(!inbox.typed_ahead(seat), "{what}, which waited before the input that the kernel handles");
            tx.send(msg()).unwrap();
            assert_eq!(inbox.typed_ahead(seat), typed, "{what}, which came while the kernel handles an input");
            inbox.end(outer);
        }
    }

    #[test]
    fn a_nested_turn_that_drops_the_output_before_an_input_keeps_the_input_that_came_while_it_ran() {
        let key = || KernelMsg::Input(InputEvent::Key(":".into()));
        let (tx, rx) = std::sync::mpsc::channel();
        let inbox = Inbox::new(rx, KernelSender::to_nowhere());
        tx.send(KernelMsg::Output).unwrap();
        tx.send(key()).unwrap();
        let outer = inbox.begin(true);
        inbox.waiting.borrow_mut().retain(|msg| !matches!(msg, KernelMsg::Output));
        assert!(!inbox.typed_ahead(0), "the key that waited before the input is no key typed ahead");
        tx.send(key()).unwrap();
        assert!(inbox.typed_ahead(0), "the key that came while the input ran is typed ahead");
        inbox.end(outer);
    }
}
