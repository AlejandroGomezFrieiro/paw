//! The mouse over the windows of surfaces of the last whole frame of a
//! seat: the kernel takes the wheel, the hover and a press on a box
//! (`crate::surfaces`), and gives Lua the rest.

use crate::kernel::MouseKind;
use crate::surfaces::{Held, SurfaceMouse, Surfaces};
use crate::view_state::{SeatId, WindowId};

use super::Shared;

/// An event of the mouse that the kernel can take over a surface.
pub(crate) struct SurfaceMouseIn<'a> {
    pub kind: MouseKind,
    pub x: u16,
    pub y: u16,
    /// The modifiers held: any of `C`, `A`, `S`.
    pub mods: &'a str,
}

/// Who takes an event of the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MouseTaken {
    /// Lua: the event goes to `paw._kernel.mouse`.
    Lua,
    /// The kernel took it, with no call into Lua.
    Kernel,
    /// The kernel took it, and Lua hears the box `id` of the window
    /// `window` (`paw._kernel.box_press`). A drag off the boxes gives no id.
    Box { window: WindowId, id: Option<u64> },
}

/// The rows or the columns that a notch of the wheel scrolls.
const WHEEL: f64 = 3.0;

/// The scroll of a notch of the wheel of the event `kind`, in cells.
fn wheel(kind: MouseKind) -> Option<[f64; 2]> {
    match kind {
        MouseKind::ScrollUp => Some([0.0, -WHEEL]),
        MouseKind::ScrollDown => Some([0.0, WHEEL]),
        MouseKind::ScrollLeft => Some([-WHEEL, 0.0]),
        MouseKind::ScrollRight => Some([WHEEL, 0.0]),
        MouseKind::Down | MouseKind::Up | MouseKind::Drag | MouseKind::Move => None,
    }
}

/// Take the event `event` of `seat` over the windows of surfaces of its
/// last whole frame. With `lua_turn`, Lua has the input of the seat: only
/// a drag or a release of a press that the kernel holds stays here. A
/// press while a hold exists means that the release was lost: the hold
/// goes, and the press is judged again.
pub(crate) fn surface_mouse(sh: &Shared, seat: SeatId, event: &SurfaceMouseIn<'_>, lua_turn: bool) -> MouseTaken {
    let mut surfaces = sh.surfaces.borrow_mut();
    if event.kind == MouseKind::Down {
        surfaces.hold(seat, None);
    }
    let taken = match surfaces.held(seat) {
        Some(Held::Kernel { key, calls }) => match event.kind {
            MouseKind::Drag => {
                let under = surfaces.under(seat, event.x, event.y).filter(|under| under.key == key);
                if calls { MouseTaken::Box { window: key.window, id: under.and_then(|under| under.id) } } else { MouseTaken::Kernel }
            }
            MouseKind::Up => {
                surfaces.hold(seat, None);
                MouseTaken::Kernel
            }
            _ => MouseTaken::Kernel,
        },
        Some(Held::Lua) => {
            if event.kind == MouseKind::Up {
                surfaces.hold(seat, None);
            }
            MouseTaken::Lua
        }
        None if lua_turn || surfaces.overlaid(seat) => MouseTaken::Lua,
        None => over_boxes(&mut surfaces, seat, event),
    };
    if taken == MouseTaken::Lua && event.kind == MouseKind::Down {
        surfaces.hold(seat, Some(Held::Lua));
    }
    let moved = surfaces.has_moved(seat);
    drop(surfaces);
    if taken != MouseTaken::Lua && moved {
        super::ask_redraw(sh, super::Redraw::Move);
    }
    taken
}

/// Take an event of `seat` that no press holds, over the window under it.
fn over_boxes(surfaces: &mut Surfaces, seat: SeatId, event: &SurfaceMouseIn<'_>) -> MouseTaken {
    let under = surfaces.under(seat, event.x, event.y).filter(|under| under.mouse != SurfaceMouse::View);
    let Some(under) = under else {
        surfaces.hover(seat, None);
        return MouseTaken::Lua;
    };
    if let Some(by) = wheel(event.kind) {
        if event.mods.contains(['C', 'S']) {
            return MouseTaken::Lua;
        }
        surfaces.scroll_by(under.key, by);
        return MouseTaken::Kernel;
    }
    match (event.kind, under.id) {
        (MouseKind::Move, id) => {
            surfaces.hover(seat, id.map(|id| (under.key, id)));
            MouseTaken::Kernel
        }
        (MouseKind::Down, Some(id)) => {
            surfaces.set_cursor(under.key, id);
            let calls = under.mouse == SurfaceMouse::Box;
            surfaces.hold(seat, Some(Held::Kernel { key: under.key, calls }));
            if calls || !under.focused { MouseTaken::Box { window: under.key.window, id: Some(id) } } else { MouseTaken::Kernel }
        }
        _ => MouseTaken::Lua,
    }
}
