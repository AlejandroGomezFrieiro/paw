//! The frame of a scroll or a zoom of the arrange view with no call into
//! Lua (ADR 0161): the kernel composes the ruler of each window again from
//! the ask that it keeps, paints its rows from the paint that it keeps, and
//! puts the playhead on the new axis.

use std::sync::Arc;

use crate::grid::{KernelPart, Rect};
use crate::painter::{LiveOverlay, Playhead};
use crate::view_state::WindowId;

use super::Shared;

/// A window that the frame draws again: its number, the area of its
/// playhead, and whether the window follows the playhead.
struct Scrolled {
    window: WindowId,
    playhead: Rect,
    follow: bool,
}

/// Ask for the frame of a scroll or a zoom of the seat whose turn it is,
/// and nothing else: a whole frame when anything else asks for one.
pub(crate) fn ask_scroll(sh: &Shared) {
    sh.screen.scrolled.set(Some(sh.view_state.borrow().seat()));
    sh.screen.redraws.set(sh.screen.redraws.get() + 1);
    sh.screen.move_redraws.set(sh.screen.move_redraws.get() + 1);
}

/// The live playhead of the frame drawn last over `area`, if any.
fn playhead_follows(sh: &Shared, area: Rect) -> Option<bool> {
    let grid = sh.screen.grid.borrow();
    grid.live_kernel_parts().find_map(|part| match part {
        KernelPart::Overlay(overlay) => match &**overlay {
            LiveOverlay::Playhead(playhead) if playhead.area == area => Some(playhead.follow),
            _ => None,
        },
        KernelPart::Bar(_) => None,
    })
}

/// The windows of the last whole frame of the seat whose turn it is that
/// a scroll or a zoom draws again, when the kernel can draw each of them:
/// each window of the layout shows the arrange view, and no box is over
/// them.
fn scrolled_windows(sh: &Shared) -> Option<Vec<Scrolled>> {
    let seat = sh.view_state.borrow().seat();
    let shown = {
        let surfaces = sh.surfaces.borrow();
        if surfaces.overlaid(seat) {
            return None;
        }
        surfaces.shown(seat).iter().filter_map(|shown| shown.window.map(|window| (window, shown.view == "arrange"))).collect::<Vec<_>>()
    };
    let mut windows = Vec::with_capacity(shown.len());
    for (window, arrange) in shown {
        if !arrange {
            return None;
        }
        let playhead = super::painter::can_scroll(sh, window)?;
        let follow = playhead_follows(sh, playhead)?;
        windows.push(Scrolled { window, playhead, follow });
    }
    (!windows.is_empty()).then_some(windows)
}

/// The live part `overlay` of the frame before, or the playhead of
/// `playheads` on the new axis when `overlay` is the playhead of its
/// area.
fn on_new_axis(playheads: &mut Vec<(Rect, Playhead)>, overlay: Arc<LiveOverlay>) -> Arc<LiveOverlay> {
    let LiveOverlay::Playhead(old) = &*overlay else { return overlay };
    match playheads.iter().position(|(area, _)| *area == old.area) {
        Some(at) => Arc::new(LiveOverlay::Playhead(playheads.swap_remove(at).1)),
        None => overlay,
    }
}

/// Draw the frame of a scroll or a zoom of the seat whose turn it is on
/// the frame drawn last: the live parts come off, the kernel draws each
/// window of the arrange view again at its scroll and zoom of now, and
/// draws the live parts again over them, the playheads on the new axes.
/// False when the frame must be drawn whole: Lua draws a live part, a
/// window shows another view, a ruler needs the marks of Lua for the
/// time in sight, or a window that follows the playhead must scroll to it.
pub(crate) fn scroll_frame(sh: &Shared) -> bool {
    {
        let grid = sh.screen.grid.borrow();
        if !grid.strips.is_empty() || sh.screen.bars.live_lua.get() || !grid.live_all_kernel() {
            return false;
        }
    }
    let Some(windows) = scrolled_windows(sh) else { return false };
    let parts = {
        let mut grid = sh.screen.grid.borrow_mut();
        grid.live_restore();
        grid.live_kernel_parts_before().unwrap_or_default()
    };
    let mut playheads = Vec::with_capacity(windows.len());
    for Scrolled { window, playhead, follow } in windows {
        let Some(drawn) = super::painter::paint_scrolled(sh, window, follow) else { return false };
        playheads.push((playhead, drawn));
    }
    let (playing, position, ..) = sh.session.borrow().playhead();
    if playing && playheads.iter().any(|(_, drawn)| drawn.left_behind(position)) {
        return false;
    }
    for (part, area) in parts {
        let part = match part {
            KernelPart::Overlay(overlay) => KernelPart::Overlay(on_new_axis(&mut playheads, overlay)),
            bar @ KernelPart::Bar(_) => bar,
        };
        sh.draw_kernel_part(part, area);
    }
    sh.screen.grid.borrow_mut().live_seal();
    true
}
