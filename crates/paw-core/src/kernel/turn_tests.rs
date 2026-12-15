//! The order of a turn (docs/reference/the-order-of-a-turn.md) is the
//! same through `Kernel::run` and through `paw.api.step`: both take the
//! one turn of the reactor. And the wait between two turns: a quiet
//! kernel sleeps with no limit, and a missed wake is counted.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use mlua::Lua;
use paw_engine::backend::{BackendChoice, BackendOptions};
use paw_engine::Registry;
use paw_proto::dirs::Dirs;

use super::reactor::Reactor;
use super::{Frontend, InputEvent, Kernel, KernelMsg, KernelOpts};
use crate::api;
use crate::clock::{Agenda, Clock};
use crate::doorbell::Woken;
use crate::grid::Grid;

/// What the kernel did, in the order it did it.
type Log = Rc<RefCell<Vec<String>>>;

/// A frontend that notes each frame it is shown.
struct Recording(Log);

impl Frontend for Recording {
    fn present(&mut self, _: &Grid, _: Option<(u16, u16)>) -> anyhow::Result<()> {
        self.0.borrow_mut().push("frame".into());
        Ok(())
    }
}

/// The kernel's hooks in Lua, each of which notes that it ran. A key asks
/// for a frame, as the runtime's does, except `<Nop>`, which asks for none.
const HOOKS: &str = r#"
paw = { api = require("paw.api") }
paw._kernel = {
  seat = function() end,
  key = function(key) note("key " .. key); if key ~= "<Nop>" then paw.api.ui_redraw() end end,
  timer = function(fn) note("timer"); fn() end,
  close_turn = function() note("close the turn") end,
  heap_full = function() note("the heap is full") end,
  paste = function() note("paste") end,
  cmdline_paste = function() note("paste into the command line") end,
  rpc = function() note("request") end,
  render = function() note("draw") end,
  exit = function() end,
}
"#;

/// The options of a kernel on the null backend and the manual clock, in
/// the scratch home `home`.
pub(super) fn scratch_opts(home: &tempfile::TempDir) -> KernelOpts {
    let at = |name: &str| Some(home.path().join(name));
    KernelOpts {
        backend: BackendOptions { backend: BackendChoice::Null, ..Default::default() },
        registry: Registry::with_builtins(),
        config_dir: home.path().join("config"),
        runtime_dir: None,
        home: None,
        dirs: Dirs { config: at("config"), data: at("data"), state: at("state"), cache: at("cache"), runtime: at("run") },
        clean: true,
        scripted: true,
        terminal: false,
        argv: Vec::new(),
        clock: Clock::manual(),
        free_pages: || {},
        threads: crate::Threads::FIXED,
        program: None,
    }
}

/// A kernel with the hooks of the tests, its home folder and its log.
fn fresh() -> (tempfile::TempDir, Log, Kernel) {
    let home = tempfile::tempdir().unwrap();
    let log = Log::default();
    let kernel = kernel(&home, &log);
    (home, log, kernel)
}

/// A kernel of [`scratch_opts`], with the hooks of [`HOOKS`] and a
/// [`Recording`] frontend.
fn kernel(home: &tempfile::TempDir, log: &Log) -> Kernel {
    let mut kernel = Kernel::new(scratch_opts(home)).unwrap();
    let lua = Lua::new();
    api::install(&lua, &kernel.shared).unwrap();
    let noted = log.clone();
    let note = lua.create_function(move |_, what: String| {
        noted.borrow_mut().push(what);
        Ok(())
    });
    lua.globals().set("note", note.unwrap()).unwrap();
    lua.load(HOOKS).exec().unwrap();
    kernel.lua = lua;
    kernel.attach(Box::new(Recording(log.clone())), 80, 24);
    kernel
}

/// A key and a timer due now: the work of one turn.
fn key_and_timer(kernel: &Kernel, then: &str) {
    kernel.sender().send(KernelMsg::Input(InputEvent::Key("a".into()))).unwrap();
    let timer = format!("paw.api.timer_start(0, false, function() {then} end)");
    kernel.lua.load(timer).exec().unwrap();
}

/// The steps of one turn, as the hooks note them.
const ONE_TURN: [&str; 3] = ["key a", "timer", "close the turn"];

#[test]
fn a_turn_through_run_and_through_api_step_runs_the_same_steps_in_the_same_order() {
    let (_home, log, mut run) = fresh();
    // The timer starts one more at the same instant, which quits: the loop
    // takes a second turn and stops.
    key_and_timer(&run, "paw.api.timer_start(0, false, function() paw.api.quit(0) end)");
    assert_eq!(run.run().unwrap(), 0);
    let through_run = log.take();
    assert_eq!(
        through_run,
        ["draw", "frame", ONE_TURN[0], ONE_TURN[1], ONE_TURN[2], "draw", "frame", "timer", "close the turn"],
        "the first frame, the turn, the frame it asked for, and the turn that quits"
    );

    let (_home, log, step) = fresh();
    key_and_timer(&step, "");
    step.lua.load("paw.api.step()").exec().unwrap();
    assert_eq!(log.take(), ONE_TURN, "api.step takes the same turn, and draws nothing");
}

#[test]
fn a_settled_kernel_with_no_work_sleeps_until_a_message_or_a_ring() {
    let (_home, _log, kernel) = fresh();
    let quiet: bool = kernel
        .lua
        .load("local p = paw.api.settle(); return p.quiet and not p.ready and p.next_ms == nil and next(p.in_flight) == nil")
        .eval()
        .unwrap();
    assert!(quiet, "settle leaves nothing ready, in flight or due");
    let now = kernel.shared.clock.now();
    let agenda = kernel.reactor().agenda(now);
    assert_eq!(Reactor::sleep_for(&agenda, now), (None, false), "no timeout");
}

#[test]
fn the_wait_is_until_the_next_due_time_a_tick_or_the_safety_tick_whichever_is_first() {
    let now = crate::clock::ScheduleTime::ZERO;
    let at = |ms| now + Duration::from_millis(ms);
    let in_flight = Agenda { in_flight: 1, ..Agenda::default() };
    assert_eq!(Reactor::sleep_for(&in_flight, now), (Some(Duration::from_millis(250)), true), "work in flight");
    let ticking = Agenda { tick: Some(Duration::from_millis(16)), ..in_flight };
    assert_eq!(Reactor::sleep_for(&ticking, now), (Some(Duration::from_millis(16)), false), "a part that asks for a tick");
    let due = Agenda { next_due: Some(at(40)), ..Agenda::default() };
    assert_eq!(Reactor::sleep_for(&due, now), (Some(Duration::from_millis(40)), false), "a due time");
    let ready = Agenda { ready: true, ..due };
    assert_eq!(Reactor::sleep_for(&ready, now), (Some(Duration::ZERO), false), "work ready now");
}

#[test]
fn an_idle_timer_that_is_due_is_not_work_that_settle_waits_for() {
    let (_home, log, kernel) = fresh();
    let (ready, quiet, next_ms): (bool, bool, f64) = kernel
        .lua
        .load("paw.api.timer_start(0, false, function() end, true); local p = paw.api.pending(); return p.ready, p.quiet, p.next_ms")
        .eval()
        .unwrap();
    assert_eq!((ready, quiet, next_ms), (false, true, 0.0), "due now, and not ready");
    kernel.lua.load("paw.api.settle()").exec().unwrap();
    assert_eq!(log.take(), ["timer", "close the turn"], "the turn of the settle fires it");
}

#[test]
fn a_timer_that_a_full_lua_heap_held_back_is_work_for_the_turn_after_the_heap_is_under_its_cap_and_runs_in_it() {
    let (_home, log, kernel) = fresh();
    let heap = crate::lua_heap::install(&kernel.lua).unwrap();
    heap.set_cap(Some(16 << 20));
    let full = r#"
keep = string.rep("x", 17 * 1024 * 1024)
paw.api.timer_start(0, false, function() note("ran") end)
paw.api.step()
"#;
    kernel.lua.load(full).exec().unwrap();
    assert_eq!(log.take(), ["the heap is full"], "the full heap held the timer and the end of the turn back");
    assert!(!kernel.reactor().agenda(kernel.shared.clock.now()).ready, "the held timer waits while the heap is full");
    kernel.lua.load("keep = nil collectgarbage()").exec().unwrap();
    assert!(kernel.reactor().agenda(kernel.shared.clock.now()).ready, "the held timer is work for the next turn");
    kernel.lua.load("paw.api.step()").exec().unwrap();
    assert_eq!(log.take(), ["timer", "ran", "close the turn"], "and runs in it");
}

#[test]
fn a_full_lua_heap_takes_a_paste_only_into_the_command_line_and_refuses_a_request_with_its_reason() {
    let (_home, log, kernel) = fresh();
    let heap = crate::lua_heap::install(&kernel.lua).unwrap();
    heap.set_cap(Some(16 << 20));
    let paste = |to_cmdline: bool| {
        kernel.lua.load(format!("paw.api.keys_to_cmdline({to_cmdline})")).exec().unwrap();
        kernel.sender().send(KernelMsg::Input(InputEvent::Paste("a".into()))).unwrap();
        kernel.lua.load("paw.api.step()").exec().unwrap();
        log.take()
    };
    assert_eq!(paste(true), ["paste", "close the turn"], "under the cap a paste is a paste");
    kernel.lua.load(r#"keep = string.rep("x", 17 * 1024 * 1024)"#).exec().unwrap();
    assert_eq!(paste(true), ["the heap is full", "paste into the command line"], "a full heap takes a paste into the command line");
    assert_eq!(paste(false), Vec::<String>::new(), "and refuses one outside it");
    let (reply, answer) = tokio::sync::oneshot::channel();
    let params = serde_json::Value::Null;
    kernel.sender().send(KernelMsg::Rpc { client: 0, method: "eval".into(), params, reply }).unwrap();
    kernel.lua.load("paw.api.step()").exec().unwrap();
    assert_eq!(log.take(), Vec::<String>::new(), "the request runs no Lua");
    assert_eq!(answer.blocking_recv().unwrap(), Err(api::REFUSED_REQUEST.to_string()), "and its answer says why");
}

fn counted(kernel: &Kernel) -> u64 {
    kernel.lua.load("return paw.api.pending().missed_wakes").eval().unwrap()
}

#[test]
fn midi_that_came_in_waits_on_the_channel_until_a_turn_hears_it() {
    let (_home, _log, kernel) = fresh();
    let note = paw_types::EventKind::NoteOn { key: 60, vel: 1.0, ch: 0, attr: Default::default() };
    kernel.sender().send(KernelMsg::Midi(7, note)).unwrap();
    let waiting: u32 = kernel.lua.load("return paw.api.pending().midi").eval().unwrap();
    assert_eq!(waiting, 1, "the message waits");
    let ready = kernel.reactor().agenda(kernel.shared.clock.now()).ready;
    assert!(ready, "and is work for the next turn");
    kernel.lua.load("paw.api.step()").exec().unwrap();
    let waiting: u32 = kernel.lua.load("return paw.api.pending().midi").eval().unwrap();
    assert_eq!(waiting, 0, "the turn heard it");
}

#[test]
fn the_end_of_a_job_found_a_turn_before_its_ring_is_no_missed_wake_even_when_the_ring_lags_a_turn() {
    let (_home, _log, kernel) = fresh();
    let reactor = kernel.reactor();
    let (release, wait) = std::sync::mpsc::channel::<()>();
    let jobs = kernel.shared.session.borrow().jobs().clone();
    let job = jobs.beside(Woken::RENDER, "test", move || wait.recv()).unwrap();

    kernel.shared.looked_on_a_tick.set(true);
    reactor.note_missed_wakes(Woken::empty(), Woken::RENDER);
    reactor.note_missed_wakes(Woken::MESSAGES, Woken::empty());
    assert_eq!(counted(&kernel), 0, "the job did not ring yet: its ring comes");

    release.send(()).unwrap();
    kernel.shared.waiter.wait(None).unwrap();
    assert!(job.wait().is_some());
    let woken = kernel.shared.waiter.doorbell().take();
    reactor.note_missed_wakes(woken, Woken::empty());
    assert_eq!(counted(&kernel), 0);
    assert!(kernel.shared.missed.get().is_empty());
}

/// The bell of the watched folders is the descriptor: the wait turns its
/// readiness into the bit. A change that comes after a wait ended on the
/// safety tick, and that the turn reads before the next wait, never sets
/// the bit, and no wake was missed.
#[test]
fn a_folder_change_that_the_turn_reads_before_a_wait_is_no_missed_wake() {
    let (home, _log, kernel) = fresh();
    let reactor = kernel.reactor();
    let turn = || {
        let _ = reactor.turn(kernel.shared.clock.now());
    };
    let dir = home.path().join("song");
    kernel.shared.session.borrow_mut().project_save_folder(&dir, None).unwrap();
    turn();

    kernel.shared.looked_on_a_tick.set(true);
    std::fs::write(dir.join("notes.txt"), "a change after the wait").unwrap();
    turn();
    turn();

    assert_eq!(counted(&kernel), 0, "the turn read the change itself");
}

#[test]
fn keys_typed_with_no_terminal_count_only_the_frames_that_they_ask_for() {
    let (_home, log, kernel) = fresh();
    kernel.shared.desk.borrow_mut().frontends.clear();
    kernel.shared.screen.dirty.set(true);
    let (keys, frames): (u64, u64) = kernel
        .lua
        .load(r#"local calls = paw.api.input_keys({ "a", "<Nop>" }); return calls.key, calls.render"#)
        .eval()
        .unwrap();
    assert_eq!(
        log.take(),
        ["close the turn", "draw", "key a", "close the turn", "draw", "key <Nop>", "close the turn"],
        "the turn of the caller ends, then the frame that waits, then a turn for each key and the frame that each asks for, with no terminal to show it"
    );
    assert_eq!((keys, frames), (2, 1), "the frame that waited is not the frame of a key");
}

/// One turn for the check of missed wakes: whether the safety tick looked
/// before it, the bells that rang, the news found, and the count of
/// missed wakes after it (`None`: no part of the rule).
type Turn = (bool, Woken, Woken, Option<u64>);

/// Each row is a series of turns: the count of missed wakes after each,
/// and the kinds still missed at the end. News of a kind that no ring
/// takes after the safety tick is a suspect, and a miss when the next turn
/// takes no ring of its kind either.
#[test]
fn each_series_of_turns_counts_its_missed_wakes() {
    let none = Woken::empty();
    let cases: Vec<(&str, Vec<Turn>, Woken)> = vec![
        ("a ring with its news", vec![(true, Woken::BAKES, Woken::BAKES, Some(0))], none),
        ("news that rings no bell", vec![(true, none, Woken::PLUGINS, None), (false, none, none, Some(0))], none),
        (
            "a bake that ended with no ring is a suspect, then a miss, judged once",
            vec![(true, none, Woken::BAKES, Some(0)), (false, none, none, Some(1)), (false, none, none, Some(1))],
            Woken::BAKES,
        ),
        ("news found with no tick before the turn is no miss", vec![(false, none, Woken::BAKES, None), (false, none, none, Some(0))], none),
        ("a ring that comes after the flag and the safety tick", vec![(true, none, Woken::RENDER, Some(0)), (false, Woken::RENDER, none, Some(0))], none),
        ("a ring of another kind does not clear a suspect", vec![(true, none, Woken::RENDER, None), (false, Woken::BAKES, none, Some(1))], Woken::RENDER),
    ];
    let (_home, _log, kernel) = fresh();
    let reactor = kernel.reactor();
    for (what, turns, missed) in cases {
        kernel.shared.suspected.set(Woken::empty());
        kernel.shared.missed.set(Woken::empty());
        kernel.shared.missed_wakes.set(0);
        for (at, (tick, woken, news, want)) in turns.into_iter().enumerate() {
            kernel.shared.looked_on_a_tick.set(tick);
            reactor.note_missed_wakes(woken, news);
            if let Some(want) = want {
                assert_eq!(counted(&kernel), want, "{what}: turn {at}");
            }
        }
        assert_eq!(kernel.shared.missed.get(), missed, "{what}");
    }
}

/// A frontend that notes the text of the last row of each frame it is
/// shown, as `<client>: <text>`.
struct LastRow(crate::rpc::ClientId, Log);

impl Frontend for LastRow {
    fn present(&mut self, grid: &Grid, _: Option<(u16, u16)>) -> anyhow::Result<()> {
        let width = usize::from(grid.width);
        let last = grid.cells.chunks(width.max(1)).last().unwrap_or_default();
        let text: String = last.iter().map(|cell| cell.ch).filter(|ch| *ch != '\0').collect();
        self.1.borrow_mut().push(format!("{}: {}", self.0, text.trim()));
        Ok(())
    }
}

/// The hooks of a runtime whose whole frame is the command row: each seat
/// describes it with its own key, and draws no view that must be asked.
const SEAT_ROWS: &str = r#"
paw = { api = require("paw.api") }
local seat = 0
paw._kernel = {
  seat = function(s) seat = s end,
  close_turn = function() end,
  timer = function(fn) fn() end,
  render = function()
    paw.api.cmdrow_set({ keybar = true, keys = { { "k", "seat" .. seat } }, messages = ":messages", dot = ".", ellipsis = "~" })
    paw.api.ui_draw_bar("command", 0, 23, 80)
    paw.api.ui_live_lua(false)
  end,
  exit = function() end,
}
"#;

#[test]
fn a_frame_of_the_live_parts_draws_the_rows_of_each_terminal_from_its_own_seat() {
    let home = tempfile::tempdir().unwrap();
    let log = Log::default();
    let mut kernel = Kernel::new(scratch_opts(&home)).unwrap();
    let lua = Lua::new();
    api::install(&lua, &kernel.shared).unwrap();
    lua.load(SEAT_ROWS).exec().unwrap();
    kernel.lua = lua;
    kernel.attach(Box::new(LastRow(0, log.clone())), 80, 24);
    kernel.shared.desk.borrow_mut().frontends.push((1, Box::new(LastRow(1, log.clone()))));
    kernel.lua.load("paw.api.ui_poke(1000); paw.api.ui_ticks(1)").exec().unwrap();
    assert_eq!(log.take(), ["0: k seat0", "1: k seat1"], "the whole frame of each terminal, with the keys of its seat");
    assert_eq!(
        kernel.shared.screen.frames.get(),
        [2, 0, 2, 0],
        "then a frame of the live parts of each terminal, which changed no cell of its row"
    );
}

/// The hooks of a runtime whose whole frame is the command row, with the
/// keys that wait: each seat enters as in the runtime, so the kernel draws
/// the row from the keys of the seat that it draws.
const SEAT_KEYS: &str = r#"
paw = { api = require("paw.api") }
paw._kernel = {
  seat = function(s) paw.api.ui_seat(s) end,
  close_turn = function() end,
  timer = function(fn) fn() end,
  render = function()
    paw.api.status_set({
      left = { { rank = 1, section = "a", bind = { value = "keys" } } },
      right = {},
      separators = { section = " ", component = " ", style = "StatusLine" },
      glyphs = { rec = "r", play = "p", stop = "s", eighths = { "1", "2", "3", "4", "5", "6", "7", "8" }, ellipsis = "~" },
    })
    paw.api.ui_draw_bar("status", 0, 23, 80)
    paw.api.ui_live_lua(false)
  end,
  exit = function() end,
}
"#;

fn counting(count: u32) -> crate::keymap::Typing {
    crate::keymap::Typing::counting(count)
}

#[test]
fn each_terminal_shows_the_keys_that_wait_in_its_own_seat() {
    let home = tempfile::tempdir().unwrap();
    let log = Log::default();
    let mut kernel = Kernel::new(scratch_opts(&home)).unwrap();
    let lua = Lua::new();
    api::install(&lua, &kernel.shared).unwrap();
    lua.load(SEAT_KEYS).exec().unwrap();
    kernel.lua = lua;
    kernel.attach(Box::new(LastRow(0, log.clone())), 80, 24);
    kernel.shared.desk.borrow_mut().frontends.push((1, Box::new(LastRow(1, log.clone()))));
    kernel.shared.keymap.borrow_mut().seats.set_typing(0, counting(3));
    kernel.shared.keymap.borrow_mut().seats.set_typing(1, counting(2));
    kernel.lua.load("paw.api.ui_poke(1000); paw.api.ui_ticks(1)").exec().unwrap();
    assert_eq!(log.take(), ["0: 3", "1: 2"], "the status row of each seat shows its own keys");
    kernel.shared.keymap.borrow_mut().seats.set_typing(1, crate::keymap::Typing::default());
    kernel.lua.load("paw.api.ui_poke(1000); paw.api.ui_ticks(1)").exec().unwrap();
    assert_eq!(log.take(), ["0: 3", "1: "], "a seat that waits on nothing shows no keys");
}

#[test]
fn the_keys_that_wait_in_the_kernel_win_over_the_keys_that_lua_holds() {
    let home = tempfile::tempdir().unwrap();
    let kernel = Kernel::new(scratch_opts(&home)).unwrap();
    kernel.shared.screen.bars.held.replace("g".to_owned());
    assert_eq!(kernel.shared.keys_shown(), "g", "only Lua holds keys");
    kernel.shared.keymap.borrow_mut().seats.set_typing(0, counting(2));
    assert_eq!(kernel.shared.keys_shown(), "2", "the kernel holds keys too");
}

/// An edit that no Lua made (as the engine or a MIDI input makes one)
/// leaves change events for the listeners: the end of its turn calls Lua,
/// and a turn with no work calls none.
#[test]
fn an_edit_that_no_lua_made_calls_the_end_of_its_turn_in_lua() {
    let (_home, log, kernel) = fresh();
    kernel.lua.load("paw.api.turn_heap(0, 2 ^ 52)").exec().unwrap();
    let _ = kernel.reactor().turn(kernel.shared.clock.now());
    log.take();
    let _ = kernel.reactor().turn(kernel.shared.clock.now());
    let quiet = log.take();
    kernel.shared.session.borrow_mut().doc.part_add(crate::session::PartOpts::default()).unwrap();
    let _ = kernel.reactor().turn(kernel.shared.clock.now());
    assert_eq!((quiet, log.take()), (Vec::<String>::new(), vec!["close the turn".to_owned()]), "no work, then the change events of the edit");
}

/// An xrun while nothing else happens: the audio thread only counts it,
/// and the next turn asks for a frame, so the status line and a
/// connection that watches the state get the count with no timer.
#[test]
fn an_xrun_asks_for_a_frame_and_the_end_of_its_turn_in_lua_for_a_connection_that_watches() {
    let home = tempfile::tempdir().unwrap();
    let log = Log::default();
    let kernel = kernel(&home, &log);
    kernel.lua.load("paw.api.turn_heap(0, 2 ^ 52); paw.api.turn_on_redraw('frontend.state', true)").exec().unwrap();
    let _ = kernel.reactor().turn(kernel.shared.clock.now());
    log.take();
    let redraws = kernel.shared.screen.redraws.get();
    let _ = kernel.reactor().turn(kernel.shared.clock.now());
    let quiet = (log.take(), kernel.shared.screen.redraws.get() - redraws);
    kernel.shared.session.borrow().count_xrun();
    let _ = kernel.reactor().turn(kernel.shared.clock.now());
    assert_eq!(quiet, (Vec::<String>::new(), 0), "no work and no frame before the xrun");
    assert_eq!(kernel.shared.screen.redraws.get() - redraws, 1, "the xrun asks for one frame");
    assert_eq!(log.take(), ["close the turn"], "and the state goes to the connection in the same turn");
}

/// Lua takes what the commands of the kernel left in a seat when the
/// kernel leaves that seat (`paw.seats.on_leave`): the end of the turn in
/// the next seat has work in Lua, as it has for what is left in its own.
#[test]
fn what_the_kernel_left_in_the_seat_that_it_leaves_is_work_for_the_end_of_the_turn() {
    let (_home, log, kernel) = fresh();
    kernel
        .lua
        .load("paw.api.turn_heap(0, 2 ^ 52); paw._kernel.seat = function(s) paw.api.keymap_done_take(); paw.api.ui_seat(s) end")
        .exec()
        .unwrap();
    let reactor = kernel.reactor();
    reactor.enter(1);
    reactor.end_turn();
    log.take();
    kernel.shared.keymap.borrow_mut().seats.done(1, crate::keymap::Done::default());
    reactor.enter(0);
    reactor.end_turn();
    assert_eq!(log.take(), ["close the turn"], "the seat that was left had a command of the kernel to take");
}
