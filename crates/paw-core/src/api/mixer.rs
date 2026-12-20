//! `paw.api`: the painter of the mixer (`crate::mixer`). The view of the
//! mixer asks it for the body of a window under the title bar, and draws
//! the body itself when the painter declines the window.

use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::bars::title::TitleBar;
use crate::grid::{Grid, KernelPart, Rect};
use crate::keymap::{MixerMotion, Mode, part_of};
use crate::mixer::rows::{self, StripRow};
use crate::mixer::title::{self, RowText};
use crate::mixer::{Area, Decline, Frame, Here, Hit, Kept, Look, Pen, Placed, RowMark, StripLive, paint, repaint};
use crate::painter::canvas::Canvas;
use crate::model::graph::{Role, Routes};
use crate::model::{Id, Part, Project, Target};
use crate::painter::{LiveOverlay, hue_groups, is_folder, is_group, part_colour};
use crate::session::Session;
use crate::view_state::{SeatId, WindowId, group_folded, parts_of};

use super::Shared;
use super::typed::Data;

/// A window of the mixer, as the view gives it to the painter.
#[derive(Clone, Deserialize, JsonSchema)]
pub(crate) struct MixerWindow {
    /// The window of the arrange view whose rows the mixer shows
    /// (`paw.scope.window`).
    rows: WindowId,
    /// The body of the window under its title bar, on the screen, and the
    /// cells that it may draw on.
    body: MixerRect,
    clip: MixerRect,
    /// The part that the cursor is on.
    #[serde(default)]
    cursor_part: Option<Id>,
    /// The row of the strip that the cursor is on.
    #[serde(default)]
    here: Option<Here>,
    /// The groups that mark the row of the cursor, from the focus rule of
    /// the cursor (`paw.cursor_focus`).
    row_mark: RowMark,
    /// The places (from 1) of the columns of the set of visual mode.
    #[serde(default)]
    chosen: Vec<usize>,
    /// The first column that showed in the frame before, from 0.
    #[serde(default)]
    scroll: usize,
    /// The color of the master in the theme (`#rrggbb`).
    master_colour: String,
    /// The title bar of the window when it has the keys and the kernel may
    /// draw a move of its cursor.
    #[serde(default)]
    title: Option<MixerTitle>,
}

/// The title bar of a window of the mixer with the keys, as the view drew
/// it in a whole frame: a move of the cursor alone draws it again in the
/// kernel.
#[derive(Clone, Deserialize, JsonSchema)]
pub(crate) struct MixerTitle {
    /// The window of the mixer: the row of the strip of its cursor is its
    /// own (`mixer_row`).
    window: WindowId,
    /// The name of the window that the bar shows.
    name: String,
    /// The window under the bar: the bar is its first line.
    area: MixerRect,
    clip: MixerRect,
}

/// What a whole frame drew of the window of the mixer with the keys, when
/// it showed that window alone: a move of the cursor alone draws again
/// only the title bar and the strips whose stamp changed.
pub(crate) struct MixerMove {
    seat: SeatId,
    /// The number of the whole frame whose cells it tells of.
    whole: u64,
    window: MixerWindow,
    title: MixerTitle,
    glyphs: Glyphs,
    kept: Kept,
    /// The runtime let the kernel draw the moves of the frame
    /// (`paw.api.ui_moves`).
    allowed: bool,
}

/// A rectangle of cells.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
pub(crate) struct MixerRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl MixerRect {
    /// The part of the rectangle on a screen of `width` by `height` cells.
    fn on_screen(self, width: i32, height: i32) -> Rect {
        let (x, y) = (self.x.clamp(0, width), self.y.clamp(0, height));
        let right = self.x.saturating_add(self.w.max(0)).clamp(x, width);
        let bottom = self.y.saturating_add(self.h.max(0)).clamp(y, height);
        Rect { x, y, w: right - x, h: bottom - y }
    }
}

/// What the painter drew of a window of the mixer, or why it drew
/// nothing.
#[derive(Default, Serialize, JsonSchema)]
pub(crate) struct PaintedMixer {
    /// Why the painter did not draw the window: the view draws it.
    #[serde(skip_serializing_if = "Option::is_none")]
    declined: Option<String>,
    /// The cells that a press reaches, in the lines and columns of the
    /// body.
    hits: Vec<Hit>,
    /// Where the pieces of each strip are, the master last.
    strips: Vec<Placed>,
    /// The first column that shows, from 0, how many show, and the columns
    /// of a strip with its gap.
    scroll: usize,
    shown: usize,
    sw: i32,
    /// How many live parts of the screen paw added: the meters and the
    /// peaks.
    live: u32,
}

impl PaintedMixer {
    fn declined(decline: &Decline) -> Self {
        PaintedMixer { declined: Some(decline.to_string()), ..Self::default() }
    }
}

/// What a paint does with the live parts of the strips.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Overlays {
    /// Live parts of the screen.
    Live,
    /// Cells of the frame.
    Cells,
    /// None: the live parts of the frame before stay (a move of the cursor).
    Kept,
}

/// The parts that have a column in the mixer: each part of the rows of the
/// window `rows` whose head is in the mix, and each folder.
fn columns(sh: &Shared, rows: WindowId, project: &Project) -> Vec<Id> {
    let map = super::rows::row_map(sh, rows);
    map.parts.iter().copied().filter(|&id| project.part(id).is_some_and(|t| is_folder(t) || t.role().is_some())).collect()
}

/// Why the painter declines columns of `parts`, if it does.
fn decline(session: &Session, parts: &[Id]) -> Option<Decline> {
    let project = &session.doc.project;
    if project.parts.iter().any(|t| t.role() == Some(Role::Vca)) {
        return Some(Decline::Vca);
    }
    let master = project.master.id();
    for &id in parts.iter().chain([&master]) {
        let Some(t) = project.part(id) else { continue };
        if is_folder(t) {
            return Some(Decline::Folder);
        }
        if t.lane_strips().next().is_some() {
            return Some(Decline::LaneStrip);
        }
        if id != master && session.freeze_played(id).is_some() {
            return Some(Decline::Frozen);
        }
        if t.returned_nest().is_some() {
            return Some(Decline::Return);
        }
        if t.chain().is_some_and(|chain| !chain.root.macros.is_empty()) {
            return Some(Decline::Macros);
        }
    }
    None
}

/// The groups that `part` is in, the nearest first.
fn around(project: &Project, part: &Part) -> Vec<Id> {
    let mut out = Vec::new();
    let mut at = part.parent;
    while let Some(group) = at.and_then(|id| project.part(id)).filter(|group| is_group(group) && !out.contains(&group.id())) {
        out.push(group.id());
        at = group.parent;
    }
    out
}

/// The facts that a strip shows of `part`.
fn facts(session: &Session, routes: &Routes, look: &Look, master_colour: &str, part: &Part) -> crate::mixer::Facts {
    let project = &session.doc.project;
    let id = part.id();
    let master = id == project.master.id();
    let name_of = |target: Id| project.part(target).map_or_else(|| "?".to_owned(), |t| t.name.clone());
    let colour = if master { Some(master_colour) } else { part_colour(project, part, &look.hues, None) };
    let plate = colour.and_then(hue_groups).map(|groups| (groups["plate"].clone(), groups["title_cur"].clone())).unwrap_or_default();
    let lane_volume = session.lane_value(part, &Target::Volume);
    crate::mixer::Facts {
        id,
        name: part.name.clone(),
        master,
        bus: part.role() == Some(Role::Bus),
        volume: lane_volume.unwrap_or_else(|| part.volume()),
        pan: session.lane_value(part, &Target::Pan).unwrap_or_else(|| part.pan()),
        driven: lane_volume.is_some(),
        flags: crate::mixer::rows::flags(project, id, false).iter().map(|flag| (*flag, title::switch_on(part, flag))).collect(),
        output: project.output_with(routes, id).map(name_of),
        devices: part.devices().iter().map(|d| (session.device_shown_name(d).to_owned(), d.bypass)).collect(),
        sends: routes.sends(part).iter().map(|send| (name_of(send.target), send.level)).collect(),
        sends_in: routes.sends_into(project, id),
        plate,
    }
}

/// Make the frame of the window `window` of the mixer and give it to
/// `draw` with a pen on the grid, the look and the body. The reason when
/// the painter declines the window.
fn with_frame<R>(sh: &Shared, window: &MixerWindow, draw: impl FnOnce(&mut Pen<'_, Grid>, &Look, Area, &Frame<'_>) -> R) -> Result<R, Decline> {
    let views = sh.views.borrow();
    let Some((description, _)) = views.get("mixer") else { return Err(Decline::NoLook) };
    let look = Look::of(description)?;
    let session = sh.session.borrow();
    let project = &session.doc.project;
    let parts = columns(sh, window.rows, project);
    if let Some(decline) = decline(&session, &parts) {
        return Err(decline);
    }
    let routes = Routes::of(project);
    {
        let (mut hues, mut highlights) = (sh.screen.hues.borrow_mut(), sh.screen.highlights.borrow_mut());
        let mut colours = parts.iter().filter_map(|&id| project.part(id)).filter_map(|t| part_colour(project, t, &look.hues, None));
        if !colours.all(|colour| hues.make(colour, &mut highlights)) || !hues.make(&window.master_colour, &mut highlights) {
            return Err(Decline::NoPalette);
        }
    }
    let folds = sh.view_state.borrow().folds(window.rows).map(|folds| folds.folds.clone()).unwrap_or_default();
    let entries: Vec<crate::mixer::Entry> = parts
        .iter()
        .filter_map(|&id| project.part(id))
        .map(|t| crate::mixer::Entry {
            id: t.id(),
            name: t.name.clone(),
            around: around(project, t),
            group: is_group(t) && project.parts.iter().any(|member| member.parent == Some(t.id())),
            folded: is_group(t) && group_folded(&folds, t.id()),
        })
        .collect();
    let master_colour = window.master_colour.as_str();
    let fact_of = |id: Id| project.part(id).map(|t| facts(&session, &routes, &look, master_colour, t)).expect("each column is a part of the project");
    let frame = Frame {
        columns: &entries,
        master: project.master.id(),
        cursor_part: window.cursor_part,
        here: window.here.as_ref(),
        row_mark: &window.row_mark,
        chosen: &window.chosen,
        scroll: window.scroll,
        facts: &fact_of,
    };
    let (width, height) = {
        let grid = sh.screen.grid.borrow();
        (i32::from(grid.width), i32::from(grid.height))
    };
    let (body, clip) = (window.body.on_screen(width, height), window.clip.on_screen(width, height));
    let highlights = sh.screen.highlights.borrow();
    let styles = |name: &str| highlights.get(name);
    let mut grid = sh.screen.grid.borrow_mut();
    let mut pen = Pen { canvas: Canvas { cells: &mut *grid, styles: &styles }, hits: Vec::new(), origin: (body.x, body.y) };
    let area = Area { x: body.x, y: body.y, w: body.w, h: body.h, clip: body.intersect(&clip) };
    Ok(draw(&mut pen, &look, area, &frame))
}

/// Draw the body of the window `window` of the mixer on the grid, or
/// nothing when the painter declines it. Gives also what a later frame
/// needs to keep the cells of its strips.
fn paint_window(sh: &Shared, window: &MixerWindow, overlays: Overlays) -> (PaintedMixer, Option<(Kept, Glyphs)>) {
    let painted = with_frame(sh, window, |pen, look, area, frame| (paint(pen, look, area, frame), Glyphs { mark: look.mark.clone(), ellipsis: look.ellipsis.clone() }));
    let (painted, glyphs) = match painted {
        Ok(painted) => painted,
        Err(decline) => return (PaintedMixer::declined(&decline), None),
    };
    if overlays == Overlays::Kept && painted.scroll != window.scroll {
        return (PaintedMixer::declined(&Decline::Scrolled), None);
    }
    let kept = overlays == Overlays::Kept;
    let live = if kept { 0 } else { painted.live.into_iter().filter(|part| show(sh, part.clone(), overlays == Overlays::Live)).count() };
    let result = PaintedMixer {
        declined: None,
        hits: if kept { Vec::new() } else { painted.hits },
        strips: if kept { Vec::new() } else { painted.strips },
        scroll: painted.scroll,
        shown: painted.shown,
        sw: painted.sw,
        live: u32::try_from(live).unwrap_or(u32::MAX),
    };
    (result, Some((painted.kept, glyphs)))
}

/// Keep what a whole frame drew of the window `window` of the mixer with
/// the keys, for the moves of its cursor (`Screen::mixer_move`).
fn keep_move(sh: &Shared, window: &MixerWindow, painted: &PaintedMixer, kept: Kept, glyphs: Glyphs) {
    let Some(title) = window.title.clone() else { return };
    let window = MixerWindow { scroll: painted.scroll, title: None, ..window.clone() };
    let seat = sh.view_state.borrow().seat();
    let whole = sh.screen.grid.borrow().whole.0;
    sh.screen.mixer_move.replace(Some(MixerMove { seat, whole, window, title, glyphs, kept, allowed: false }));
}

/// The glyphs of a title bar: its mark and the end of a cut text.
#[derive(Clone)]
struct Glyphs {
    mark: String,
    ellipsis: String,
}

impl MixerMove {
    /// The runtime lets the kernel draw the moves of the frame.
    pub(crate) fn allow(&mut self) {
        self.allowed = true;
    }
}

/// The row of the strip of `part` on the row of `key`, as the cursor marks
/// it: none for a strip with no rows.
fn row_on(project: &Project, routes: &Routes, part: Id, key: &str) -> Option<StripRow> {
    let mut rows = rows::rows(project, routes, part, false);
    if rows.is_empty() {
        return None;
    }
    let at = rows::index_on(&rows, key);
    Some(rows.swap_remove(at))
}

/// A move of the cursor alone in the window of the mixer that the whole
/// frame drawn last kept (`Screen::mixer_move`): the kernel draws again
/// the title bar and the strips whose stamp changed, with no call into
/// Lua. True when it drew the move, false when the frame must be whole,
/// and none when no window was kept for the seat of the turn: Lua draws
/// the move (`View.moved`).
pub(crate) fn move_frame(sh: &Shared) -> Option<bool> {
    let record = sh.screen.mixer_move.borrow_mut().take()?;
    let (seat, mode, key, cursor) = {
        let state = sh.view_state.borrow();
        (state.seat(), state.mode(), state.mixer_row(record.title.window).to_owned(), state.cursor())
    };
    if !record.allowed || record.seat != seat || mode != Mode::Normal || record.whole != sh.screen.grid.borrow().whole.0 {
        return None;
    }
    let (cursor_part, row, text) = {
        let session = sh.session.borrow();
        let project = &session.doc.project;
        let routes = Routes::of(project);
        let cursor_part = part_of(cursor, project);
        let row = cursor_part.and_then(|id| row_on(project, &routes, id, &key));
        let text = cursor_part.and_then(|id| project.part(id)).zip(row.as_ref()).map(|(part, row)| title::row_text(&session, &routes, part, row));
        (cursor_part, row, text)
    };
    let window = MixerWindow { cursor_part, here: row.map(|row| row.here), ..record.window.clone() };
    let kept = with_frame(sh, &window, |pen, look, area, frame| repaint(pen, look, area, frame, &record.kept));
    let Ok(Some(kept)) = kept else { return Some(false) };
    draw_title(sh, &record, text.map(|text| text.title).unwrap_or_default());
    sh.screen.mixer_move.replace(Some(MixerMove { kept, ..record }));
    Some(true)
}

/// Draw the title bar of the window of `record` with `right` at its right
/// end, as the view draws it (`paw.ui.titlebar`).
fn draw_title(sh: &Shared, record: &MixerMove, right: String) {
    let context = {
        let session = sh.session.borrow();
        let project = &session.doc.project;
        let state = sh.view_state.borrow();
        title::counts(project, &parts_of(state.scope(record.window.rows), project))
    };
    let Glyphs { mark, ellipsis } = record.glyphs.clone();
    let bar = TitleBar { name: Some(record.title.name.clone()), context: Some(context), right, focused: true, mark, ellipsis, ..TitleBar::default() };
    let mut grid = sh.screen.grid.borrow_mut();
    let (width, height) = (i32::from(grid.width), i32::from(grid.height));
    let area = record.title.area;
    let clip = record.title.clip.on_screen(width, height);
    let highlights = sh.screen.highlights.borrow();
    crate::bars::title::draw(&mut *grid, &|name| highlights.get(name), (area.x, area.y), area.w, clip, &bar);
}

/// Draw `part` as a live part of the screen when `live`, else as cells.
/// True when it is a live part.
fn show(sh: &Shared, part: StripLive, live: bool) -> bool {
    let overlay = LiveOverlay::Strip(part);
    let area = overlay.area();
    if live {
        return sh.draw_kernel_part(KernelPart::Overlay(Arc::new(overlay)), area);
    }
    let mut grid = sh.screen.grid.borrow_mut();
    let highlights = sh.screen.highlights.borrow();
    sh.draw_overlay(&mut grid, &highlights, &overlay);
    false
}

/// Run the motion `motion` along the strip of the cursor in the window
/// of the mixer whose keys the kernel takes, `count` times. False when
/// the kernel cannot: Lua runs the key.
pub(crate) fn run(sh: &Shared, motion: MixerMotion, count: Option<u32>) -> bool {
    let seat = sh.view_state.borrow().seat();
    let Some(mixer) = sh.keymap.borrow().seats.native(seat).and_then(|native| native.mixer) else { return false };
    if sh.view_state.borrow().mode() != Mode::Normal {
        return false;
    }
    let steps = i64::from(count.unwrap_or(1));
    let steps = if motion == MixerMotion::Up { -steps } else { steps };
    let key = {
        let session = sh.session.borrow();
        let project = &session.doc.project;
        let Some(part) = part_of(sh.view_state.borrow().cursor(), project) else { return false };
        if project.part(part).and_then(|part| part.returned_nest()).is_some() {
            return false;
        }
        let rows = rows::rows(project, &Routes::of(project), part, false);
        let states = sh.view_state.borrow();
        let Some(key) = rows::moved(&rows, states.mixer_row(mixer.window), steps) else { return false };
        key
    };
    sh.view_state.borrow_mut().set_mixer_row(mixer.window, key);
    true
}

functions! {
    /// Draw the body of a window of the mixer under its title bar: the
    /// strips of the columns of the rows of the window `rows`, the master,
    /// the cursor and the set of visual mode, from the model and the
    /// description of the mixer. The meters and the peaks are live parts
    /// of the screen when `live`. Gives the cells that a press reaches,
    /// the places of each strip, the scroll, and how many live parts paw
    /// added. When the window shows a column that the painter does not
    /// draw, it draws nothing and says why (`declined`): then the view
    /// draws the body.
    ///
    /// With a `title`, the window has the keys: a move of the cursor alone
    /// draws the title bar and the strips again in the kernel, when the
    /// window shows alone (`ui_moves`).
    fn mixer_paint(_, sh, window: Data<MixerWindow>, live: bool) -> PaintedMixer {
        let (painted, kept) = paint_window(&sh, &window.0, if live { Overlays::Live } else { Overlays::Cells });
        if let Some((kept, glyphs)) = kept {
            keep_move(&sh, &window.0, &painted, kept, glyphs);
        }
        Ok(painted)
    }
    /// Draw the body of a window of the mixer again after a move of the
    /// cursor alone, as `mixer_paint` does, with the live parts of the
    /// frame before. It declines when the columns scroll. It gives no hits
    /// and no strips: they are those of the frame before.
    fn mixer_moved(_, sh, window: Data<MixerWindow>) -> PaintedMixer {
        Ok(paint_window(&sh, &window.0, Overlays::Kept).0)
    }
    /// The words of the title of the mixer for the scope of the window
    /// `rows` of the arrange view: how many strips, buses, VCAs and
    /// folders it has (`3 strips, 1 bus`), or `no parts`.
    fn mixer_counts(_, sh, rows: WindowId) -> String {
        let session = sh.session.borrow();
        let project = &session.doc.project;
        Ok(title::counts(project, &parts_of(sh.view_state.borrow().scope(rows), project)))
    }
    /// What the row of `key` of the strip of the part `part` is called and
    /// holds, as the title bar and `K` name it: `name` (`volume`, `send to
    /// Reverb`), `value` (`-6.0`, `on`), and `title`, the part with both.
    /// The row is the nearest of its kind when the strip has none of `key`.
    /// None for a part with no strip.
    fn mixer_row_text(_, sh, part: Id, key: String) -> Option<RowText> {
        let session = sh.session.borrow();
        let project = &session.doc.project;
        let routes = Routes::of(project);
        Ok(project.part(part).zip(row_on(project, &routes, part, &key)).map(|(owner, row)| title::row_text(&session, &routes, owner, &row)))
    }
    /// The key of the row of the strip of the cursor in the window
    /// `window` of the mixer: `volume`, `pan`, `insert2`, `send1`, `mute`.
    /// Window 0 is the mixer while no window shows it.
    fn mixer_row(_, sh, window: WindowId) -> String {
        Ok(sh.view_state.borrow().mixer_row(window).to_owned())
    }
    /// Put the cursor of the window `window` of the mixer on the row of
    /// `key` of each strip. It is no undo step. A key is a word of lower
    /// case letters and then a place, as `volume`, `insert2` or `send1`.
    fn mixer_row_set(_, sh, window: WindowId, key: String) -> () {
        if !rows::is_key(&key) {
            return Err(mlua::Error::runtime(format!("mixer_row_set: {key:.40?} is not the key of a row of a strip")));
        }
        if !sh.view_state.borrow_mut().set_mixer_row(window, key) {
            return Err(mlua::Error::runtime("mixer_row_set: too many windows of the mixer keep a row"));
        }
        Ok(())
    }
    /// Give the window `to` of the mixer the row of the window `from`: a
    /// split starts where its window is.
    fn mixer_row_copy(_, sh, from: WindowId, to: WindowId) -> () {
        if !sh.view_state.borrow_mut().copy_mixer_row(from, to) {
            return Err(mlua::Error::runtime("mixer_row_copy: too many windows of the mixer keep a row"));
        }
        Ok(())
    }
    /// Forget the row of the window `window` of the mixer, which closed.
    fn mixer_row_forget(_, sh, window: WindowId) -> () {
        sh.view_state.borrow_mut().forget_mixer_row(window);
        Ok(())
    }
    /// The rows of the strip of the part `part` that `j` and `k` move
    /// along, top to bottom: each with its `key`, its `kind` (`insert`,
    /// `send`, `volume`, `pan`, `toggle`), the place of its insert or its
    /// send (`index`) and the switch of a toggle (`field`). None for a
    /// folder. `returns`: the part is the return row of a subproject.
    fn mixer_rows(_, sh, part: Id, returns: bool) -> Vec<StripRow> {
        let session = sh.session.borrow();
        let project = &session.doc.project;
        Ok(rows::rows(project, &Routes::of(project), part, returns))
    }
}
