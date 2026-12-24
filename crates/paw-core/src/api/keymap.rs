//! `paw.api`: the keymap of the kernel (`crate::keymap`). `paw.keymap`
//! writes each binding here and finds the binding of typed keys here. The
//! kernel takes a key with no call into Lua when Lua said that it can
//! (`keymap_native`), and runs the built-in actions (`action_run`).

use std::collections::HashMap;
use std::rc::Rc;

use schemars::JsonSchema;
use serde::Serialize;

use crate::keymap::{
    Action, Binding, BindingId, Change, CursorPlace, Done, Edit, HeadScope, Level, MixerMotion, Mode, Native, Operator, Origin, Over, Region, RegionKind, Repeat,
    RowAt, Said, Target, Typing, part_of, set_part, settle,
};
use crate::model::Id;
use crate::rows::RowMap;
use crate::view_state::{AutoName, AutoPlace, Cursor, GrowShape, SelectionPlace, ViewCursor, VisualAt, WindowId, beat_of};

use super::Shared;
use super::arrange::{Acting, on_time};
use super::typed::{Data, Many};

/// The arrange view of a seat as the keys of the kernel read it: what Lua
/// alone knows of it, and the row map of its window.
#[derive(Clone)]
pub(crate) struct Shape {
    pub native: Native,
    pub map: Rc<RowMap>,
    /// The master after the last row: the `master` of the map in the
    /// arrange view, and the master strip, which the mixer always draws.
    master: Option<Id>,
}

impl Shape {
    /// The shape of the view that `native` describes, with the row map of
    /// its window. None outside normal mode while the kernel takes only the
    /// motions there (`RowMap::moves_only`): visual mode runs in Lua.
    fn of(sh: &Shared, native: Native) -> Option<Self> {
        if native.roll.is_some() {
            return None;
        }
        let map = super::rows::row_map(sh, native.window);
        let normal = sh.view_state.borrow().mode() == Mode::Normal;
        let master = if native.mixer.is_some() { Some(sh.session.borrow().doc.project.master.id()) } else { map.master };
        (normal || !map.moves_only()).then_some(Self { native, map, master })
    }

    /// The rows that a motion moves over: the lane rows count for a move
    /// of its own in normal mode, and a closed block is one row for a
    /// move of its own. The master is a row only for a move of its own in
    /// normal mode: in visual mode and after an operator only parts count.
    fn over(&self, lanes: bool, stops: bool) -> Over<'_> {
        Over { map: &self.map, lanes, stops, master: self.master.filter(|_| lanes) }
    }
}

/// The shape of the arrange view of `seat`, when Lua said that the kernel
/// can take its keys.
pub(crate) fn shape(sh: &Shared, seat: crate::view_state::SeatId) -> Option<Shape> {
    let native = sh.keymap.borrow().seats.native(seat).cloned()?;
    Shape::of(sh, native)
}

/// The row of the arrange view that the cursor of `seat` is on, when the
/// kernel takes the keys of the seat there: the scope of its keys comes
/// first in the lookup of the next key.
pub(crate) fn row_at(sh: &Shared, seat: crate::view_state::SeatId) -> Option<RowAt> {
    let window = sh.keymap.borrow().seats.native(seat).filter(|native| native.roll.is_none() && native.mixer.is_none())?.window;
    let map = super::rows::row_map(sh, window);
    let cursor = sh.view_state.borrow().cursor();
    Some(RowAt::of_cursor(cursor, &map, &sh.session.borrow().doc.project))
}

/// Where the built-in action `action`, run `count` times in the view
/// `shape`, puts the cursor of the seat whose turn it is: the place before
/// it, on the part that the cursor shows, and the place after it. None
/// when the cursor is on no row of the view.
fn plan(sh: &Shared, action: Action, count: Option<u32>, shape: &Shape) -> Option<(Cursor, Cursor)> {
    let (before, lanes) = {
        let states = sh.view_state.borrow();
        (states.cursor(), states.mode() == Mode::Normal)
    };
    let session = sh.session.borrow();
    let project = &session.doc.project;
    let moved = action.run(count, before, shape.over(lanes, true), project)?;
    Some((Cursor { part: part_of(before, project), ..before }, moved.cursor))
}

/// Scroll the window of the view `shape` `bars` bars later, from the
/// length of the bar at its left edge, and no earlier than beat 0
/// (`view:scroll_by` of the arrange view). Gives false when the window
/// counts in a time of its own, or the view has no scroll.
fn scroll(sh: &Shared, shape: &Shape, bars: f64) -> bool {
    let Some(origin) = shape.map.time.bars_origin(&sh.session.borrow().doc.project) else { return false };
    let native = &shape.native;
    let mut states = sh.view_state.borrow_mut();
    let Some(view) = states.view_named(&native.view) else { return false };
    let left = states.scroll(native.window, view).left;
    let bar = sh.session.borrow().doc.project.tempo_map().bar_length(left + origin);
    states.set_scroll(native.window, view, Some((left + bars * bar).max(0.0)), None);
    true
}

/// The arrange view `shape`, with the cursor `cursor`, as visual mode
/// needs it: the cursor is at the row of its part (the first row when its
/// part is on no row, as `grid.get` gives it) and at its beat.
fn visual_at<'a>(sh: &Shared, shape: &'a Shape, cursor: Cursor) -> VisualAt<'a> {
    let session = sh.session.borrow();
    let project = &session.doc.project;
    let row = row_of(cursor, &shape.map, project).unwrap_or(1);
    VisualAt {
        place: SelectionPlace::Window(shape.native.window),
        cursor: ViewCursor { view: &shape.native.view, row: f64::from(row), col: beat_of(cursor.tick) },
        nest: shape.map.nest,
        part: part_of(cursor, project),
    }
}

/// The key of visual mode in the shape `grow`, in the view `shape`:
/// visual mode starts, its range takes the shape, or it stops.
fn visual(sh: &Shared, shape: &Shape, grow: GrowShape) {
    let at = visual_at(sh, shape, sh.view_state.borrow().cursor());
    sh.view_state.borrow_mut().visual_start(grow, &at);
}

/// `Esc` in visual mode in the view that Lua gave for the seat whose turn
/// it is: visual mode stops. Gives false when Lua has no shape for the seat.
pub(crate) fn escape_visual(sh: &Shared) -> bool {
    let seat = sh.view_state.borrow().seat();
    let Some(shape) = shape(sh, seat) else { return false };
    let at = visual_at(sh, &shape, sh.view_state.borrow().cursor());
    sh.view_state.borrow_mut().visual_stop(&at);
    true
}

/// Run the built-in action `action` `count` times in the view `shape`.
/// With `jump`, the place before a motion goes on the jump list of the
/// view. In visual mode, the range that grows follows a motion. Gives
/// false when the kernel cannot run it: the cursor is on no row of the
/// view, a walk of the jump list goes to a place that needs Lua, or a
/// scroll needs the time of Lua. While the kernel takes only the motions
/// in the window (`RowMap::moves_only`), a walk of the jump list and
/// visual mode run in Lua.
fn act(sh: &Shared, action: Action, count: Option<u32>, shape: &Shape, jump: bool) -> bool {
    if shape.map.moves_only() && (action.jump_steps(count).is_some() || matches!(action, Action::Visual { .. })) {
        return false;
    }
    if let Some(steps) = action.jump_steps(count) {
        return super::jumps::walk(sh, &shape.native, steps);
    }
    match action {
        Action::Scroll { bars } => return scroll(sh, shape, bars * f64::from(count.unwrap_or(1))),
        Action::Zoom { by } => {
            let mut states = sh.view_state.borrow_mut();
            let columns = states.columns().times(by);
            states.set_columns(columns);
            let seat = states.seat();
            drop(states);
            sh.keymap.borrow_mut().seats.forget_cell(seat);
            return true;
        }
        Action::Visual { shape: grow } => {
            visual(sh, shape, grow);
            return true;
        }
        _ => {}
    }
    let Some((from, to)) = plan(sh, action, count, shape) else { return false };
    if jump {
        super::jumps::jumped(sh, &shape.native, from);
    }
    super::view_state::put_cursor(sh, to);
    if sh.view_state.borrow().mode() == Mode::Visual {
        let at = visual_at(sh, shape, to);
        sh.view_state.borrow_mut().visual_follow(at.cursor);
    }
    true
}

/// Run the built-in action `action` with the count that waits for the seat
/// whose turn it is, in the shape of the view that Lua gave for the seat
/// at the end of the last turn. With `jump`, the place before it goes on
/// the jump list. Gives false when the kernel cannot run it: Lua has no
/// shape for the seat, or [`act`] cannot.
pub(crate) fn run_action(sh: &Shared, action: Action, jump: bool) -> bool {
    let seat = sh.view_state.borrow().seat();
    let count = sh.keymap.borrow().seats.typing(seat).and_then(|typing| typing.count);
    let action = match action {
        Action::Mixer(MixerMotion::Right) => Action::Down,
        Action::Mixer(MixerMotion::Left) => Action::Up,
        Action::Mixer(motion) => return super::mixer::run(sh, motion, count),
        action => action,
    };
    if let Action::Roll(motion) = action {
        let native = sh.keymap.borrow().seats.native_shared(seat);
        return native.is_some_and(|native| super::roll::run(sh, motion, count, &native));
    }
    if let Action::Text(motion) = action {
        let native = sh.keymap.borrow().seats.native_shared(seat);
        return native.is_some_and(|native| super::textbuf::run_motion(sh, &native, motion, count));
    }
    shape(sh, seat).is_some_and(|shape| act(sh, action, count, &shape, jump))
}

/// What an operator asks of Lua: the operator runs one time with the
/// region (`paw.keymap.operate`).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub(crate) struct Operate {
    /// The number of the binding of the operator.
    pub operator: BindingId,
    /// The count typed before the operator.
    pub count: Option<u32>,
    /// The count typed after the operator.
    pub motion_count: Option<u32>,
    /// The register that `"` named before the operator.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub register: Option<String>,
    /// Each key of the command, as `.` types them again.
    pub keys: Vec<String>,
    pub region: Region,
}

/// How the kernel goes on with an operator and the keys after it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Operation {
    /// A built-in operator acted: what it leaves to Lua.
    Done(Done),
    /// The motion did not move: the operator acts on nothing.
    Nothing,
    /// The operator runs in Lua with the region.
    Lua(Operate),
    /// The kernel cannot find the region: Lua takes the last key, after
    /// the keys that wait.
    Key,
}

/// The row of the view (from 1) of the part of `cursor`: the row after
/// the last for the master. None when the part is on no row.
fn row_of(cursor: Cursor, map: &RowMap, project: &crate::model::Project) -> Option<u32> {
    map.part_row(part_of(cursor, project)?)
}

/// The region that `target` gives after the keys of `typing`, from the
/// cursor `cursor`, in the view `shape`. None for no region; the error
/// when the kernel cannot find it.
fn region_of(target: &Target, typing: &Typing, cursor: Cursor, shape: &Shape, project: &crate::model::Project) -> Result<Option<Region>, ()> {
    let map = &shape.map;
    let row = row_of(cursor, map, project).ok_or(())?;
    let at = CursorPlace { row, beat: beat_of(cursor.tick) };
    match target {
        Target::Rows => Ok(Some(Region::rows(at, typing.times().unwrap_or(1)))),
        Target::Motion(action, binding) if !binding.inclusive => {
            let moved = action.run(typing.times(), cursor, shape.over(false, false), project).ok_or(())?;
            let row = row_of(moved.cursor, map, project).ok_or(())?;
            Ok(Region::between(at, CursorPlace { row, beat: beat_of(moved.cursor.tick) }, binding.linewise))
        }
        Target::Object(object, _) => Ok(super::arrange::object_region(*object, cursor, row, project, map)),
        Target::Motion(..) | Target::Lua(_) | Target::Visual => Err(()),
    }
}

/// The words for a key that Lua runs on a part open in place: Lua edits
/// the beats of the window as the beats of the part.
const NOT_IN_PLACE: &str = "that key does not work on a part open in place yet";

/// A warning of the kernel in place of the key.
fn refused(text: String) -> Operation {
    Operation::Done(super::arrange::said(text, Level::Warn))
}

/// Run the operator `operator` on the region that `target` gives, after
/// the keys of `typing` and the last key `key` of the seat whose turn it
/// is: a built-in operator on whole parts or on a stretch of time in the
/// kernel, else in Lua. On a part open in place, Lua does not run it: the
/// kernel refuses, and on whole parts it refuses where no block is under
/// the cursor. While the kernel takes only the motions in the window
/// (`RowMap::moves_only`), Lua takes the key. Lua also takes `dd` on the
/// row of an automation lane, where it removes the lane and not the part.
/// In the piano roll, [`super::roll::operate`] runs it.
pub(crate) fn operate(sh: &Shared, operator: &Binding, target: &Target, typing: &Typing, key: &str) -> Operation {
    if matches!(target, Target::Visual) {
        return operate_visual(sh, operator, typing);
    }
    let seat = sh.view_state.borrow().seat();
    let roll = sh.keymap.borrow().seats.native_shared(seat).filter(|native| native.roll.is_some());
    if let Some(native) = roll {
        return super::roll::operate(sh, &native, operator, target, typing, key);
    }
    let text = sh.keymap.borrow().seats.native_shared(seat).filter(|native| native.text.is_some());
    if let Some(native) = text {
        return text_operation(sh, &native, operator, target, typing, key);
    }
    let cursor = sh.view_state.borrow().cursor();
    if cursor.lane.is_some() && matches!(target, Target::Rows) && operator.operator() == Some(Operator::Delete) {
        return Operation::Key;
    }
    let Some(shape) = shape(sh, seat).filter(|shape| !shape.map.moves_only()) else { return Operation::Key };
    let map = &shape.map;
    let (region, off, on_in_place, master) = {
        let session = sh.session.borrow();
        let project = &session.doc.project;
        let on_in_place = part_of(cursor, project).is_some_and(|part| map.in_place(part));
        (region_of(target, typing, cursor, &shape, project), super::arrange::off_block(project, map, cursor), on_in_place, project.master.id())
    };
    let region = match region {
        Ok(Some(region)) => region,
        Ok(None) => return off.filter(|_| operator.operator().is_some()).map_or(Operation::Nothing, refused),
        Err(()) if on_in_place => return refused(NOT_IN_PLACE.to_owned()),
        Err(()) => return Operation::Key,
    };
    let len = u32::try_from(map.parts.len()).unwrap_or(u32::MAX);
    let on_master = cursor.part == Some(master);
    let touches_in_place = on_in_place || region.parts(&map.parts).iter().any(|&part| map.in_place(part));
    match operator.operator() {
        Some(_) if region.kind == RegionKind::Line && region.r0 <= len && !on_master && let Some(text) = off => refused(text),
        Some(builtin) if region.r0 <= len && !on_master => {
            let acting = Acting { builtin, binding: operator, register: typing.register.as_deref(), change: Change::Keys { keys: typing.keys_typed(key) }, names_clip: false };
            let on_parts_whole = region.kind == RegionKind::Line && builtin != Operator::Change;
            Operation::Done(if on_parts_whole { on_parts(sh, &acting, region, map, cursor) } else { on_time(sh, &acting, region, &shape, cursor) })
        }
        _ if touches_in_place => refused(NOT_IN_PLACE.to_owned()),
        _ => Operation::Lua(Operate {
            operator: operator.id,
            count: typing.operator.as_ref().and_then(|waiting| waiting.count),
            motion_count: typing.count,
            register: typing.register.clone(),
            keys: typing.keys_typed(key),
            region,
        }),
    }
}

/// `d` and `y` in visual mode of the arrange view: visual mode stops and the
/// operator runs on the range, as `paw.keymap` runs it on the selection.
/// Lua takes the key when it does more than the kernel: the range has other
/// members, a text object made it, or it is a rectangle; the later end of a
/// stretch of time is not where Lua read the grid cell; a part is open in
/// place; the range or the cursor is on the master or after the last part.
/// The window that folds time, has a closed block or shows a scope with an
/// end in time is not in [`shape`] in visual mode.
fn operate_visual(sh: &Shared, operator: &Binding, typing: &Typing) -> Operation {
    let Some(builtin) = operator.operator().filter(|builtin| builtin.takes_visual_range()) else { return Operation::Key };
    let seat = sh.view_state.borrow().seat();
    let Some(shape) = shape(sh, seat).filter(|shape| shape.map.places.is_empty()) else { return Operation::Key };
    let map = &shape.map;
    let cursor = sh.view_state.borrow().cursor();
    let at = visual_at(sh, &shape, cursor);
    let (region, first) = {
        let session = sh.session.borrow();
        let project = &session.doc.project;
        let on_master = cursor.part == Some(project.master.id());
        let Some(row) = row_of(cursor, map, project).filter(|_| !on_master) else { return Operation::Key };
        let states = sh.view_state.borrow();
        let set = states.selections().and_then(|sets| sets.open_at(&at.place)).filter(|set| set.view.as_deref() == Some(shape.native.view.as_str()));
        let region = set.and_then(|set| Region::of_visual(set, CursorPlace { row, beat: beat_of(cursor.tick) }, cursor.tick, shape.native.cell));
        let len = u32::try_from(map.parts.len()).unwrap_or(u32::MAX);
        let Some(region) = region.filter(|region| region.r1 <= len) else { return Operation::Key };
        let first = region.parts(&map.parts).first().copied().filter(|&first| part_of(cursor, project) != Some(first));
        (region, first)
    };
    sh.view_state.borrow_mut().visual_stop(&at);
    let mut cursor = cursor;
    if let Some(first) = first.filter(|_| region.kind == RegionKind::Char) {
        set_part(&mut cursor, first);
    }
    let change = Change::Set {
        binding: operator.id,
        count: typing.count,
        op_count: None,
        register: typing.register.clone(),
        set: region.as_set(&shape.native.view),
    };
    let acting = Acting { builtin, binding: operator, register: typing.register.as_deref(), change, names_clip: false };
    Operation::Done(if region.kind == RegionKind::Line { on_parts(sh, &acting, region, map, cursor) } else { on_time(sh, &acting, region, &shape, cursor) })
}

/// Run the built-in edit `edit` of the binding `binding`, after the keys of
/// `typing` and the last key `key` of the seat whose turn it is: what it
/// leaves to Lua, oldest first. None when the kernel cannot run it. In the
/// piano roll, [`super::roll::edit`] runs it, else
/// [`super::arrange::edit`].
pub(crate) fn edit(sh: &Shared, edit: Edit, binding: &Binding, typing: &Typing, key: &str) -> Option<Vec<Done>> {
    if let Edit::History { redo } = edit {
        return history(sh, redo, typing.count);
    }
    let seat = sh.view_state.borrow().seat();
    let native = sh.keymap.borrow().seats.native_shared(seat);
    match (native, edit) {
        (Some(native), _) if native.roll.is_some() => super::roll::edit(sh, &native, edit, binding, typing, key),
        (native, Edit::Text(text)) => super::textbuf::edit(sh, native.as_deref()?, text, binding, typing, key),
        (_, _) => super::arrange::edit(sh, edit, binding, typing, key),
    }
}

/// `dd` and `yy` in a text buffer run in the kernel; another operator or
/// region goes to Lua with its last key.
fn text_operation(sh: &Shared, native: &Native, operator: &Binding, target: &Target, typing: &Typing, key: &str) -> Operation {
    let Some(builtin) = operator.text_operator() else { return Operation::Key };
    if *target != Target::Rows {
        return Operation::Key;
    }
    let repeats = operator.joins.repeats == Repeat::Atom;
    super::textbuf::operate_rows(sh, native, builtin, typing, key, repeats).map_or(Operation::Key, Operation::Done)
}

/// The events that Lua sends for a move in the undo tree: a listener of
/// one of them, or of every event (`*`), makes `u` and `Ctrl-r` go to
/// Lua. As for the other keys that the kernel runs, no `command.pre` or
/// `command.post` goes out.
const HEARD_IN_HISTORY: [&str; 2] = ["undo", "redo"];

/// `u` and `Ctrl-r`: undo or redo `count` steps (one with no count) and
/// say what moved, as the commands `undo` and `redo` of Lua do. None when
/// Lua must run the command: a listener hears the move or every event.
fn history(sh: &Shared, redo: bool, count: Option<u32>) -> Option<Vec<Done>> {
    if HEARD_IN_HISTORY.iter().any(|name| sh.view_state.borrow().listens_or_every(name)) {
        return None;
    }
    let moved = sh.session.borrow_mut().undo_steps(redo, count.unwrap_or(1));
    let (verb, nothing) = if redo { ("redid", "nothing to redo") } else { ("undid", "nothing to undo") };
    let text = if moved.is_empty() { nothing.to_owned() } else { format!("{verb} {}", moved.join(", ")) };
    Some(vec![super::arrange::said(text, Level::Info)])
}

/// Delete or yank the whole parts of `region`: the parts go to the
/// register as snapshots, the cursor goes to the first row of the region,
/// and after a delete to the part that takes its place. A delete becomes
/// the change that `.` does again.
fn on_parts(sh: &Shared, acting: &Acting, region: Region, map: &RowMap, cursor: Cursor) -> Done {
    let Acting { builtin, binding, register, .. } = *acting;
    let before = sh.session.borrow().doc.changes();
    let parts = region.parts(&map.parts).to_vec();
    let mut at = cursor;
    if let Some(&first) = parts.first()
        && cursor.part != Some(first)
    {
        set_part(&mut at, first);
    }
    super::view_state::put_cursor(sh, at);
    {
        let mut states = sh.view_state.borrow_mut();
        let marks = states.marks_mut();
        marks.set(map.nest, AutoName::ChangeStart, AutoPlace { beat: region.c0, part: at.part });
        marks.set(map.nest, AutoName::ChangeEnd, AutoPlace { beat: region.c1, part: at.part });
    }
    let taken = take_parts(sh, builtin, binding, &parts).and_then(|parts| crate::session::Register::Parts { parts }.to_value());
    let value = match taken {
        Ok(value) => value,
        Err(err) => return Done { message: Some(Said { text: format!("{err:#}"), level: Level::Warn }), ..Done::default() },
    };
    let message = crate::session::taken(builtin.verb(), &value).map(|text| Said { text, level: Level::Info });
    let seat = sh.view_state.borrow().seat();
    sh.keymap.borrow_mut().seats.registers(seat).set(value, register, builtin == Operator::Yank);
    if builtin == Operator::Yank {
        return Done { message, ..Done::default() };
    }
    acting.keep_change(sh, before);
    let left: Vec<Id> = map.scope_parts.iter().copied().filter(|part| !parts.contains(part)).collect();
    let part = settle(region.r0, &left).unwrap_or_else(|| sh.session.borrow().doc.project.master.id());
    set_part(&mut at, part);
    super::view_state::put_cursor(sh, at);
    Done { edited: Some(AutoPlace { beat: beat_of(at.tick), part: at.part }), message, ..Done::default() }
}

/// The snapshots and the names of `parts`, which a delete then takes
/// away in one undo step that the description of `binding` names.
fn take_parts(sh: &Shared, builtin: Operator, binding: &Binding, parts: &[Id]) -> anyhow::Result<Vec<crate::session::PartSnapshot>> {
    let mut session = sh.session.borrow_mut();
    let snapshots = parts.iter().map(|&part| session.part_snapshot(part)).collect::<anyhow::Result<Vec<_>>>()?;
    if builtin == Operator::Delete {
        session.doc.undo_label(None);
        session.doc.undo_describe(binding.desc.clone());
        for &part in parts {
            session.doc.part_remove(part)?;
        }
    }
    Ok(snapshots)
}

functions! {
    /// Put the binding `binding` of `origin` in the mode `mode` and the
    /// scope `scope` (a view, a part of a view, or "global"), in place of
    /// the binding of that origin with the same keys.
    fn keymap_put(_, sh, mode: Data<Mode>, scope: String, origin: Data<Origin>, binding: Data<Binding>) -> () {
        sh.keymap.borrow_mut().bindings.put(mode.0, &scope, origin.0, binding.0);
        Ok(())
    }
    /// Remove the binding of `origin` with the keys `keys` (as written) in
    /// the mode `mode` and the scope `scope`, if there is one.
    fn keymap_remove(_, sh, mode: Data<Mode>, scope: String, origin: Data<Origin>, keys: Vec<String>) -> () {
        sh.keymap.borrow_mut().bindings.remove(mode.0, &scope, origin.0, &keys);
        Ok(())
    }
    /// The keys of `<leader>` and of `<localleader>`. A change moves each
    /// binding on them.
    fn keymap_leaders(_, sh, leader: Vec<String>, local: Vec<String>) -> () {
        sh.keymap.borrow_mut().bindings.set_leaders(leader, local);
        Ok(())
    }
    /// The binding of the typed keys `keys` (joined) in the mode `mode`, in
    /// the first of `scopes` that has one, and whether a longer binding in
    /// any of them starts with the keys.
    fn keymap_lookup(_, sh, mode: Data<Mode>, scopes: Vec<String>, keys: String) -> Many<(Option<BindingId>, bool)> {
        let keymap = sh.keymap.borrow();
        let found = keymap.bindings.lookup(mode.0, &scopes, &keys);
        Ok(Many((found.exact.map(|binding| binding.id), found.longer)))
    }
    /// Whether a scope of `scopes` inside the view (before its last two,
    /// the view and `global`) maps `key` in the mode `mode`: what a key
    /// that holds keys for a while, as a suggestion that shows, takes
    /// before Escape leaves visual or insert mode.
    fn keymap_held(_, sh, mode: Data<Mode>, scopes: Vec<String>, key: String) -> bool {
        Ok(sh.keymap.borrow().bindings.held(mode.0, &scopes, &key))
    }
    /// The binding of the typed keys `keys` (joined) in one scope.
    fn keymap_get(_, sh, mode: Data<Mode>, scope: String, keys: String) -> Option<BindingId> {
        Ok(sh.keymap.borrow().bindings.get(mode.0, &scope, &keys).map(|binding| binding.id))
    }
    /// The bindings that win in their place, in the mode `mode` and the
    /// scope `scope` when they are given, in no order.
    fn keymap_ids(_, sh, mode: Option<Data<Mode>>, scope: Option<String>) -> Vec<BindingId> {
        let keymap = sh.keymap.borrow();
        Ok(keymap.bindings.winners(mode.map(|mode| mode.0), scope.as_deref()).iter().map(|binding| binding.id).collect())
    }
    /// Name the prefix `keys` (as written) in `scope`, or remove its name
    /// with nil.
    fn keymap_group(_, sh, scope: String, keys: Vec<String>, name: Option<String>) -> () {
        sh.keymap.borrow_mut().bindings.set_group(&scope, keys, name);
        Ok(())
    }
    /// The names of prefixes by scope, each by its keys as typed.
    fn keymap_groups(_, sh) -> HashMap<String, HashMap<String, String>> {
        let keymap = sh.keymap.borrow();
        Ok(keymap
            .bindings
            .groups()
            .into_iter()
            .map(|(scope, names)| (scope.to_owned(), names.into_iter().map(|(keys, name)| (keys, name.to_owned())).collect()))
            .collect())
    }
    /// Let the kernel take the keys of the seat whose turn it is in the
    /// view that `native` describes, until a key goes to Lua or Lua says
    /// else; nil gives each key to Lua. Lua says it at the end of each turn.
    fn keymap_native(_, sh, native: Option<Data<Native>>) -> () {
        let seat = sh.view_state.borrow().seat();
        sh.keymap.borrow_mut().seats.set_native(seat, native.map(|native| native.0));
        Ok(())
    }
    /// Keep the scopes of the keys of the heads of the arrange view in the
    /// window `window`: a list of `{ part, scope }`, one for each part whose
    /// head has keys. Only the runtime calls it (paw/heads.tl).
    fn keymap_head_scopes(_, sh, window: WindowId, scopes: Data<Vec<HeadScope>>) -> () {
        sh.keymap.borrow_mut().heads.tell(window, scopes.0);
        Ok(())
    }
    /// The scope of the keys of the row of the arrange view in the window
    /// `window` that the cursor of the seat is on, with `part` the part
    /// that the cursor shows: "arrange.lane" on an automation lane row,
    /// "arrange.take" on a take lane row, else the scope of the keys of
    /// the head of `part`, or nil. The kernel finds its keys with the same
    /// rule. Only the runtime calls it (`view:subscope()` of the arrange
    /// view).
    fn keymap_row_scope(_, sh, window: WindowId, part: Option<Id>) -> Option<String> {
        let map = super::rows::row_map(&sh, window);
        let row = RowAt::of(sh.view_state.borrow().cursor(), part, &map);
        Ok(row.scope(&sh.keymap.borrow().heads, window).map(str::to_owned))
    }
    /// The keys that the seat whose turn it is typed and that wait in the
    /// kernel, or nil.
    fn keymap_typing(_, sh) -> Option<Typing> {
        let seat = sh.view_state.borrow().seat();
        Ok(sh.keymap.borrow().seats.typing(seat).cloned())
    }
    /// The keys that the seat whose turn it is typed and that wait in the
    /// kernel, as the rows along the bottom show them (`"a2d3`), or an
    /// empty text (`paw.keymap.pending`).
    fn keymap_shown(_, sh) -> String {
        let seat = sh.view_state.borrow().seat();
        Ok(sh.keymap.borrow().seats.typing(seat).map(Typing::shown).unwrap_or_default())
    }
    /// Take the keys that wait in the kernel for the seat whose turn it
    /// is: Lua goes on from them.
    fn keymap_typing_take(_, sh) -> Option<Typing> {
        let seat = sh.view_state.borrow().seat();
        Ok(sh.keymap.borrow_mut().seats.take_typing(seat))
    }
    /// Take what the commands that the kernel ran for the seat whose turn
    /// it is left to Lua, oldest first: the places of the change list and
    /// their messages.
    fn keymap_done_take(_, sh) -> Vec<Done> {
        let seat = sh.view_state.borrow().seat();
        Ok(sh.keymap.borrow_mut().seats.take_done(seat))
    }
    /// Run the built-in action of the command `name` `count` times in the
    /// view that `native` describes, now. Gives false when the kernel has
    /// no such action, `native` is nil, or the cursor is on no row of the
    /// view: then the command runs it. The kernel does not keep `native`.
    /// `visual` runs in Lua, which tells `mode.changed` at once.
    fn action_run(_, sh, name: String, count: Option<u32>, native: Option<Data<Native>>) -> bool {
        let action = Action::named(&name).filter(|action| !matches!(action, Action::Visual { .. }));
        Ok(match (action, native) {
            (Some(Action::Roll(motion)), Some(native)) => super::roll::run(&sh, motion, count, &native.0),
            (Some(action), Some(native)) => Shape::of(&sh, native.0).is_some_and(|shape| act(&sh, action, count, &shape, false)),
            _ => false,
        })
    }
}
