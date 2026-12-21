//! `paw.api`: the rows that the kernel draws along the bottom of the
//! screen (`crate::bars`), and the frames of what moves (`crate::ticker`).
//! A frame of the live parts runs Lua only for the live parts that Lua
//! draws, for a view that Lua must ask, and for a frame that Lua asked for.

use std::rc::Rc;

use mlua::Lua;

use crate::bars::command::CommandRow;
use crate::bars::tabs::TabRowIn;
use crate::bars::status::{Bound, Line, Moving, Piece, Separators, StatusGlyphs, StatusRowIn, StatusTime};
use crate::bars::title::{TitleBar, TitleLayout};
use crate::bars::{self, Bar, CursorShown, Now};
use crate::model::Project;
use crate::session::clip_shown;
use crate::view_state::beat_of;
use crate::grid::{Grid, Highlights, KernelPart, Rect};
use crate::painter::{Levels, LiveOverlay, recording_style};
use crate::kernel::Reactor;
use crate::ticker::{Busy, Moves};

use super::calls::KernelCalls;
use super::typed::Data;
use super::{Entry, Shared, call_kernel};

use paw_engine::METER_FLOOR;

/// The longest time that a poke keeps the frames going.
const LONGEST_POKE_MS: f64 = 60_000.0;

/// The most frames that one call of `ui_ticks` draws.
const MOST_TICKS: u32 = 100_000;

/// The shortest time between two lines of progress that go to the
/// terminals (`paw.api.progress`): five a second at most.
const PROGRESS_EVERY: std::time::Duration = std::time::Duration::from_millis(200);

impl Shared {
    /// What the ticker reads of the kernel now.
    pub(crate) fn moves(&self) -> Moves {
        let (playing, _, counting, _) = self.session.borrow().playhead();
        let animating = self.surfaces.borrow().animating();
        Moves { shown: self.screen.attached.get() || self.screen.driven.get(), playing, busy: Busy { counting: counting > 0, animating } }
    }

    /// Whether the meter of a part is still lit: its held peak outlasts
    /// each other reading.
    pub(crate) fn meters_up(&self) -> bool {
        let session = self.session.borrow();
        session.doc.part_ids(&Default::default()).into_iter().any(|id| {
            let (left, right) = session.peak(id);
            left.max(right) >= METER_FLOOR
        })
    }

    /// Whether the song plays and a window whose playhead the kernel draws
    /// must scroll to follow it.
    fn playhead_left_behind(&self) -> bool {
        let (playing, position, ..) = self.session.borrow().playhead();
        playing
            && self.screen.grid.borrow().live_kernel_parts().any(|part| match part {
                KernelPart::Overlay(overlay) => matches!(&**overlay, LiveOverlay::Playhead(playhead) if playhead.left_behind(position)),
                KernelPart::Bar(_) => false,
            })
    }

    /// What moves by itself now.
    fn moving(&self) -> Moving {
        let session = self.session.borrow();
        let (playing, position, counting, take) = session.playhead();
        let (cpu, xruns, block) = session.engine_load();
        Moving { playing, position, counting, take, cpu, xruns, block }
    }

    /// What the cursor of the seat whose turn it is is on: its part, and
    /// the clip that the arrange window of the seat shows under it
    /// (`paw.cursor.clip`), also while a float is open. On a part open in
    /// place, only a block of its return row shows a clip. Its beat is the
    /// beat of the cursor of the piano roll while the roll has the keys of
    /// the seat, as the roll has a cursor of its own.
    fn cursor_shown(&self, project: &Project) -> CursorShown {
        let cursor = self.view_state.borrow().cursor();
        let beat = self.roll_cursor_tick().map_or(beat_of(cursor.tick), beat_of);
        let Some(part) = crate::keymap::part_of(cursor, project) else { return CursorShown { beat, ..CursorShown::default() } };
        let map = if self.view_state.borrow().open_rows().in_place.is_empty() {
            Rc::default()
        } else {
            let seat = self.view_state.borrow().seat();
            let window = self.keymap.borrow().seats.window(seat).unwrap_or_default();
            super::rows::row_map(self, window)
        };
        let clip = clip_shown(project, &map, part, beat).map(|(clip, _)| clip);
        CursorShown {
            part: project.part(part).map(|part| part.name.clone()),
            clip: clip.map(|clip| clip.name.clone()).filter(|name| !name.is_empty()),
            beat,
        }
    }

    /// The tick of the cursor of the piano roll whose window has the keys
    /// of the seat whose turn it is, or none in another view.
    fn roll_cursor_tick(&self) -> Option<i64> {
        let seat = self.view_state.borrow().seat();
        let keymap = self.keymap.borrow();
        let window = keymap.seats.window(seat).filter(|_| keymap.seats.in_roll(seat))?;
        let states = self.view_state.borrow();
        let roll = states.roll(window);
        roll.clip.map(|_| roll.tick)
    }

    /// The keys that wait for the seat whose turn it is, as the rows along
    /// the bottom show them: the kernel's own typing, else what Lua holds.
    pub(crate) fn keys_shown(&self) -> String {
        let seat = self.view_state.borrow().seat();
        match self.keymap.borrow().seats.typing(seat) {
            Some(typing) => typing.shown(),
            None => self.screen.bars.held.borrow().clone(),
        }
    }

    /// The values of now that the rows along the bottom read.
    fn now<'a>(&self, project: &'a Project) -> Now<'a> {
        Now { moving: self.moving(), song: project.tempo_map(), project, now_ms: self.clock.now().as_ms(), cursor: self.cursor_shown(project), keys: self.keys_shown() }
    }

    /// The status row as described, fitted to `width` with the values of now.
    fn status_now(&self, width: i32) -> Line {
        let session = self.session.borrow();
        let project = &session.doc.project;
        let now = self.now(project);
        now.status_line(&mut self.screen.bars.status.borrow_mut(), width)
    }

    /// The sections at the right end of the tab line, fitted to `width`
    /// with the values of now.
    fn tabs_right_now(&self, width: i32) -> Option<Line> {
        let mut tabs = self.screen.bars.tabs.borrow_mut();
        let right = tabs.right_mut()?;
        let session = self.session.borrow();
        let project = &session.doc.project;
        let now = self.now(project);
        Some(now.status_line(right, width))
    }

    /// Draw the row `bar` along `area` as a live part of the screen.
    pub(crate) fn draw_bar(&self, bar: Bar, area: Rect) {
        self.draw_kernel_part(KernelPart::Bar(bar), area);
    }

    /// Draw `part` along `area` as a live part of the screen, with the
    /// values of now. False when `area` has no cell on the screen: then the
    /// screen lists no live part for it.
    pub(crate) fn draw_kernel_part(&self, part: KernelPart, area: Rect) -> bool {
        let mut grid = self.screen.grid.borrow_mut();
        let Some(index) = grid.live_begin_kernel(area, part.clone()) else { return false };
        let highlights = self.screen.highlights.borrow();
        match part {
            KernelPart::Bar(Bar::Status) => bars::paint_status(&mut grid, &highlights, area, &self.status_now(area.w)),
            KernelPart::Bar(Bar::Tabs) => {
                let right = self.tabs_right_now(area.w);
                bars::paint_tabs(&mut grid, &highlights, area, &self.screen.bars.tabs.borrow(), right.as_ref());
            }
            KernelPart::Bar(Bar::Command) => {
                let command = self.screen.bars.command.borrow();
                bars::paint_command(&mut grid, &highlights, area, &command, &self.messages.borrow(), self.clock.now());
            }
            KernelPart::Overlay(overlay) => self.draw_overlay(&mut grid, &highlights, &overlay),
        }
        grid.live_end(index);
        true
    }

    /// The reading of the meter of `part` and its held peak, each as
    /// linear `(left, right)`.
    fn levels(&self, part: crate::model::Id) -> ((f32, f32), (f32, f32)) {
        let session = self.session.borrow();
        (session.meter(part), session.peak(part))
    }

    /// Draw `overlay` with the playhead and the meters of now.
    pub(crate) fn draw_overlay(&self, grid: &mut Grid, highlights: &Highlights, overlay: &LiveOverlay) {
        let styles = |name: &str| highlights.get(name);
        match overlay {
            LiveOverlay::Playhead(playhead) => {
                let (position, recording) = {
                    let session = self.session.borrow();
                    (session.playhead().1, session.transport.recording)
                };
                let red = |name: &str| highlights.get(recording_style(name));
                playhead.draw(grid, position, if recording { &red } else { &styles });
            }
            LiveOverlay::Meter(meter) => {
                let ((left, right), peak) = self.levels(meter.part);
                let (hold, _) = self.screen.holds.borrow_mut().read(meter.part, peak.0, peak.1, self.clock.now().as_ms());
                meter.draw(grid, Levels { left, right, hold }, &styles);
            }
            LiveOverlay::Strip(part) => {
                let ((left, right), peak) = self.levels(part.part);
                let (hold, clipped) = self.screen.holds.borrow_mut().read(part.part, peak.0, peak.1, self.clock.now().as_ms());
                part.draw(grid, crate::mixer::StripLevels { left, right, hold, clipped }, &styles);
            }
            LiveOverlay::Input(input) => {
                let level = self.session.borrow().input_level(input.channels);
                input.draw(grid, level, &styles);
            }
        }
    }
}

/// Ask Lua for the segments of the status row and of the tab line that it
/// gives again at an interval and that are due now (`paw._kernel.status`).
fn ask_status(lua: &Lua, shared: &Shared) -> mlua::Result<()> {
    let tabs_shown = shared.screen.grid.borrow().live_kernel_parts().any(|part| *part == KernelPart::Bar(Bar::Tabs));
    let due = shared.screen.bars.due(shared.clock.now(), tabs_shown);
    if due.is_empty() {
        return Ok(());
    }
    call_kernel(lua, shared, Entry::Status, due)
}

/// Draw the live parts of the frame drawn last again. The kernel draws
/// them alone when it draws each of them, no view must be asked, and Lua
/// did not ask for the frame (`lua_asked`). Else Lua draws the frame
/// (`paw._kernel.render_live`). False when the frame must be drawn whole:
/// also when a window that follows the playhead must scroll.
pub(crate) fn live_frame(lua: &Lua, shared: &Shared, lua_asked: bool) -> mlua::Result<bool> {
    ask_status(lua, shared)?;
    let by_kernel = !lua_asked && !shared.screen.bars.live_lua.get() && shared.screen.grid.borrow().live_all_kernel();
    if !by_kernel {
        return super::render_live(lua, shared);
    }
    if shared.playhead_left_behind() {
        return Ok(false);
    }
    bars_frame(shared);
    Ok(true)
}

/// Keep the frames of what moves going for `ms` milliseconds (1500 when
/// none), at most a minute: a meter shows the note that paw played.
pub(crate) fn poke(sh: &Shared, ms: Option<f64>) {
    let ms = ms.unwrap_or(crate::ticker::AFTER_STOP.as_secs_f64() * 1000.0);
    let ms = if ms.is_nan() { 0.0 } else { ms.clamp(0.0, LONGEST_POKE_MS) };
    let time = std::time::Duration::from_secs_f64(ms / 1000.0);
    let moves = sh.moves();
    sh.screen.ticker.borrow_mut().poke(time, moves, sh.clock.now());
}

/// Show `progress` on the terminals at once, inside a callback, at most
/// once in [`PROGRESS_EVERY`]. Each such frame counts as a frame of the
/// live parts, and the next frame of the loop is whole.
fn show_progress(shared: &Shared, progress: &bars::Progress) {
    let now = shared.clock.now();
    if shared.screen.progress_shown.get().is_some_and(|shown| now - shown < PROGRESS_EVERY) {
        return;
    }
    let Ok(mut desk) = shared.desk.try_borrow_mut() else { return };
    shared.screen.progress_shown.set(Some(now));
    let shown = desk.show_progress(progress, &shared.screen.highlights.borrow(), |line| shared.log(tracing::Level::WARN, line));
    let mut frames = shared.screen.frames.get();
    frames[1] += shown;
    shared.screen.frames.set(frames);
    shared.screen.dirty.set(true);
}

/// Draw the live parts that the kernel draws (the status row, the command
/// row, the playhead and the meters of a window that it painted) again
/// over the frame drawn last, with no call into Lua: the other live parts
/// stay as that frame left them. The frame while the Lua heap is
/// full ([`crate::lua_heap::LuaHeap::set_full`]) is drawn so.
pub(crate) fn bars_frame(shared: &Shared) {
    let parts = {
        let mut grid = shared.screen.grid.borrow_mut();
        grid.live_restore();
        grid.live_kernel_parts_before().unwrap_or_default()
    };
    for (part, area) in parts {
        shared.draw_kernel_part(part, area);
    }
    shared.screen.grid.borrow_mut().live_seal();
}

/// Draw the frame of a move of the cursor alone: the live parts come off,
/// the kernel draws again the window of the mixer that it kept
/// (`super::mixer::move_frame`), or else Lua draws again what of the
/// window with the keyboard shows the cursor (`paw._kernel.moved`), and
/// the kernel draws the live parts again over it, with no whole frame.
/// False when the frame must be drawn whole: Lua draws a live part, or
/// the view cannot draw the move alone.
pub(crate) fn move_frame(lua: &Lua, shared: &Shared) -> mlua::Result<bool> {
    let parts = {
        let mut grid = shared.screen.grid.borrow_mut();
        if !grid.strips.is_empty() || shared.screen.bars.live_lua.get() || !grid.live_all_kernel() {
            return Ok(false);
        }
        grid.live_restore();
        grid.live_kernel_parts_before().unwrap_or_default()
    };
    let drawn = match super::mixer::move_frame(shared) {
        Some(drawn) => Some(drawn),
        None => super::try_call_kernel(lua, shared, Entry::Moved, ())?,
    };
    if drawn != Some(true) {
        return Ok(false);
    }
    for (part, area) in parts {
        shared.draw_kernel_part(part, area);
    }
    shared.screen.grid.borrow_mut().live_seal();
    Ok(true)
}

functions! {
    /// Where the texts of a title bar `width` columns wide go
    /// (`paw.ui.titlebar`): the mark, the label, the name, the context and
    /// the state at the right end of `bar`, each cut to its room. The bar
    /// is filled with spaces in the group `plain` first.
    fn ui_titlebar(_, _sh, width: i32, bar: Data<TitleBar>) -> TitleLayout {
        Ok(TitleLayout { plain: bar.0.plain().to_owned(), pieces: crate::bars::title::layout(&bar.0, width) })
    }
    /// After a whole frame: whether the kernel may draw a move of the
    /// cursor alone in the window with the keys, which the frame showed
    /// alone (`paw.ui`). When false, the runtime draws the move
    /// (`paw._kernel.moved`).
    fn ui_moves(_, sh, kernel: bool) -> () {
        let mut kept = sh.screen.mixer_move.borrow_mut();
        match kept.as_mut() {
            Some(record) if kernel => record.allow(),
            _ => *kept = None,
        }
        Ok(())
    }
    /// Describe the status row that paw draws along the bottom: the
    /// segments of each side, as `paw.statusline` makes them. A segment
    /// with `bind` is a value that paw reads and formats in each frame. A
    /// segment with `every` and `id` is text that Lua gives again at that
    /// interval (`paw._kernel.status`, `paw.api.status_answer`).
    fn status_set(_, sh, row: Data<StatusRowIn>) -> () {
        sh.screen.bars.status.borrow_mut().set(row.0).map_err(mlua::Error::external)
    }
    /// A row described as for `status_set`, fitted to `width` with the
    /// values of now: each side as pieces, with the separators between
    /// them. The row that paw draws does not change.
    fn status_line(_, sh, row: Data<StatusRowIn>, width: i32) -> Line {
        let mut status = crate::bars::status::StatusRow::default();
        status.set(row.0).map_err(mlua::Error::external)?;
        let session = sh.session.borrow();
        let project = &session.doc.project;
        let now = sh.now(project);
        Ok(now.status_line(&mut status, width))
    }
    /// The pieces of the value `bind` now, as the status row shows it
    /// with `glyphs`, counted in the time `time` of a window.
    fn status_format(_, sh, bind: Data<Bound>, glyphs: Data<StatusGlyphs>, time: Option<Data<StatusTime>>) -> Vec<Piece> {
        let mut row = crate::bars::status::StatusRow::default();
        row.set(StatusRowIn {
            left: Vec::new(),
            right: Vec::new(),
            separators: Separators::default(),
            glyphs: glyphs.0,
            time: time.map(|t| t.0).unwrap_or_default(),
        })
        .map_err(mlua::Error::external)?;
        let session = sh.session.borrow();
        let project = &session.doc.project;
        let now = sh.now(project);
        Ok(now.format(&mut row, &bind.0))
    }
    /// The new text of the segment `id` of the status row, which paw asked
    /// for (`paw._kernel.status`).
    fn status_answer(_, sh, id: u32, pieces: Data<Vec<Piece>>) -> () {
        let now = sh.clock.now();
        if let Some(right) = sh.screen.bars.tabs.borrow_mut().right_mut() {
            right.answer(id, pieces.0.clone(), now);
        }
        sh.screen.bars.status.borrow_mut().answer(id, pieces.0, now);
        Ok(())
    }
    /// The keys that wait in Lua and not in the kernel, as the rows along
    /// the bottom show them (`paw.keymap.held`). Lua gives them when it
    /// describes a row, before the kernel draws it.
    fn keys_held(_, sh, keys: String) -> () {
        *sh.screen.bars.held.borrow_mut() = keys;
        Ok(())
    }
    /// Describe the command row while no prompt is on it: the keys that
    /// wait, the key bar, the topic of help and how to see the messages.
    /// paw draws it with the message of now.
    fn cmdrow_set(_, sh, row: Data<CommandRow>) -> () {
        *sh.screen.bars.command.borrow_mut() = row.0;
        Ok(())
    }
    /// Describe the tab line that paw draws along the top of the screen of
    /// the seat whose turn it is: the label of each tab, the number of the
    /// current one, the mark before its label, and the sections at its
    /// right end as for `status_set`.
    fn tabrow_set(_, sh, row: Data<TabRowIn>) -> () {
        sh.screen.bars.tabs.borrow_mut().set(row.0).map_err(mlua::Error::external)
    }
    /// Draw the row `bar` along a row of the screen as a live part, as a
    /// window of `paw.api.ui_compose` with `bar` is drawn.
    fn ui_draw_bar(_, sh, bar: Data<Bar>, x: i32, y: i32, w: i32) -> () {
        sh.draw_bar(bar.0, Rect { x, y, w, h: 1 });
        Ok(())
    }
    /// While the live parts are drawn again: draw the live part `index`
    /// again, a part that paw draws itself (a row along the bottom, the
    /// playhead or a meter of a window that paw painted).
    fn grid_live_kernel(_, sh, index: usize) -> () {
        let part = sh.screen.grid.borrow().live_kernel_before(index.wrapping_sub(1));
        if let Some((part, area)) = part {
            sh.draw_kernel_part(part, area);
        }
        Ok(())
    }
    /// Whether each frame of the live parts must ask Lua: a view on the
    /// screen draws what moves outside its live parts, or must be asked
    /// whether it moves. paw draws a frame of the live parts with no Lua
    /// only when this is false.
    fn ui_live_lua(_, sh, ask: bool) -> () {
        sh.screen.bars.live_lua.set(ask);
        Ok(())
    }
    /// Show `text` on the status row at once, while a callback that takes
    /// long runs, such as the writer of a file. `share` is how much of the
    /// work is done, from 0 to 1, shown as a percent, or nil when it is
    /// not known. paw draws no other frame until the callback returns, and
    /// then the line goes away. Called often, it shows the line five times
    /// a second at most.
    fn progress(_, sh, text: String, share: Option<f64>) -> () {
        show_progress(&sh, &bars::Progress { text, share });
        Ok(())
    }
    /// Keep the frames of what moves going for `ms` milliseconds (1500 when
    /// not given, a minute at most), for example after paw plays a note.
    fn ui_poke(_, sh, ms: Option<f64>) -> () {
        poke(&sh, ms);
        Ok(())
    }
    /// A part listens to its audio input (armed or monitored), or the last
    /// one stopped: the frames of what moves go on while one does.
    fn ui_listening(_, sh, listening: bool) -> () {
        let moves = sh.moves();
        sh.screen.ticker.borrow_mut().listen(listening, moves, sh.clock.now());
        Ok(())
    }
    /// True while something moves by itself: the song plays, a part listens
    /// to its input, or a moment after activity.
    fn ui_active(_, sh) -> bool {
        let moves = sh.moves();
        Ok(sh.screen.ticker.borrow().active(moves, sh.clock.now()))
    }
    /// At most `fps` frames a second of what moves (`paw.opt.fps`).
    fn ui_fps(_, sh, fps: f64) -> () {
        sh.screen.ticker.borrow_mut().set_fps(fps);
        Ok(())
    }
    /// The milliseconds at least between two frames of what moves.
    fn ui_frame_ms(_, sh) -> f64 {
        Ok(sh.screen.ticker.borrow().frame().as_secs_f64() * 1000.0)
    }
    /// Draw `count` frames of what moves as a terminal that shows the screen
    /// gets them, for tests: first the frame that waits is drawn whole and
    /// not counted. Then the manual clock moves to each frame that the
    /// ticker asks for, with the turns of that time, and the frame is drawn
    /// as the program draws it, also with no terminal. The frames end early
    /// when nothing moves any more (`paw.api.ui_frames` counts them). Gives
    /// the calls into the runtime and the change events of those turns and
    /// frames. An error for more than 100000 frames, and inside a turn.
    fn ui_ticks(lua, sh, count: u32) -> KernelCalls {
        if sh.turning.get() {
            return Err(mlua::Error::runtime("ui_ticks draws frames between turns, not inside a turn"));
        }
        if count > MOST_TICKS {
            return Err(mlua::Error::runtime(format!("ui_ticks draws {MOST_TICKS} frames at most at a time, not {count}")));
        }
        if !sh.clock.is_manual() {
            return Err(mlua::Error::runtime("ui_ticks moves the manual clock: start paw with --clock manual"));
        }
        let reactor = Reactor::new(&sh, lua);
        sh.screen.driven.set(true);
        reactor.whole_frame();
        let before = sh.kernel_calls();
        reactor.tick_frames(count);
        sh.screen.driven.set(false);
        Ok(sh.kernel_calls().since(before))
    }
}
