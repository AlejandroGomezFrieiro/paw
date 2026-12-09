//! A frame of the animation of a view over a window of its surface, as
//! Lua gave it (`paw._kernel.animate`): the layer that the window draws
//! over its surface, and the strikes of the calls over their budget.

use mlua::{Lua, LuaSerdeExt, Value as LuaValue};
use paw_scene::surface::{Lowered, Surface};

use crate::grid::{Rect, Style};
use crate::messages::Level;
use crate::surfaces::{Outcome, Stop, SurfaceKey, Verdict};

use super::Shared;

/// How a call of an animation went, as Lua measured it.
#[derive(serde::Deserialize)]
struct Frame {
    outcome: Outcome,
    #[serde(default)]
    error: Option<String>,
}

/// Take the frame `value` of the animation of `view` in the window `key`
/// of `area`, or the error of its call. A layer that the window draws
/// asks a frame of a move. A stop says why and draws the whole screen.
pub(crate) fn animated(lua: &Lua, sh: &Shared, key: SurfaceKey, view: &str, area: Rect, value: mlua::Result<LuaValue>) {
    let (frame, layer) = match value {
        Ok(LuaValue::Table(table)) => {
            let frame = lua.from_value::<Frame>(LuaValue::Table(table.clone()));
            let layer = table.get::<LuaValue>("layer").ok().filter(|layer| !layer.is_nil());
            (frame.unwrap_or(Frame { outcome: Outcome::Failed, error: Some("the frame is not one".into()) }), layer)
        }
        Ok(_) => (Frame { outcome: Outcome::Failed, error: Some("the frame is not one".into()) }, None),
        Err(error) => (Frame { outcome: Outcome::Failed, error: Some(crate::kernel::told(&error)) }, None),
    };
    let verdict = sh.surfaces.borrow_mut().judge(view, frame.outcome);
    match verdict {
        Verdict::Draw => {
            let Some(cells) = layer.and_then(|layer| lua.from_value::<Surface>(layer).ok()).map(|surface| {
                let size = [f32::from(u16::try_from(area.w).unwrap_or(0)), f32::from(u16::try_from(area.h).unwrap_or(0))];
                Lowered::new(&surface, size).cells([0.0, 0.0], Style::default())
            }) else {
                return;
            };
            sh.surfaces.borrow_mut().put_layer(key, cells);
            super::ask_move(sh);
        }
        Verdict::Skip => {}
        Verdict::Stop(stop) => {
            let why = match stop {
                Stop::Strikes => "three frames of thirty ran over paw.opt.animate_ms".to_owned(),
                Stop::Long => "a frame ran over four times paw.opt.animate_ms".to_owned(),
                Stop::Failed => frame.error.unwrap_or_else(|| "a frame failed".to_owned()),
            };
            sh.messages.borrow_mut().push(format!("the animation of {view} stopped: {why}"), Level::Warn, sh.clock.now());
            super::ask_redraw(sh);
        }
    }
}
