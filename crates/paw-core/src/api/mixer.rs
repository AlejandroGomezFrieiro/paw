//! `paw.api`: the painter of the mixer (`crate::mixer`). The view of the
//! mixer asks it for the body of a window under the title bar, and draws
//! the body itself when the painter declines the window.

use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::grid::{KernelPart, Rect};
use crate::keymap::{Done, MixerMotion, Mode, part_of};
use crate::mixer::rows::{self, StripRow};
use crate::mixer::{Area, Decline, Frame, Here, Hit, Look, Pen, Placed, StripLive, paint};
use crate::model::graph::{Role, Routes};
use crate::model::{Id, Part, Project};
use crate::painter::{LiveOverlay, hue_groups, is_folder, is_group, part_colour};
use crate::session::Session;
use crate::view_state::{WindowId, group_folded};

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
    /// The row of the strip that the cursor is on, when the window has the
    /// keys.
    #[serde(default)]
    here: Option<Here>,
    /// The places (from 1) of the columns of the set of visual mode.
    #[serde(default)]
    chosen: Vec<usize>,
    /// The first column that showed in the frame before, from 0.
    #[serde(default)]
    scroll: usize,
    /// The color of the master in the theme (`#rrggbb`).
    master_colour: String,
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
    let on = |flag: &str| match flag {
        "mute" => part.is_muted(),
        "solo" => part.solo(),
        "armed" => part.armed(),
        _ => part.monitor(),
    };
    crate::mixer::Facts {
        id,
        name: part.name.clone(),
        master,
        bus: part.role() == Some(Role::Bus),
        volume: part.volume(),
        pan: part.pan(),
        flags: crate::mixer::rows::flags(project, id, false).iter().map(|flag| (*flag, on(flag))).collect(),
        output: project.output_with(routes, id).map(name_of),
        devices: part.devices().iter().map(|d| (session.device_shown_name(d).to_owned(), d.bypass)).collect(),
        sends: routes.sends(part).iter().map(|send| (name_of(send.target), send.level)).collect(),
        sends_in: routes.sends_into(project, id),
        plate,
    }
}

/// Draw the body of the window `window` of the mixer on the grid, or
/// nothing when the painter declines it.
fn paint_window(sh: &Shared, window: &MixerWindow, overlays: Overlays) -> PaintedMixer {
    let views = sh.views.borrow();
    let Some((description, _)) = views.get("mixer") else { return PaintedMixer::declined(&Decline::NoLook) };
    let look = match Look::of(description) {
        Ok(look) => look,
        Err(decline) => return PaintedMixer::declined(&decline),
    };
    let session = sh.session.borrow();
    let project = &session.doc.project;
    let parts = columns(sh, window.rows, project);
    if let Some(decline) = decline(&session, &parts) {
        return PaintedMixer::declined(&decline);
    }
    let routes = Routes::of(project);
    {
        let (mut hues, mut highlights) = (sh.screen.hues.borrow_mut(), sh.screen.highlights.borrow_mut());
        let mut colours = parts.iter().filter_map(|&id| project.part(id)).filter_map(|t| part_colour(project, t, &look.hues, None));
        if !colours.all(|colour| hues.make(colour, &mut highlights)) || !hues.make(&window.master_colour, &mut highlights) {
            return PaintedMixer::declined(&Decline::NoPalette);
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
    let painted = {
        let mut grid = sh.screen.grid.borrow_mut();
        let mut pen = Pen { surface: &mut *grid, styles: &styles, hits: Vec::new(), origin: (body.x, body.y) };
        let area = Area { x: body.x, y: body.y, w: body.w, h: body.h, clip: body.intersect(&clip) };
        paint(&mut pen, &look, area, &frame)
    };
    if overlays == Overlays::Kept && painted.scroll != window.scroll {
        return PaintedMixer::declined(&Decline::Scrolled);
    }
    drop(highlights);
    drop(session);
    drop(views);
    let kept = overlays == Overlays::Kept;
    let live = if kept { 0 } else { painted.live.into_iter().filter(|part| show(sh, part.clone(), overlays == Overlays::Live)).count() };
    PaintedMixer {
        declined: None,
        hits: if kept { Vec::new() } else { painted.hits },
        strips: if kept { Vec::new() } else { painted.strips },
        scroll: painted.scroll,
        shown: painted.shown,
        sw: painted.sw,
        live: u32::try_from(live).unwrap_or(u32::MAX),
    }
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
    sh.keymap.borrow_mut().seats.done(seat, Done { moved: true, ..Done::default() });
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
    fn mixer_paint(_, sh, window: Data<MixerWindow>, live: bool) -> PaintedMixer {
        Ok(paint_window(&sh, &window.0, if live { Overlays::Live } else { Overlays::Cells }))
    }
    /// Draw the body of a window of the mixer again after a move of the
    /// cursor alone, as `mixer_paint` does, with the live parts of the
    /// frame before. It declines when the columns scroll. It gives no hits
    /// and no strips: they are those of the frame before.
    fn mixer_moved(_, sh, window: Data<MixerWindow>) -> PaintedMixer {
        Ok(paint_window(&sh, &window.0, Overlays::Kept))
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
